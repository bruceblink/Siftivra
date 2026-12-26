//! Public streaming snapshot tests using only isolated synthetic profiles.

use sha2::{Digest, Sha256};
use std::io::{self, Write};

use super::*;

fn snapshot(store: &ReadingStore) -> Vec<u8> {
    let mut bytes = Vec::new();
    store.export_snapshot(&mut bytes).unwrap();
    bytes
}

fn restore(path: &std::path::Path, mut bytes: &[u8]) -> Result<ReadingStore, ReadingStoreError> {
    ReadingStore::import_snapshot_to_new(path, &mut bytes)
}

fn records(bytes: &[u8]) -> Vec<serde_json::Value> {
    bytes
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice(line).unwrap())
        .collect()
}

// Recalculate the footer so invalid operations reach the actual input checks.
fn encode_records(records: &[serde_json::Value]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for record in &records[..records.len() - 1] {
        serde_json::to_writer(&mut bytes, record).unwrap();
        bytes.push(b'\n');
    }
    let hash = format!("{:x}", Sha256::digest(&bytes));
    let mut footer = records.last().unwrap().clone();
    footer["count"] = serde_json::json!(records.len() - 2);
    footer["sha256"] = serde_json::json!(hash);
    serde_json::to_writer(&mut bytes, &footer).unwrap();
    bytes.push(b'\n');
    bytes
}

#[test]
fn snapshot_round_trip_preserves_scopes_decisions_and_original_receipts() {
    let directory = TestDirectory::new();
    let mut original = store(&directory);
    let article = article("snapshot");
    let commands = [
        command(
            1,
            scope(5),
            article.clone(),
            0,
            ReadingDecision::Saved(Some(30)),
        ),
        command(
            2,
            scope(5),
            article.clone(),
            1,
            ReadingDecision::Read(Some(20)),
        ),
        command(
            3,
            scope(5),
            article.clone(),
            2,
            ReadingDecision::Saved(None),
        ),
        command(
            4,
            scope(0),
            article.clone(),
            0,
            ReadingDecision::Hidden(Some(10)),
        ),
    ];
    for command in &commands {
        original.apply(command).unwrap();
    }
    let expected = original.load(&scope(5), &article).unwrap();
    let other = original.load(&scope(0), &article).unwrap();
    let bytes = snapshot(&original);
    assert_eq!(snapshot(&original), bytes);
    let destination = directory.path().join("restored-profile");
    let restored = restore(&destination, &bytes).unwrap();
    assert_eq!(restored.load(&scope(5), &article), Ok(expected));
    assert_eq!(restored.load(&scope(0), &article), Ok(other));
    drop(restored);
    let mut reopened = ReadingStore::open(&destination).unwrap();
    for (index, command) in commands.iter().enumerate() {
        let revision = if index == 3 { 1 } else { index as u64 + 1 };
        let receipt = receipt(index as u128 + 1, revision);
        assert_eq!(reopened.receipt(command), Ok(Some(receipt)));
        assert_eq!(
            reopened.apply(command),
            Ok(ReadingOutcome::Replayed(receipt))
        );
    }
    assert_eq!(reopened.load(&scope(5), &article), Ok(expected));
    assert_eq!(snapshot(&reopened), bytes);
    assert_eq!(
        restore(&destination, &bytes).err(),
        Some(ReadingStoreError::AlreadyExists)
    );
    assert_eq!(reopened.load(&scope(5), &article), Ok(expected));
}

#[test]
fn invalid_snapshots_never_publish_partial_reading_data() {
    let directory = TestDirectory::new();
    let mut original = store(&directory);
    let operation = command(
        1,
        scope(5),
        article("snapshot"),
        0,
        ReadingDecision::Later(Some(5)),
    );
    original.apply(&operation).unwrap();
    let bytes = snapshot(&original);
    let lines = records(&bytes);
    let mut invalid = Vec::new();
    for (field, value) in [
        ("version", serde_json::json!(99)),
        ("unexpected", serde_json::json!(true)),
    ] {
        let mut changed = lines.clone();
        changed[0][field] = value;
        invalid.push(encode_records(&changed));
    }
    for (field, value) in [
        ("field", serde_json::json!(9)),
        ("expected_revision", serde_json::json!(2)),
        ("url", serde_json::json!("file:///invalid")),
        ("value", serde_json::json!(u64::MAX)),
    ] {
        let mut changed = lines.clone();
        changed[1]["operation"][field] = value;
        invalid.push(encode_records(&changed));
    }
    let mut duplicate = lines.clone();
    duplicate.insert(2, duplicate[1].clone());
    invalid.push(encode_records(&duplicate));
    let mut missing = lines.clone();
    missing[1]["operation"]
        .as_object_mut()
        .unwrap()
        .remove("value");
    invalid.push(encode_records(&missing));
    let mut bad_digest = lines.clone();
    bad_digest[2]["sha256"] = serde_json::json!("invalid");
    let mut bad_bytes = Vec::new();
    for line in bad_digest {
        serde_json::to_writer(&mut bad_bytes, &line).unwrap();
        bad_bytes.push(b'\n');
    }
    invalid.push(bad_bytes);
    invalid.push(bytes[..bytes.len() - 1].to_vec());
    invalid.push([bytes.as_slice(), b"extra"].concat());
    invalid.push(b"not json".to_vec());
    for (index, bytes) in invalid.iter().enumerate() {
        let destination = directory.path().join(format!("invalid-{index}"));
        assert_eq!(
            restore(&destination, bytes).err(),
            Some(ReadingStoreError::InvalidSnapshot)
        );
        if destination.exists() {
            let empty = ReadingStore::open(&destination).unwrap();
            assert_eq!(empty.receipt(&operation), Ok(None));
            assert_eq!(
                empty.load(&scope(5), &article("snapshot")),
                Ok(Default::default())
            );
        }
    }
    let destination = directory.path().join("oversized");
    let oversized = vec![b' '; 64 * 1024 + 1];
    assert_eq!(
        restore(&destination, &oversized).err(),
        Some(ReadingStoreError::SnapshotTooLarge)
    );
    assert!(!destination.exists());
}

#[test]
fn export_rejects_state_that_does_not_match_its_receipts() {
    let directory = TestDirectory::new();
    let mut original = store(&directory);
    let operation = command(
        1,
        scope(5),
        article("damaged"),
        0,
        ReadingDecision::Saved(Some(5)),
    );
    original.apply(&operation).unwrap();
    drop(original);
    let connection = rusqlite::Connection::open(database(&directory)).unwrap();
    connection
        .execute("UPDATE decisions SET saved_at=6", [])
        .unwrap();
    drop(connection);
    let reopened = ReadingStore::open(directory.profile()).unwrap();
    assert_eq!(
        reopened.export_snapshot(&mut Vec::new()),
        Err(ReadingStoreError::InvalidSnapshot)
    );
}

struct ConcurrentOutput {
    bytes: Vec<u8>,
    writer: ReadingStore,
    command: Option<ReadingCommand>,
    writes: usize,
}

impl Write for ConcurrentOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // The first write is the header. The second occurs inside the source
        // read transaction, after SQLite has selected its snapshot.
        if self.writes == 1 {
            self.writer.apply(&self.command.take().unwrap()).unwrap();
        }
        self.writes += 1;
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn export_keeps_one_snapshot_when_another_connection_commits() {
    let directory = TestDirectory::new();
    let mut original = store(&directory);
    let article = article("concurrent");
    let first = command(
        1,
        scope(5),
        article.clone(),
        0,
        ReadingDecision::Saved(Some(10)),
    );
    let second = command(
        2,
        scope(5),
        article.clone(),
        1,
        ReadingDecision::Read(Some(20)),
    );
    original.apply(&first).unwrap();
    let mut output = ConcurrentOutput {
        bytes: Vec::new(),
        writer: ReadingStore::open(directory.profile()).unwrap(),
        command: Some(second.clone()),
        writes: 0,
    };
    original.export_snapshot(&mut output).unwrap();
    assert_eq!(original.load(&scope(5), &article).unwrap().revision, 2);
    let restored = restore(&directory.path().join("restored"), &output.bytes).unwrap();
    let state = restored.load(&scope(5), &article).unwrap();
    assert_eq!(state.revision, 1);
    assert_eq!(state.decisions.read_at_ms, None);
    assert_eq!(restored.receipt(&second), Ok(None));
    assert_eq!(restored.receipt(&first), Ok(Some(receipt(1, 1))));
}
