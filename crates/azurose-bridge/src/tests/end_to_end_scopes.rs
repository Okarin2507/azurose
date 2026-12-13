//! Key-based scope playback checks for the bridge end-to-end run (GAP-B1).

use std::sync::Arc;
use std::time::{Duration, Instant};

use azurose_engine::Engine;
use azurose_engine::protocol::snapshot::Snapshot;

use super::block_on;
use crate::api::library::{
    self, AlbumFilter, TrackFilter, TrackScopeDto, TrackScopeKind,
};
use crate::api::player::{self, QueueSectionDto};

/// Polls the engine snapshot instead of reading events: an earlier play leaves its
/// `CurrentChanged` unread, so matching the next event can observe a stale one (the pre-existing
/// end-to-end flake).
pub(crate) fn wait_for_snapshot(
    engine: &Arc<Engine>,
    pred: impl Fn(&Snapshot) -> bool,
) -> Snapshot {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let snapshot = block_on(engine.snapshot()).expect("snapshot");
        if pred(&snapshot) {
            return snapshot;
        }
        assert!(
            Instant::now() < deadline,
            "snapshot did not reach the expected state within 5 s"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn play_next_total(engine: &Arc<Engine>) -> u32 {
    block_on(engine.snapshot())
        .expect("snapshot")
        .queue
        .play_next_len
}

/// Plays, queues and appends the artist "Miles" through a bare artist key.
pub(crate) fn play_artist_scope(
    engine_handle: &Arc<Engine>,
    _stream: &mut azurose_engine::EventStream,
) {
    let miles = TrackScopeDto {
        kind: TrackScopeKind::Artist,
        key: Some(azurose_core::library_view::artist_key("Miles")),
        ..TrackScopeDto::default()
    };
    block_on(player::play_scope(
        miles.clone(),
        None,
        TrackFilter::all(),
        None,
        None,
    ))
    .expect("play artist scope");
    let playing = wait_for_snapshot(engine_handle, |snapshot| {
        snapshot.playback.current.as_ref().is_some_and(|track| {
            track.key == "/m/two/01.flac"
                && snapshot.queue.source.descriptor.kind
                    == azurose_engine::protocol::types::SourceKind::Artist
        })
    });
    assert_eq!(
        playing.queue.source.descriptor.title.as_deref(),
        Some("Miles")
    );

    let before = play_next_total(engine_handle);
    block_on(player::insert_play_next_scope(
        miles.clone(),
        None,
        TrackFilter::all(),
    ))
    .expect("artist play next");
    wait_for_snapshot(engine_handle, |snapshot| {
        snapshot.queue.play_next_len == before + 1
    });
    let page = block_on(library::queue_page(QueueSectionDto::PlayNext, 0, 100))
        .expect("play next page");
    assert_eq!(page.total, before + 1);
    assert_eq!(
        page.items.first().map(|item| item.track.key.as_str()),
        Some("/m/two/01.flac"),
        "Play next inserts at the front"
    );

    block_on(player::add_scope_to_queue(
        miles,
        None,
        TrackFilter::all(),
    ))
    .expect("artist add to queue");
    wait_for_snapshot(engine_handle, |snapshot| {
        snapshot.queue.play_next_len == before + 2
    });
    let page = block_on(library::queue_page(QueueSectionDto::PlayNext, 0, 100))
        .expect("appended page");
    assert_eq!(page.total, before + 2);
    assert_eq!(
        page.items.last().map(|item| item.track.key.as_str()),
        Some("/m/two/01.flac")
    );

    // GAP-B1/I3: the Albums tab's Play applies its sort and filter to the album grid, then plays
    // every track of every shown album in stored order.
    block_on(player::play_scope(
        TrackScopeDto {
            kind: TrackScopeKind::Albums,
            sort: Some(azurose_engine::protocol::query::LibrarySort::NameAsc),
            filter: Some(AlbumFilter {
                text: Some("album one".to_owned()),
                ..AlbumFilter::all()
            }),
            ..TrackScopeDto::default()
        },
        None,
        TrackFilter::all(),
        None,
        None,
    ))
    .expect("play album grid");
    let albums = wait_for_snapshot(engine_handle, |snapshot| {
        snapshot.playback.current.as_ref().is_some_and(|track| {
            track.key == "/m/one/01.flac"
                && snapshot.queue.source.descriptor.kind
                    == azurose_engine::protocol::types::SourceKind::Library
                && snapshot.queue.source.len == 2
        })
    });
    assert_eq!(albums.queue.source.descriptor.title.as_deref(), Some("Albums"));

    // An explicit album selection keeps the caller's album order, each album in stored order.
    block_on(player::play_scope(
        TrackScopeDto {
            kind: TrackScopeKind::AlbumKeys,
            keys: vec![
                "Album Two\u{1f}Miles".to_owned(),
                "Album One\u{1f}Ado".to_owned(),
            ],
            ..TrackScopeDto::default()
        },
        None,
        TrackFilter::all(),
        None,
        None,
    ))
    .expect("play album selection");
    wait_for_snapshot(engine_handle, |snapshot| {
        snapshot.playback.current.as_ref().is_some_and(|track| {
            track.key == "/m/two/01.flac" && snapshot.queue.source.len == 3
        })
    });
    let source = block_on(library::queue_page(QueueSectionDto::Source, 0, 10))
        .expect("source page");
    assert_eq!(
        source
            .items
            .iter()
            .map(|item| item.track.key.as_str())
            .collect::<Vec<_>>(),
        ["/m/two/01.flac", "/m/one/01.flac", "/m/one/02.flac"],
        "the selection order wins, each album in stored order"
    );
}
