//! Key-based scope playback checks for the bridge end-to-end run (GAP-B1).

use std::sync::Arc;

use azurose_engine::Engine;
use azurose_engine::protocol::event::EventKind as EngineEventKind;
use azurose_engine::protocol::query::LibrarySort;

use super::{block_on, wait_for};
use crate::api::library::{TrackFilter, TrackScopeDto, TrackScopeKind};
use crate::api::player;

/// Plays, queues and appends the artist "Miles" through a bare artist key.
pub(crate) fn play_artist_scope(
    engine_handle: &Arc<Engine>,
    stream: &mut azurose_engine::EventStream,
) {
    let miles = TrackScopeDto {
        kind: TrackScopeKind::Artist,
        key: Some(azurose_core::library_view::artist_key("Miles")),
        id: None,
    };
    block_on(player::play_scope(
        miles.clone(),
        LibrarySort::NameAsc,
        TrackFilter::all(),
        None,
        None,
    ))
    .expect("play artist scope");
    let current = wait_for(stream, |kind| {
        matches!(
            kind,
            EngineEventKind::Transport(
                azurose_engine::protocol::event::transport::Event::CurrentChanged { .. }
            )
        )
    });
    let EngineEventKind::Transport(
        azurose_engine::protocol::event::transport::Event::CurrentChanged { track },
    ) = current
    else {
        unreachable!()
    };
    assert_eq!(track.expect("current").key, "/m/two/01.flac");
    let artist_playing = block_on(engine_handle.snapshot()).expect("snapshot");
    assert_eq!(
        artist_playing.queue.source.descriptor.kind,
        azurose_engine::protocol::types::SourceKind::Artist
    );
    assert_eq!(
        artist_playing.queue.source.descriptor.title.as_deref(),
        Some("Miles")
    );
    // The same key-based path feeds Play next and Add to queue.
    block_on(player::insert_play_next_scope(
        miles.clone(),
        LibrarySort::NameAsc,
        TrackFilter::all(),
    ))
    .expect("artist play next");
    block_on(player::add_scope_to_queue(
        miles,
        LibrarySort::NameAsc,
        TrackFilter::all(),
    ))
    .expect("artist add to queue");
}
