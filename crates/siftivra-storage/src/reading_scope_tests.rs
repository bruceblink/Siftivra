use super::test_support::TempDatabase;
use super::*;
use rusqlite::params;

#[test]
fn reading_states_for_profile_are_isolated_by_account_and_profile() {
    let database = TempDatabase::new();
    let first_node = StorageScope::new("node-z", "v1", "local", "default", "feed")
        .expect("first node scope is valid");
    let second_node = StorageScope::new("node-a", "v1", "local", "default", "feed")
        .expect("second node scope is valid");
    let legacy_node = StorageScope::new("desktop", "v1", "local", "default", "reading")
        .expect("legacy scope is valid");
    let other_account = StorageScope::new("node-a", "v1", "another", "default", "feed")
        .expect("other account scope is valid");
    let other_profile = StorageScope::new("node-a", "v1", "local", "secondary", "feed")
        .expect("other profile scope is valid");

    {
        let mut storage = Storage::open(&database.path).expect("open database");
        storage
            .set_reading_state(&first_node, "shared-article", ReadingStatus::Saved, 10)
            .expect("save article at first node");
        storage
            .set_reading_state(&first_node, "z-article", ReadingStatus::Read, 20)
            .expect("read another article at first node");
        storage
            .set_reading_state(&second_node, "shared-article", ReadingStatus::Hidden, 30)
            .expect("hide article at second node");
        storage
            .set_reading_state(&legacy_node, "legacy-article", ReadingStatus::Read, 40)
            .expect("store legacy node state");
        storage
            .set_reading_state(&other_account, "account-private", ReadingStatus::Saved, 50)
            .expect("save in another account");
        storage
            .set_reading_state(&other_profile, "profile-private", ReadingStatus::Saved, 60)
            .expect("save in another profile");
    }

    let reopened = Storage::open(&database.path).expect("reopen database");
    let profile_scope = StorageScope::new("desktop", "v1", "local", "default", "reading")
        .expect("profile lookup scope is valid");
    let records = reopened
        .list_reading_states_for_profile(&profile_scope)
        .expect("read profile records across nodes");
    assert_eq!(
        records,
        vec![
            (
                "desktop".to_owned(),
                ReadingStateRecord {
                    article_key: "legacy-article".to_owned(),
                    status: ReadingStatus::Read,
                    updated_at_ms: 40,
                },
            ),
            (
                "node-a".to_owned(),
                ReadingStateRecord {
                    article_key: "shared-article".to_owned(),
                    status: ReadingStatus::Hidden,
                    updated_at_ms: 30,
                },
            ),
            (
                "node-z".to_owned(),
                ReadingStateRecord {
                    article_key: "shared-article".to_owned(),
                    status: ReadingStatus::Saved,
                    updated_at_ms: 10,
                },
            ),
            (
                "node-z".to_owned(),
                ReadingStateRecord {
                    article_key: "z-article".to_owned(),
                    status: ReadingStatus::Read,
                    updated_at_ms: 20,
                },
            ),
        ]
    );

    assert_eq!(
        reopened
            .list_reading_states(&legacy_node)
            .expect("read legacy node records"),
        vec![ReadingStateRecord {
            article_key: "legacy-article".to_owned(),
            status: ReadingStatus::Read,
            updated_at_ms: 40,
        }]
    );
}

#[test]
fn profile_reading_state_query_rejects_results_over_the_existing_bound() {
    let database = TempDatabase::new();
    let profile_scope = StorageScope::new("desktop", "v1", "local", "default", "reading")
        .expect("profile lookup scope is valid");
    let mut storage = Storage::open(&database.path).expect("open database");

    storage
        .write_transaction(|transaction| {
            let mut insert = transaction.prepare_cached(
                "INSERT INTO reading_state (node_scope, account_scope, profile, article_key, status, updated_at_ms) VALUES (?1, 'local', 'default', ?2, 'saved', 10)",
            )?;
            for article_number in 0..=MAX_READING_STATES {
                insert.execute(params![
                    format!("node-{}", article_number % 2),
                    format!("article-{article_number:06}")
                ])?;
            }
            Ok(())
        })
        .expect("write rows over the profile limit in one transaction");

    assert!(matches!(
        storage.list_reading_states_for_profile(&profile_scope),
        Err(StorageError::ExportTooLarge)
    ));
}
