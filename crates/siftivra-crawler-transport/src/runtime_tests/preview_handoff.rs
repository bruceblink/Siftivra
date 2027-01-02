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
