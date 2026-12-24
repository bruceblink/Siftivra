#!/usr/bin/env python3
"""Deterministic subprocess protocol: no sleeps; only explicit barriers and locks."""
import contextlib
import os
from pathlib import Path
import select
import signal
import sqlite3
import subprocess
import tempfile
import sys

BIN = Path(sys.argv[1] if len(sys.argv)>1 else "target/debug/siftivra-recovery-lab").resolve()
MODES=("memory","warn","outbox","same","log")
DURABLE=("outbox","same","log")
class Child:
    def __init__(self, root, mode):
        self.p=subprocess.Popen([BIN,"run",root,mode],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,bufsize=1)
    def read(self):
        assert select.select([self.p.stdout],[],[],10)[0], "child barrier timeout"
        line=self.p.stdout.readline().strip()
        assert line, "unexpected EOF"
        return line
    def cmd(self,s):
        self.p.stdin.write(s+"\n"); self.p.stdin.flush()
        return self.read()
    def expect(self,s,expected):
        v=self.cmd(s)
        assert v==expected,(s,v,expected)
        return v
    def kill(self):
        self.p.kill()
        assert self.p.wait(timeout=10)==-signal.SIGKILL
    def wait(self):
        assert self.p.wait(timeout=10)==0
    def __enter__(self):
        assert self.read()=="READY"
        return self
    def __exit__(self,*args):
        if self.p.poll() is None:
            self.p.kill(); self.p.wait(timeout=10)
        for f in (self.p.stdin,self.p.stdout,self.p.stderr): f.close()
@contextlib.contextmanager
def locked(path):
    with contextlib.closing(sqlite3.connect(path,timeout=0,isolation_level=None)) as conn:
        conn.execute("BEGIN IMMEDIATE")
        try: yield
        finally: conn.execute("ROLLBACK")
def rows(root,sql):
    with contextlib.closing(sqlite3.connect(root/"target.db",timeout=1)) as conn:
        assert conn.execute("PRAGMA quick_check").fetchone()==("ok",)
        return conn.execute(sql).fetchall()
def state(root):
    return rows(root,"SELECT node,account,profile,article,status,seq FROM reading ORDER BY 1,2,3,4")
def receipts(root):
    return rows(root,"SELECT count(*) FROM receipts")[0][0]
def init(base,mode,name):
    root=base/name
    subprocess.run([BIN,"init",root,mode],check=True,timeout=10)
    return root
def stage(c,mode,key="n a p article",status="saved",seq=1):
    c.expect(f"set {key} {status}",f"{'DURABLE' if mode in DURABLE else 'VOLATILE'} {seq}")
def error(c,s,needle):
    v=c.cmd(s)
    assert v.startswith("ERROR ") and needle in v,(s,v)
    return v
def restart(root,mode,count):
    with Child(root,mode) as c:
        c.expect("pending",f"PENDING {count}")
        c.expect("flush normal",f"FLUSHED {count}")
        c.expect("exit","EXIT 0"); c.wait()
def unavailable(base,mode,terminate):
    root=init(base,mode,f"unavailable-{mode}-{terminate}")
    with locked(root/"target.db"):
        with Child(root,mode) as c:
            if mode=="same":
                error(c,"set n a p article saved","database is locked")
                c.expect("pending","PENDING 0")
            else:
                stage(c,mode)
                error(c,"flush normal","database is locked")
                c.expect("pending","PENDING 1")
            if terminate=="kill": c.kill()
            elif mode=="warn":
                c.expect("exit","UNSAVED 1")
                c.expect("discard","EXIT_DISCARD"); c.wait()
            else:
                c.expect("exit",f"EXIT {0 if mode=='same' else 1}"); c.wait()
    assert state(root)==[] and receipts(root)==0
    recover=mode in ("outbox","log")
    restart(root,mode,int(recover))
    assert state(root)==([("n","a","p","article","saved",1)] if recover else [])
    assert receipts(root)==int(recover)
    print(f"PASS unavailable/{mode}/{terminate}: recovered={int(recover)}"+(" admission=rejected" if mode=="same" else ""))
def normal(base,mode):
    root=init(base,mode,f"normal-{mode}")
    with Child(root,mode) as c:
        stage(c,mode)
        c.expect("flush normal","FLUSHED 1")
        c.expect("exit","EXIT 0"); c.wait()
    restart(root,mode,0)
    assert state(root)==[("n","a","p","article","saved",1)] and receipts(root)==1
    print(f"PASS normal/{mode}: committed=1")
def interrupted(base,mode,fault):
    root=init(base,mode,f"{fault}-{mode}")
    with Child(root,mode) as c:
        stage(c,mode)
        c.expect("flush "+fault,"PRECOMMIT" if fault=="precommit" else "COMMITTED_NO_ACK")
        # Independent reader verifies transaction visibility before actual SIGKILL.
        count=int(fault=="ackloss")
        assert receipts(root)==count and len(state(root))==count
        c.kill()
    assert receipts(root)==count and len(state(root))==count
    pending=int(mode in DURABLE)
    restart(root,mode,pending)
    assert receipts(root)==int(bool(count or pending))
    assert len(state(root))==int(bool(count or pending))
    print(f"PASS {fault}/{mode}: before={count} replay={pending} final_receipts={receipts(root)}")
def retry(base,mode):
    root=init(base,mode,f"retry-{mode}")
    with Child(root,mode) as c:
        with locked(root/"target.db"):
            stage(c,mode)
            error(c,"flush normal","database is locked")
            if mode=="warn": c.expect("exit","UNSAVED 1")
        c.expect("flush normal","FLUSHED 1")
        c.expect("exit","EXIT 0"); c.wait()
    assert receipts(root)==1
    print(f"PASS live-retry/{mode}")
def isolation(base,mode):
    root=init(base,mode,f"isolation-{mode}")
    with Child(root,mode) as c:
        stage(c,mode,seq=1)
        stage(c,mode,status="unread",seq=2)
        c.expect("ack 1","ACK") # inject stale ACK after newer value
        c.expect("pending","PENDING 1")
        stage(c,mode,"n b p article","hidden",3)
        stage(c,mode,"n a q article","read",4)
        stage(c,mode,"other a p article","saved",5)
        c.expect("exit","EXIT 4"); c.wait()
    restart(root,mode,4)
    assert state(root)==[("n","a","p","article","unread",2),("n","a","q","article","read",4),("n","b","p","article","hidden",3),("other","a","p","article","saved",5)]
    with Child(root,mode) as c:
        stage(c,mode,status="hidden",seq=6)
        c.expect("flush normal","FLUSHED 1")
        c.expect("exit","EXIT 0"); c.wait()
    assert receipts(root)==5 and state(root)[0][-2:]==("hidden",6)
    print(f"PASS isolation-stale-ack-restart-sequence/{mode}")
def capacity(base,mode):
    root=init(base,mode,f"capacity-{mode}")
    with Child(root,mode) as c:
        for i in range(256): stage(c,mode,f"n a p a{i}",seq=i+1)
        error(c,"set n a p overflow saved","capacity")
        stage(c,mode,"n a p a0","hidden",257)
        c.expect("pending","PENDING 256")
        c.kill()
    restart(root,mode,256 if mode in DURABLE else 0)
    assert len(state(root))==(256 if mode in DURABLE else 0)
    if mode in DURABLE: assert state(root)[0][-2:]==("hidden",257)
    print(f"PASS capacity/{mode}: 256 accepted, extra rejected, replacement accepted")
def storage_admission_failure(base,mode):
    root=init(base,mode,f"admission-{mode}")
    with Child(root,mode) as c:
        if mode=="outbox":
            with locked(root/"outbox.db"): error(c,"set n a p article saved","database is locked")
        else:
            path=root/"pending.log"; old=root/"pending.old"
            path.rename(old); path.mkdir()
            try: error(c,"set n a p article saved","")
            finally: path.rmdir(); old.rename(path)
        c.expect("pending","PENDING 0")
        stage(c,mode)
        c.expect("flush normal","FLUSHED 1")
        c.expect("exit","EXIT 0"); c.wait()
    assert receipts(root)==1
    print(f"PASS durable-admission-failure/{mode}: failed change not accepted")
def stale_replay(base):
    root=init(base,"outbox","stale-replay")
    with Child(root,"outbox") as c:
        stage(c,"outbox",status="saved",seq=1)
        c.expect("flush normal","FLUSHED 1")
        stage(c,"outbox",status="unread",seq=2)
        c.expect("flush normal","FLUSHED 1")
        c.expect("exit","EXIT 0"); c.wait()
    # Fault injection: restore a previously acknowledged envelope.
    def inject(status):
        with contextlib.closing(sqlite3.connect(root/"outbox.db")) as db:
            db.execute("INSERT INTO pending VALUES('n','a','p','article',?,1)",(status,)); db.commit()
    inject("saved")
    restart(root,"outbox",1)
    assert state(root)==[("n","a","p","article","unread",2)] and receipts(root)==2
    inject("hidden")
    with Child(root,"outbox") as c:
        error(c,"flush normal","sequence collision")
        c.expect("pending","PENDING 1")
        c.expect("exit","EXIT 1");c.wait()
    assert receipts(root)==2 and state(root)[0][-2:]==("unread",2)
    print("PASS stale replay + mismatched payload collision: unread tombstone preserved")
def torn_log(base):
    root=init(base,"log","torn-log")
    with Child(root,"log") as c:
        stage(c,"log")
        c.expect("exit","EXIT 1");c.wait()
    path=root/"pending.log"
    with path.open("ab") as f: f.write(b"S 2 n a"); f.flush(); os.fsync(f.fileno())
    with Child(root,"log") as c:
        error(c,"pending","torn log tail")
        error(c,"flush normal","torn log tail")
        error(c,"set n a p next saved","torn log tail")
        c.kill()
    assert receipts(root)==0
    print("PASS torn-log: fail closed, earlier durable prefix retained but blocked")
def blocked_path(base,mode):
    root=init(base,mode,f"path-{mode}")
    target=root/"target.db"; original=root/"target.original"
    target.rename(original); target.mkdir()
    try:
        with Child(root,mode) as c:
            if mode=="same":
                error(c,"set n a p article saved","unable to open")
            else:
                stage(c,mode)
                error(c,"flush normal","unable to open")
                c.expect("pending","PENDING 1")
            c.kill()
    finally:
        target.rmdir(); original.rename(target)
    recover=int(mode in ("outbox","log"))
    restart(root,mode,recover)
    assert receipts(root)==recover
    assert len(state(root))==recover
    print(f"PASS directory-blocked-target/{mode}: recovered={recover}")

def ack_write_failure(base):
    root=init(base,"outbox","ack-write-failure")
    with Child(root,"outbox") as c:
        stage(c,"outbox")
        c.expect("flush ackloss","COMMITTED_NO_ACK")
        with locked(root/"outbox.db"):
            error(c,"continue","database is locked")
        c.expect("pending","PENDING 1")
        c.kill()
    restart(root,"outbox",1)
    assert receipts(root)==1 and len(state(root))==1
    print("PASS actual ACK deletion failure: persisted envelope replayed exactly once")

def late_unseen(base):
    root=init(base,"outbox","late-unseen")
    with Child(root,"outbox") as c:
        stage(c,"outbox",status="saved",seq=1)
        stage(c,"outbox",status="unread",seq=2)
        c.expect("flush normal","FLUSHED 1")
        c.expect("exit","EXIT 0"); c.wait()
    # Sequence 1 was superseded before dispatch; inject its delayed first delivery.
    with contextlib.closing(sqlite3.connect(root/"outbox.db")) as db:
        db.execute("INSERT INTO pending VALUES('n','a','p','article','saved',1)"); db.commit()
    restart(root,"outbox",1)
    assert receipts(root)==2 and state(root)==[("n","a","p","article","unread",2)]
    print("PASS late previously unseen sequence: receipt added, projection not regressed")

def main():
    print("SQLite Rust bundled:",subprocess.check_output([BIN,"version"],text=True).strip(),flush=True)
    print("SQLite Python lock holder:",sqlite3.sqlite_version,flush=True)
    with tempfile.TemporaryDirectory(prefix="siftivra-recovery-") as tmp:
        base=Path(tmp)
        for mode in MODES:
            normal(base,mode)
            for termination in ("exit","kill"): unavailable(base,mode,termination)
            for fault in ("precommit","ackloss"): interrupted(base,mode,fault)
            if mode!="same": retry(base,mode)
            if mode in DURABLE: isolation(base,mode)
            capacity(base,mode)
            blocked_path(base,mode)
        for mode in ("outbox","log"): storage_admission_failure(base,mode)
        stale_replay(base)
        torn_log(base)
        ack_write_failure(base)
        late_unseen(base)
    print("ALL CASES PASSED; temporary fixtures removed",flush=True)
if __name__=="__main__": main()
