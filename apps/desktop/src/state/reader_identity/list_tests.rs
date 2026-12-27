use super::*;
use siftivra_user_store::{ReadingStore, ReadingWriterReap, reap_deferred_reading_writer};
use std::time::Duration;

struct TestProfile(PathBuf);

impl Drop for TestProfile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn poll_until(reader: &mut ReaderIdentity, done: impl Fn(&ReaderIdentity) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done(reader) {
        reader.poll();
        assert!(Instant::now() < deadline, "reader worker timed out");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn load_page(
    reader: &mut ReaderIdentity,
    legacy: &LegacyScope,
    scope: &ReadingScope,
    kind: ReadingListKind,
    cursor: Option<ReadingListCursor>,
) {
    let task = reader
        .writer
        .as_ref()
        .unwrap()
        .try_list(scope.clone(), kind, cursor, 1)
        .unwrap();
    reader.listing = Some((task, legacy.clone(), kind));
    poll_until(reader, |reader| reader.listing.is_none());
}

#[test]
fn worker_pages_keep_saved_later_hidden_and_scopes_independent() {
    let profile =
        TestProfile(std::env::temp_dir().join(format!("siftivra-list-{}", Uuid::new_v4())));
    let mut store = ReadingStore::create(&profile.0).unwrap();
    let a = LegacyScope::new("node-a", "local", "default").unwrap();
    let b = LegacyScope::new("node-b", "local", "default").unwrap();
    let sa = ReadingScope::new("https://a.example", "node-a", "local", "default", "test").unwrap();
    let sb = ReadingScope::new("https://b.example", "node-b", "local", "default", "test").unwrap();

    for (scope, host) in [(&sa, "a.example"), (&sb, "b.example")] {
        for (kind, name) in [
            (ReadingListKind::Saved, "saved"),
            (ReadingListKind::Later, "later"),
            (ReadingListKind::Hidden, "hidden"),
        ] {
            for time in 1..=2 {
                let article =
                    CanonicalArticleUrl::parse(&format!("https://{host}/{name}/{time}")).unwrap();
                let decision = match kind {
                    ReadingListKind::Saved => ReadingDecision::Saved(Some(time)),
                    ReadingListKind::Later => ReadingDecision::Later(Some(time)),
                    ReadingListKind::Hidden => ReadingDecision::Hidden(Some(time)),
                };
                store
                    .apply(
                        &ReadingCommand::new(Uuid::new_v4(), scope.clone(), article, 0, decision)
                            .unwrap(),
                    )
                    .unwrap();
            }
        }
    }
    drop(store);

    let writer = ReadingWriter::spawn(ReadingProfile::Open(profile.0.clone()), || {}).unwrap();
    let mut reader = ReaderIdentity {
        writer: Some(writer),
        ..Default::default()
    };
    poll_until(&mut reader, |reader| reader.ready);
    let kinds = [
        ReadingListKind::Saved,
        ReadingListKind::Later,
        ReadingListKind::Hidden,
    ];
    for (legacy, scope) in [(&a, &sa), (&b, &sb)] {
        for kind in kinds {
            load_page(&mut reader, legacy, scope, kind, None);
        }
    }
    assert_eq!(reader.lists.len(), 6);
    assert!(reader.list_failed.is_empty());
    let first = reader.lists.clone();
    // A foreign kind cursor is a real SQLite rejection, not an empty page.
    // The failed continuation remains attached to Later and not Saved.
    let later_key = (a.clone(), ReadingListKind::Later);
    let foreign = first[&(a.clone(), ReadingListKind::Saved)].clone();
    load_page(&mut reader, &a, &sa, ReadingListKind::Later, foreign);
    assert_eq!(reader.lists, first);
    assert_eq!(reader.list_failed, BTreeSet::from([later_key.clone()]));
    assert!(reader.list_more.contains(&later_key));
    let mut state = State {
        reader_identity: reader,
        ..Default::default()
    };
    assert!(state.reader_retry_available());
    assert!(state.retry_reader_identity());
    let mut reader = std::mem::take(&mut state.reader_identity);
    assert!(reader.list_failed.is_empty());
    assert!(reader.list_more.contains(&later_key));
    // In production the worker admission consumes exactly that queued key.
    reader.list_more.remove(&later_key);
    for (legacy, scope) in [(&b, &sb), (&a, &sa)] {
        for kind in kinds.into_iter().rev() {
            let key = (legacy.clone(), kind);
            let cursor = first[&key].clone().expect("first page has continuation");
            load_page(&mut reader, legacy, scope, kind, Some(cursor));
            assert_eq!(reader.lists[&key], None);
            assert!(reader.list_failed.is_empty(), "correct cursor rejected");
        }
    }
    assert_eq!(reader.articles.len(), 12);
    assert!(reader.lists.values().all(Option::is_none));

    reader.stop();
    let report = reap_deferred_reading_writer(Instant::now() + Duration::from_secs(5)).unwrap();
    assert_eq!(report.outcome, ReadingWriterReap::Reaped);
}
