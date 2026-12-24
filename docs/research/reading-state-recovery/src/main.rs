use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const LIMIT: usize = 256;
const TARGET: &str = "
CREATE TABLE IF NOT EXISTS reading(
 node TEXT, account TEXT, profile TEXT, article TEXT, status TEXT NOT NULL, seq INTEGER NOT NULL,
 PRIMARY KEY(node,account,profile,article));
CREATE TABLE IF NOT EXISTS receipts(
 seq INTEGER PRIMARY KEY, node TEXT, account TEXT, profile TEXT, article TEXT, status TEXT);";
const OUTBOX: &str = "
CREATE TABLE IF NOT EXISTS sequence(id INTEGER PRIMARY KEY CHECK(id=1), next INTEGER NOT NULL);
INSERT OR IGNORE INTO sequence VALUES(1,1);
CREATE TABLE IF NOT EXISTS pending(
 node TEXT, account TEXT, profile TEXT, article TEXT, status TEXT, seq INTEGER NOT NULL UNIQUE,
 PRIMARY KEY(node,account,profile,article));";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key(String, String, String, String);
#[derive(Clone, Debug, PartialEq, Eq)]
struct Mutation {
    key: Key,
    status: String,
    seq: i64,
}
fn valid(parts: &[&str]) -> bool {
    parts.len() == 5
        && parts[..4].iter().all(|s| {
            !s.is_empty()
                && s.len() <= 128
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-:.".contains(&b))
        })
        && matches!(parts[4], "saved" | "read" | "hidden" | "unread")
}
fn mutation(parts: &[&str], seq: i64) -> Result<Mutation> {
    if !valid(parts) || seq < 1 {
        return Err("invalid mutation".into());
    }
    Ok(Mutation {
        key: Key(
            parts[0].into(),
            parts[1].into(),
            parts[2].into(),
            parts[3].into(),
        ),
        status: parts[4].into(),
        seq,
    })
}
fn open(path: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.busy_timeout(Duration::ZERO)?;
    db.pragma_update(None, "synchronous", "FULL")?;
    Ok(db)
}
fn init(path: &Path, schema: &str) -> Result<()> {
    let db = Connection::open(path)?;
    db.pragma_update(None, "synchronous", "FULL")?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.execute_batch(schema)?;
    Ok(())
}
fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Mutation> {
    Ok(Mutation {
        key: Key(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?),
        status: r.get(4)?,
        seq: r.get(5)?,
    })
}
fn apply(db: &mut Connection, m: &Mutation, fault: &str) -> Result<()> {
    let t = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let old = t
        .query_row(
            "SELECT node,account,profile,article,status,seq FROM receipts WHERE seq=?1",
            [m.seq],
            row,
        )
        .optional()?;
    if let Some(old) = old {
        if old != *m {
            return Err("sequence collision: different payload".into());
        }
        t.commit()?;
        return Ok(());
    }
    let Key(n, a, p, k) = &m.key;
    t.execute(
        "INSERT INTO receipts(seq,node,account,profile,article,status) VALUES(?1,?2,?3,?4,?5,?6)",
        params![m.seq, n, a, p, k, m.status],
    )?;
    t.execute("INSERT INTO reading VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(node,account,profile,article) DO UPDATE SET status=excluded.status,seq=excluded.seq WHERE excluded.seq>reading.seq",params![n,a,p,k,m.status,m.seq])?;
    if fault == "precommit" {
        barrier("PRECOMMIT")?;
    }
    t.commit()?;
    Ok(())
}
fn barrier(label: &str) -> Result<()> {
    println!("{label}");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    if line.trim() != "continue" {
        return Err("barrier not released".into());
    }
    Ok(())
}
// Local experiment: one logical writer and one origin, no log compaction.
fn checksum(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}
fn append(path: &Path, body: &str) -> Result<()> {
    let mut f = OpenOptions::new().append(true).open(path)?;
    writeln!(f, "{body}|{:016x}", checksum(body))?;
    f.sync_all()?;
    Ok(())
}
fn read_log(path: &Path) -> Result<(i64, BTreeMap<Key, Mutation>)> {
    let data = fs::read_to_string(path)?;
    if !data.is_empty() && !data.ends_with('\n') {
        return Err("torn log tail; repair required".into());
    }
    let mut next = 1;
    let mut map = BTreeMap::<Key, Mutation>::new();
    for line in data.lines() {
        let (body, hash) = line.rsplit_once('|').ok_or("missing checksum")?;
        if format!("{:016x}", checksum(body)) != hash {
            return Err("wrong log checksum".into());
        }
        let p: Vec<_> = body.split(' ').collect();
        match p.as_slice() {
            ["S", s, n, a, profile, k, status] => {
                let seq = s.parse::<i64>()?;
                if seq != next {
                    return Err("log sequence gap".into());
                }
                let m = mutation(&[n, a, profile, k, status], seq)?;
                map.insert(m.key.clone(), m);
                next = next.checked_add(1).ok_or("sequence exhausted")?;
            }
            ["A", s] => {
                let seq = s.parse::<i64>()?;
                if seq < 1 || seq >= next {
                    return Err("invalid log acknowledgment".into());
                }
                map.retain(|_, m| m.seq != seq);
            }
            _ => return Err("invalid log record".into()),
        }
    }
    Ok((next, map))
}
enum Queue {
    Memory(i64, BTreeMap<Key, Mutation>, bool),
    Sql(PathBuf),
    Log(PathBuf),
}
impl Queue {
    fn durable(&self) -> bool {
        !matches!(self, Self::Memory(..))
    }
    fn warning(&self) -> bool {
        matches!(self, Self::Memory(_, _, true))
    }
    fn items(&self) -> Result<Vec<Mutation>> {
        match self {
            Self::Memory(_, m, _) => Ok(m.values().cloned().collect()),
            Self::Sql(p) => {
                let db = open(p)?;
                let mut stmt = db.prepare(
                    "SELECT node,account,profile,article,status,seq FROM pending ORDER BY seq",
                )?;
                let records = stmt
                    .query_map([], row)?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                Ok(records)
            }
            Self::Log(p) => Ok(read_log(p)?.1.into_values().collect()),
        }
    }
    fn set(&mut self, p: &[&str]) -> Result<i64> {
        match self {
            Self::Memory(next, map, _) => {
                let m = mutation(p, *next)?;
                if map.len() >= LIMIT && !map.contains_key(&m.key) {
                    return Err("capacity".into());
                }
                *next = next.checked_add(1).ok_or("sequence exhausted")?;
                let seq = m.seq;
                map.insert(m.key.clone(), m);
                Ok(seq)
            }
            Self::Sql(path) => {
                let mut db = open(path)?;
                let t = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
                let next: i64 =
                    t.query_row("SELECT next FROM sequence WHERE id=1", [], |r| r.get(0))?;
                let m = mutation(p, next)?;
                let Key(n, a, profile, k) = &m.key;
                let count: i64 = t.query_row("SELECT count(*) FROM pending", [], |r| r.get(0))?;
                let exists:bool=t.query_row("SELECT EXISTS(SELECT 1 FROM pending WHERE node=?1 AND account=?2 AND profile=?3 AND article=?4)",params![n,a,profile,k],|r|r.get(0))?;
                if count >= LIMIT as i64 && !exists {
                    return Err("capacity".into());
                }
                t.execute(
                    "UPDATE sequence SET next=?1 WHERE id=1",
                    [next.checked_add(1).ok_or("sequence exhausted")?],
                )?;
                t.execute("INSERT INTO pending VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(node,account,profile,article) DO UPDATE SET status=excluded.status,seq=excluded.seq",params![n,a,profile,k,m.status,m.seq])?;
                t.commit()?;
                Ok(next)
            }
            Self::Log(path) => {
                let (next, map) = read_log(path)?;
                let m = mutation(p, next)?;
                if map.len() >= LIMIT && !map.contains_key(&m.key) {
                    return Err("capacity".into());
                }
                next.checked_add(1).ok_or("sequence exhausted")?;
                let Key(n, a, profile, k) = &m.key;
                append(
                    path,
                    &format!("S {next} {n} {a} {profile} {k} {}", m.status),
                )?;
                Ok(next)
            }
        }
    }
    fn ack(&mut self, seq: i64) -> Result<()> {
        match self {
            Self::Memory(_, map, _) => map.retain(|_, m| m.seq != seq),
            Self::Sql(path) => {
                open(path)?.execute("DELETE FROM pending WHERE seq=?1", [seq])?;
            }
            Self::Log(path) => append(path, &format!("A {seq}"))?,
        }
        Ok(())
    }
}
fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("version") {
        println!("{}", rusqlite::version());
        return Ok(());
    }
    if args.len() != 4 {
        return Err("usage: lab init|run DIRECTORY memory|warn|outbox|same|log".into());
    }
    let root = Path::new(&args[2]);
    let target = root.join("target.db");
    let outbox = root.join("outbox.db");
    let log = root.join("pending.log");
    let mode = args[3].as_str();
    if args[1] == "init" {
        // Refuse existing directories: never initialize an existing database.
        fs::create_dir(root)?;
        init(&target, TARGET)?;
        match mode {
            "outbox" => init(&outbox, OUTBOX)?,
            "same" => init(&target, OUTBOX)?,
            "log" => {
                OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(&log)?
                    .sync_all()?;
                File::open(root)?.sync_all()?;
            }
            "memory" | "warn" => {}
            _ => return Err("unknown mode".into()),
        }
        OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(root.join("LAB_ONLY"))?
            .sync_all()?;
        File::open(root)?.sync_all()?;
        return Ok(());
    }
    if args[1] != "run" || !root.join("LAB_ONLY").is_file() {
        return Err("init a new test directory first".into());
    }
    let mut queue = match mode {
        "memory" | "warn" => Queue::Memory(1, BTreeMap::new(), mode == "warn"),
        "outbox" if outbox.is_file() => Queue::Sql(outbox),
        "same" => Queue::Sql(target.clone()),
        "log" if log.is_file() => Queue::Log(log),
        _ => return Err("unknown mode or missing queue".into()),
    };
    println!("READY");
    // Read each command separately: no buffered read lock across a fault barrier.
    loop {
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            break;
        }
        let p: Vec<_> = line.split_whitespace().collect();
        let result: Result<String> = (|| match p.as_slice() {
            ["set", rest @ ..] => {
                let seq = queue.set(rest)?;
                Ok(format!(
                    "{} {seq}",
                    if queue.durable() {
                        "DURABLE"
                    } else {
                        "VOLATILE"
                    }
                ))
            }
            ["pending"] => Ok(format!("PENDING {}", queue.items()?.len())),
            ["ack", seq] => {
                queue.ack(seq.parse()?)?;
                Ok("ACK".into())
            }
            ["flush", fault] if matches!(*fault, "normal" | "ackloss" | "precommit") => {
                let mut items = queue.items()?;
                items.sort_by_key(|m| m.seq);
                let mut db = open(&target)?;
                let count = items.len();
                for m in items {
                    apply(&mut db, &m, fault)?;
                    if *fault == "ackloss" {
                        barrier("COMMITTED_NO_ACK")?;
                    }
                    queue.ack(m.seq)?;
                }
                Ok(format!("FLUSHED {count}"))
            }
            ["exit"] => {
                let count = queue.items()?.len();
                if queue.warning() && count > 0 {
                    Ok(format!("UNSAVED {count}"))
                } else {
                    Ok(format!("EXIT {count}"))
                }
            }
            ["discard"] if !queue.durable() => Ok("EXIT_DISCARD".into()),
            _ => Err("invalid command".into()),
        })();
        match result {
            Ok(s) => {
                println!("{s}");
                if s.starts_with("EXIT") {
                    break;
                }
            }
            Err(e) => println!("ERROR {e}"),
        }
        io::stdout().flush()?;
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
