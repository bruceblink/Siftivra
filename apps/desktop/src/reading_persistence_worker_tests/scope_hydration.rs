use super::*;
use siftivra_core::reading::ArticleKey;

#[test]
fn scoped_hydration_preserves_queue_order_and_survives_reopen() {
    let database = TempDatabase::new();
    let a = reading_scope("node-a");
    let b = reading_scope("node-b");
    {
        let mut persistence = ReadingPersistence::open_for_profile(&database.path, &a).unwrap();
        persistence
            .set_for_scope(&a, "shared", ReadingStatus::Saved, 10)
            .unwrap();
        persistence
            .set_for_scope(&b, "shared", ReadingStatus::Hidden, 10)
            .unwrap();
    }
    for round in 0..2 {
        let worker =
            reading_persistence_worker::spawn(database.path.clone(), a.clone(), notify(), round);
        assert!(matches!(wait_event(&worker), Event::Hydrated(_)));
        assert!(matches!(wait_event(&worker), Event::Ready));
        if round == 0 {
            worker
                .try_set(a.clone(), "shared".into(), ReadingStatus::Read, 20, 1)
                .unwrap();
        }
        worker.try_hydrate_scope(7, a.clone()).unwrap();
        worker.try_hydrate_scope(8, b.clone()).unwrap();
        if round == 0 {
            assert!(matches!(
                wait_event(&worker),
                Event::WriteQueued { mutation_id: 1, .. }
            ));
            assert!(matches!(
                wait_event(&worker),
                Event::WriteApplied { mutation_id: 1, .. }
            ));
        }
        for (id, scope, status) in [(7, &a, ReadingStatus::Read), (8, &b, ReadingStatus::Hidden)] {
            match wait_event(&worker) {
                Event::ScopeHydrated {
                    request_id,
                    scope: actual,
                    result,
                } => {
                    assert_eq!(request_id, id);
                    assert_eq!(&actual, scope);
                    assert_eq!(result.unwrap(), vec![("shared".into(), status)]);
                }
                _ => panic!("expected scoped hydration"),
            }
        }
        worker.try_stop().unwrap();
        assert!(matches!(wait_event(&worker), Event::Stopped));
    }
}

#[test]
fn late_scope_hydration_cannot_replace_newer_user_action_or_scope() {
    let a = reading_scope("node-a");
    let b = reading_scope("node-b");
    let mut state = State {
        persistence_path: Some(PathBuf::from("unused-test-path")),
        ..State::default()
    };
    state.use_reading_scope(a.clone());
    let old_id = state.reading_scope_hydration.as_ref().unwrap().request_id;
    state.use_reading_scope(b.clone());
    state.use_reading_scope(a.clone());
    let current_id = state.reading_scope_hydration.as_ref().unwrap().request_id;
    assert_ne!(old_id, current_id);
    assert!(state.set_reading_status("shared", ReadingStatus::Read));
    // Simulate the write acknowledgement arriving before the old snapshot.
    assert!(
        state
            .reading_pending_updates
            .remove(&(a.clone(), "shared".into()))
            .is_some()
    );
    assert!(state.reading_pending_updates.is_empty());
    let old_snapshot = || Ok(vec![("shared".into(), ReadingStatus::Saved)]);
    state.apply_reading_scope_hydration(old_id, a.clone(), old_snapshot());
    state.apply_reading_scope_hydration(current_id, b.clone(), old_snapshot());
    state.apply_reading_scope_hydration(current_id, a.clone(), old_snapshot());
    assert_eq!(state.reading_status("shared"), ReadingStatus::Read);
    assert_eq!(
        state
            .reading_store
            .status(&b, &ArticleKey::new("shared".to_owned()).unwrap()),
        ReadingStatus::Unread
    );
    let retry_id = state.reading_scope_hydration.as_ref().unwrap().request_id;
    assert_ne!(retry_id, current_id);
    state.apply_reading_scope_hydration(
        retry_id,
        a,
        Ok(vec![("shared".into(), ReadingStatus::Read)]),
    );
    assert!(state.reading_scope_hydration.is_none());
}
