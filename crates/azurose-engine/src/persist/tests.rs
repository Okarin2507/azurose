//! Persist-worker tests: per-type coalescing, flush, session state/queue ordering and the
//! user-queue-before-state-file rule (R14).

use super::*;
use crate::test_util;

fn state(id: &str, position: f64) -> SessionState {
    SessionState {
        current_id: Some(id.to_owned()),
        index: 0,
        position,
        shuffle: false,
        repeat_mode: 0,
        ..SessionState::default()
    }
}

fn saved(
    state: SessionState,
    source_ids: Vec<String>,
    original_ids: Vec<String>,
    user_ids: Vec<String>,
) -> SavedSession {
    SavedSession {
        state,
        source_ids,
        original_ids,
        user_ids,
    }
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(future)
}

async fn flush(tx: &mpsc::UnboundedSender<PersistMsg>) {
    let (done_tx, done_rx) = oneshot::channel();
    tx.send(PersistMsg::Flush(done_tx)).expect("persist worker");
    tokio::time::timeout(Duration::from_secs(5), done_rx)
        .await
        .expect("persist flush timed out")
        .expect("persist flush channel");
}

#[test]
fn messages_coalesce_per_type_and_a_newer_queue_state_wins() {
    let (_guard, dir) = test_util::app_dir("persist-coalesce");
    block_on(async {
        let tx = spawn_persist_worker();
        tx.send(PersistMsg::Settings(Box::new(AppSettings {
            volume: 0.25,
            ..AppSettings::default()
        })))
        .unwrap();
        tx.send(PersistMsg::Settings(Box::new(AppSettings {
            volume: 0.75,
            ..AppSettings::default()
        })))
        .unwrap();
        tx.send(PersistMsg::SessionState(state("old", 1.0)))
            .unwrap();
        tx.send(PersistMsg::SessionQueue(saved(
            state("new", 2.0),
            ids(&["new"]),
            vec![],
            ids(&["user-1"]),
        )))
        .unwrap();
        flush(&tx).await;
    });

    let settings = AppSettings::load();
    assert!((settings.volume - 0.75).abs() < 1e-9);
    let (session, queue_ids) = SessionStore::load().expect("session files");
    assert_eq!(session.current_id.as_deref(), Some("new"));
    assert!((session.position - 2.0).abs() < 1e-9);
    assert_eq!(queue_ids, vec!["new".to_owned()]);
    assert_eq!(
        SessionStore::load_original_queue().as_deref(),
        Some(&[][..])
    );
    assert_eq!(
        SessionStore::load_user_queue().as_deref(),
        Some(&["user-1".to_owned()][..])
    );
    drop(dir);
}

#[test]
fn a_newer_standalone_session_state_wins_but_the_queue_is_still_written() {
    let (_guard, dir) = test_util::app_dir("persist-state-newer");
    block_on(async {
        let tx = spawn_persist_worker();
        tx.send(PersistMsg::SessionQueue(saved(
            state("queued", 1.0),
            ids(&["queued"]),
            ids(&["queued"]),
            ids(&["user-queued"]),
        )))
        .unwrap();
        tx.send(PersistMsg::SessionState(state("state", 3.0)))
            .unwrap();
        flush(&tx).await;
    });

    let (session, queue_ids) = SessionStore::load().expect("session files");
    assert_eq!(session.current_id.as_deref(), Some("state"));
    assert!((session.position - 3.0).abs() < 1e-9);
    assert_eq!(queue_ids, vec!["queued".to_owned()]);
    assert_eq!(
        SessionStore::load_original_queue().as_deref(),
        Some(&["queued".to_owned()][..])
    );
    assert_eq!(
        SessionStore::load_user_queue().as_deref(),
        Some(&["user-queued".to_owned()][..])
    );
    drop(dir);
}

#[test]
fn the_user_queue_is_written_before_the_state_file() {
    let (_guard, dir) = test_util::app_dir("persist-order");
    write_log::clear();
    block_on(async {
        let tx = spawn_persist_worker();
        tx.send(PersistMsg::SessionQueue(saved(
            state("current", 4.0),
            ids(&["current", "next"]),
            vec![],
            ids(&["user-current"]),
        )))
        .unwrap();
        flush(&tx).await;
    });

    assert_eq!(write_log::take(), ["queue", "original", "user", "state"]);
    assert_eq!(
        SessionStore::load_user_queue().as_deref(),
        Some(&["user-current".to_owned()][..])
    );
    drop(dir);
}
