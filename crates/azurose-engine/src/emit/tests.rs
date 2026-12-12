use super::*;
use crate::protocol::event::engine::Event as EngineEvent;

fn notice(text: &str) -> EventKind {
    EventKind::Engine(EngineEvent::Notice {
        kind: crate::protocol::NoticeKind::Info,
        text: text.to_owned(),
    })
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

    let mut seqs = Vec::new();
    while let Ok(event) = rx.try_recv() {
        seqs.push(event.seq);
    }
    assert_eq!(seqs, (1..=30).collect::<Vec<_>>());
    assert_eq!(emitter.latest_seq(), 30);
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

    let mut seqs = Vec::new();
    while let Ok(event) = rx.try_recv() {
        seqs.push(event.seq);
    }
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
