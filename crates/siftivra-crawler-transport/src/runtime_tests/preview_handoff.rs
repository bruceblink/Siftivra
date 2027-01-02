use super::*;

#[test]
fn accepted_worker_result_is_not_a_subscription_and_edit_requires_fresh_preview() {
    let mut sources = registry();
    sources.opt_out("source-a", "rss").unwrap();
    let before = sources.clone();
    let mut slot = PreviewSlot::default();

    for edit in [true, false] {
        let ticket = slot.begin();
        let reply = std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    ticket.run(|| {
                        FeedPreview::read(&sources, "source-a", "rss", NOW, |url, _| {
                            assert_eq!(url, endpoint_url("source-a"));
                            Ok(response(200, RSS))
                        })
                    })
                })
                .join()
                .unwrap()
        });
        slot.accept(reply).unwrap().unwrap();
        let Some(CrawlerOutcome::Parsed { batch }) = slot.outcome() else {
            panic!("expected a parsed preview")
        };
        assert_eq!(batch.source_id, "source-a");
        assert_eq!(batch.items.len(), 1);
        assert_eq!(sources, before);
        assert!(matches!(
            sources.endpoint_for_schedule("source-a", "rss", NOW),
            Err(RegistryError::NotOptedIn { .. })
        ));
        if edit {
            slot.clear();
            assert!(slot.outcome().is_none());
            assert!(slot.confirm(&mut sources, NOW).is_none());
            assert_eq!(sources, before);
        }
    }
    slot.confirm(&mut sources, NOW).unwrap().unwrap();
    assert!(slot.outcome().is_none());
    assert!(slot.confirm(&mut sources, NOW).is_none());
    sources
        .endpoint_for_schedule("source-a", "rss", NOW)
        .unwrap();
}

#[test]
fn failed_save_does_not_enable_scheduling_or_reuse_confirmation() {
    let mut sources = registry();
    sources.opt_out("source-a", "rss").unwrap();
    let before = sources.clone();
    let mut slot = PreviewSlot::default();
    let mut writes = 0;
    for fail in [true, false] {
        let reply = slot.begin().run(|| {
            FeedPreview::read(&before, "source-a", "rss", NOW, |_, _| {
                Ok(response(200, RSS))
            })
        });
        slot.accept(reply).unwrap().unwrap();
        let result = slot.confirm_with_save(&mut sources, NOW, |source, endpoint| {
            assert_eq!((source, endpoint), ("source-a", "rss"));
            writes += 1;
            if fail { Err("disk full") } else { Ok(()) }
        });
        if fail {
            assert_eq!(result, Some(Err(SaveError::Storage("disk full"))));
            assert_eq!(sources, before);
        } else {
            assert_eq!(result, Some(Ok(())));
            sources
                .endpoint_for_schedule("source-a", "rss", NOW)
                .unwrap();
        }
        assert!(
            slot.confirm_with_save(&mut sources, NOW, |_, _| -> Result<(), &str> { panic!() })
                .is_none()
        );
    }
    assert_eq!(writes, 2);
}

#[test]
fn changed_policy_never_reaches_storage() {
    let mut sources = registry();
    let mut slot = PreviewSlot::default();
    let reply = slot.begin().run(|| {
        FeedPreview::read(&sources, "source-a", "rss", NOW, |_, _| {
            Ok(response(200, RSS))
        })
    });
    slot.accept(reply).unwrap().unwrap();
    sources.opt_out("source-a", "rss").unwrap();
    let before = sources.clone();
    assert_eq!(
        slot.confirm_with_save(&mut sources, NOW, |_, _| -> Result<(), &str> { panic!() }),
        Some(Err(SaveError::Confirmation(ConfirmationError::Changed)))
    );
    assert_eq!(sources, before);
}

#[test]
fn fresh_preview_of_active_subscription_does_not_register_twice() {
    use std::io::Write;
    let path = std::env::temp_dir().join(format!(
        "siftivra-opt-in-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut sources = registry();
    sources.opt_out("source-a", "rss").unwrap();
    let mut slot = PreviewSlot::default();
    let mut writes = 0;
    for _ in 0..2 {
        let reply = slot.begin().run(|| {
            FeedPreview::read(&sources, "source-a", "rss", NOW, |_, _| {
                Ok(response(200, RSS))
            })
        });
        slot.accept(reply).unwrap().unwrap();
        slot.confirm_with_save(&mut sources, NOW, |source, endpoint| {
            writes += 1;
            let mut file = std::fs::File::options()
                .create_new(true)
                .write(true)
                .open(&path)?;
            write!(file, "{source}/{endpoint}")
        })
        .unwrap()
        .unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "source-a/rss");
    }
    std::fs::remove_file(path).unwrap();
    assert_eq!(writes, 1);
}

#[test]
fn active_subscription_still_requires_current_rights() {
    let mut sources = registry_with_expiry(Some(NOW + 1));
    let mut slot = PreviewSlot::default();
    let reply = slot.begin().run(|| {
        FeedPreview::read(&sources, "source-a", "rss", NOW, |_, _| {
            Ok(response(200, RSS))
        })
    });
    slot.accept(reply).unwrap().unwrap();
    assert!(matches!(
        slot.confirm_with_save(&mut sources, NOW + 2, |_, _| -> Result<(), ()> { panic!() }),
        Some(Err(SaveError::Confirmation(ConfirmationError::Policy(_))))
    ));
}
