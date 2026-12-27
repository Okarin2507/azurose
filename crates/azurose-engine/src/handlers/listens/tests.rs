use std::collections::{HashMap, VecDeque};

use super::imports::link_to_library;
use super::*;
use azurose_core::listens::time::local_midnight_ms;
use azurose_online::LocalTrackRef;

#[test]
fn dev_recap_spec_parsing() {
    let now = local_midnight_ms(2026, 1, 15);
    assert_eq!(
        dev_recap_period("month", now),
        Some(RecapPeriod::Month {
            year: 2025,
            month: 12
        })
    );
    assert_eq!(dev_recap_period("year", now), Some(RecapPeriod::Year(2025)));
    assert_eq!(dev_recap_period("2024", now), Some(RecapPeriod::Year(2024)));
    assert_eq!(
        dev_recap_period("2024-03", now),
        Some(RecapPeriod::Month {
            year: 2024,
            month: 3
        })
    );
    assert_eq!(dev_recap_period("2024-13", now), None);
    assert_eq!(dev_recap_period("nope", now), None);
}

#[test]
fn recap_seen_ignores_unfinished_periods() {
    let now = local_midnight_ms(2026, 12, 6);
    let mut st = AppSettings::default();
    assert!(!apply_recap_seen(
        &mut st,
        RecapPeriod::Month {
            year: 2026,
            month: 12
        },
        now
    ));
    assert!(!apply_recap_seen(&mut st, RecapPeriod::Year(2026), now));
    assert!(st.recap_seen_month < month_key(2026, 12));
    assert!(apply_recap_seen(
        &mut st,
        RecapPeriod::Month {
            year: 2026,
            month: 11
        },
        now
    ));
    assert_eq!(st.recap_seen_month, month_key(2026, 11));
    assert!(!apply_recap_seen(
        &mut st,
        RecapPeriod::Month {
            year: 2026,
            month: 10
        },
        now
    ));
    assert!(apply_recap_seen(&mut st, RecapPeriod::Year(2025), now));
    assert_eq!(st.recap_seen_year, 2025);
}

#[test]
fn links_listens_to_library_many_to_one() {
    let local = vec![LocalTrackRef {
        id: "/m/song.flac".into(),
        title: "Song".into(),
        artist: "Artist".into(),
        album: "Album".into(),
        duration_s: 200.0,
    }];
    let mk = |ts, title: &str| Listen {
        ts,
        title: title.into(),
        artist: "Artist".into(),
        ..Default::default()
    };
    let mut v = vec![mk(1, "Song"), mk(2, "Song"), mk(3, "Else")];
    assert_eq!(link_to_library(&mut v, &local), 2);
    assert_eq!(v[0].id.as_deref(), Some("/m/song.flac"));
    assert_eq!(v[1].id.as_deref(), Some("/m/song.flac"));
    assert!(v[2].id.is_none());
}

#[test]
fn recap_cache_evicts_only_the_oldest_entry() {
    let mut recaps = HashMap::new();
    let mut order = VecDeque::new();
    for request in 1..=RECAP_CACHE as u64 {
        cache_recap(&mut recaps, &mut order, request, RecapSummary::default());
    }
    assert_eq!(recaps.len(), RECAP_CACHE);
    assert_eq!(order.len(), RECAP_CACHE);

    // The ninth summary evicts request 1 and keeps the other seven cached.
    cache_recap(&mut recaps, &mut order, 9, RecapSummary::default());
    assert_eq!(recaps.len(), RECAP_CACHE);
    assert!(!recaps.contains_key(&1));
    assert!(recaps.contains_key(&2));
    assert!(recaps.contains_key(&9));
    assert_eq!(order.front(), Some(&2));
    assert_eq!(order.back(), Some(&9));

    // Refreshing a cached id moves it to the back without growing the order.
    cache_recap(&mut recaps, &mut order, 5, RecapSummary::default());
    assert_eq!(recaps.len(), RECAP_CACHE);
    assert_eq!(order.len(), RECAP_CACHE);
    assert_eq!(order.back(), Some(&5));
    assert_eq!(order.iter().filter(|id| **id == 5).count(), 1);
}

#[test]
fn listens_count_queries_are_parked_until_the_history_loads() {
    let (msg_tx, _msg_rx) = tokio::sync::mpsc::unbounded_channel();
    let mut state = ListenState {
        store: Arc::new(ListenStore::new()),
        current: None,
        msg_rx: None,
        msg_tx,
        load_rx: None,
        loaded: false,
        pending: Vec::new(),
        deferred: Vec::new(),
        pending_counts: Vec::new(),
        import_buffer: None,
        epoch: 0,
        last_due: None,
        recaps: HashMap::new(),
        recap_order: VecDeque::new(),
    };

    let (reply, mut rx) = tokio::sync::oneshot::channel();
    state.pending_counts.push(reply);
    state.answer_pending_counts();
    assert!(
        rx.try_recv().is_err(),
        "not-yet-loaded history must not answer 0"
    );
    assert_eq!(state.pending_counts.len(), 1);

    // The load lands with two listens (plus one finalised meanwhile, applied by
    // handle_listens_loaded before it flushes parked counts).
    let mut store = ListenStore::new();
    store.push_local(Listen {
        ts: 1,
        title: "One".into(),
        ..Default::default()
    });
    store.push_local(Listen {
        ts: 2,
        title: "Two".into(),
        ..Default::default()
    });
    state.store = Arc::new(store);
    state.loaded = true;
    state.answer_pending_counts();

    assert_eq!(rx.try_recv(), Ok(2));
    assert!(state.pending_counts.is_empty());
}

/// End to end through the coordinator: a `ListensCount` query that arrives before the
/// history has loaded is parked by `handle_query_request` (not answered with the empty
/// store's 0) and answered by `handle_listens_loaded` with the loaded total plus the
/// listens finalised meanwhile.
#[test]
fn a_listens_count_query_before_load_is_answered_when_the_history_lands() {
    use crate::backend::SilentBackend;
    use crate::emit::Emitter;
    use crate::queries::{FeedCell, QueryRequest};
    use crate::runtime::EngineOptions;
    use tokio::sync::oneshot::error::TryRecvError;

    let (_guard, _dir) = crate::test_util::app_dir("listens-count-parked");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime");
    runtime.block_on(async {
        let (emitter, _events) = Emitter::channel();
        let mut startup =
            EngineOptions::new(Box::new(SilentBackend::new())).with_settings(AppSettings {
                enable_tray: false,
                enable_discord_rpc: false,
                watch_folders: false,
                scan_on_startup: false,
                ..AppSettings::default()
            });
        let (platform_tx, platform_rx) =
            tokio::sync::mpsc::unbounded_channel::<azurose_core::platform::PlatformEvent>();
        let platform_events = azurose_core::platform::PlatformEventSender::new(move |event| {
            let _ = platform_tx.send(event);
        });
        let mut coord = crate::coordinator::build_for_tests(
            &mut startup,
            emitter,
            FeedCell::new(),
            crate::queries::QueryCache::new(),
            platform_events,
            platform_rx,
            std::sync::Arc::new(std::sync::RwLock::new(None)),
        )
        .await;
        assert!(!coord.listens.loaded, "the run loop delivers the load, not build");

        let (reply, mut rx) = tokio::sync::oneshot::channel();
        coord.handle_query_request(QueryRequest::ListensCount { reply });
        assert_eq!(
            rx.try_recv(),
            Err(TryRecvError::Empty),
            "a not-yet-loaded history must not answer 0"
        );

        // One listen finalised before the load landed, then two loaded from disk.
        coord.listens.pending.push(Listen {
            ts: 3,
            title: "Three".into(),
            ..Default::default()
        });
        let mut store = ListenStore::new();
        for (ts, title) in [(1, "One"), (2, "Two")] {
            store.push_local(Listen {
                ts,
                title: title.into(),
                ..Default::default()
            });
        }
        coord.handle_listens_loaded(Some(store));
        assert_eq!(rx.try_recv(), Ok(3));
        assert!(coord.listens.pending_counts.is_empty());

        // Once loaded, a query is answered immediately.
        let (reply, mut rx) = tokio::sync::oneshot::channel();
        coord.handle_query_request(QueryRequest::ListensCount { reply });
        assert_eq!(rx.try_recv(), Ok(3));
    });
}
