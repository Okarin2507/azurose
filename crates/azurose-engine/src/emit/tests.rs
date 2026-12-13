use tokio::sync::broadcast::error::TryRecvError;

use super::*;
use crate::protocol::event::engine::Event as EngineEvent;

fn notice(text: &str) -> EventKind {
    EventKind::Engine(EngineEvent::Notice {
        kind: crate::protocol::NoticeKind::Info,
        text: text.to_owned(),
        code: None,
        params: Vec::new(),
    })
}

fn seqs(rx: &mut broadcast::Receiver<Event>) -> Vec<u64> {
    let mut seqs = Vec::new();
    while let Ok(event) = rx.try_recv() {
        seqs.push(event.seq);
    }
    seqs
}

#[test]
fn seq_is_strictly_increasing_across_clones() {
    let (emitter, mut rx) = Emitter::channel();
    let a = emitter.clone();
    let b = emitter.clone();

    assert_eq!(emitter.latest_seq(), 0);
    for i in 0..10 {
        assert_eq!(a.emit(notice("a")), i * 3 + 1);
        assert_eq!(b.emit(notice("b")), i * 3 + 2);
        assert_eq!(emitter.emit(notice("c")), i * 3 + 3);
    }

    assert_eq!(seqs(&mut rx), (1..=30).collect::<Vec<_>>());
    assert_eq!(emitter.latest_seq(), 30);
}

#[test]
fn every_subscriber_receives_the_same_stream() {
    let (emitter, mut first) = Emitter::channel();
    let mut second = emitter.subscribe();

    for _ in 0..10 {
        emitter.emit(notice("both"));
    }

    let expected = (1..=10).collect::<Vec<_>>();
    assert_eq!(seqs(&mut first), expected);
    assert_eq!(seqs(&mut second), expected);
    assert_eq!(emitter.latest_seq(), 10);
}

#[test]
fn a_lagging_subscriber_sees_lagged_instead_of_a_silent_gap() {
    let (emitter, mut rx) = Emitter::with_capacity(2);
    for _ in 0..5 {
        emitter.emit(notice("fast"));
    }

    match rx.try_recv() {
        Err(TryRecvError::Lagged(skipped)) => assert_eq!(skipped, 3),
        other => panic!("expected Lagged(3), got {other:?}"),
    }
    // The receiver continues from the oldest event the ring still holds.
    assert_eq!(rx.try_recv().map(|e| e.seq), Ok(4));
    assert_eq!(rx.try_recv().map(|e| e.seq), Ok(5));
}

#[test]
fn concurrent_emissions_get_unique_increasing_numbers() {
    let (emitter, mut rx) = Emitter::channel();

    std::thread::scope(|scope| {
        for t in 0..4 {
            let emitter = emitter.clone();
            scope.spawn(move || {
                for _ in 0..50 {
                    emitter.emit(notice(&format!("t{t}")));
                }
            });
        }
    });

    let mut seqs = seqs(&mut rx);
    seqs.sort_unstable();
    assert_eq!(seqs, (1..=200).collect::<Vec<_>>());
}

#[test]
fn emit_after_the_subscriber_is_gone_still_advances() {
    let (emitter, rx) = Emitter::channel();
    drop(rx);
    assert_eq!(emitter.emit(notice("nobody listens")), 1);
    assert_eq!(emitter.latest_seq(), 1);
}
