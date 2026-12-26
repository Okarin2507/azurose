//! The engine singleton twins for the media service (WP6.2): `engine_init`, `send`,
//! `snapshot`, `events`, the paged browse queries and `load_settings`.
//!
//! Every function here funnels into the same bridge engine slot as the frb (Dart) face
//! (`api::engine::init_bridge` over the one `azurose_engine` singleton), so the service and
//! the UI always drive one engine instance in the process (D-12/V-01). The play/queue
//! functions delegate to the frb implementations (`api::player`) — one implementation of
//! track resolution, two faces — and block on the engine runtime to do it (see
//! [`block_on_engine`] for the threading contract).
//!
//! ## Starting the engine without the UI
//!
//! Two entry points, one winner:
//!
//! * `engine_init(app_dir, backend)` — the media service calls this when it starts the
//!   process (or is started by the system/notification/boot receiver with no UI alive).
//! * `engine_register_backend(backend)` + the frb `init` — the Flutter plugin registers its
//!   backend from `onAttachedToEngine` (which runs before Dart's first call), and Dart's
//!   `init` then adopts it. Registration alone never starts the engine.
//!
//! Whichever runs first builds the engine; the other returns `reused = true` with the same
//! `engine_instance_id`. `app_dir` must be the app-private data dir (`Context.filesDir` on
//! Android): empty means the platform default, which on Android is *not* `filesDir`.

use std::future::Future;
use std::sync::{Arc, Mutex};

use azurose_core::library_view::LibrarySort;
use azurose_core::platform::NullPlatform;
use azurose_engine::EngineOptions;
use azurose_engine::protocol::query::TrackScope;

use super::backend::{BoxedBackend, ForeignBackend, MobilePlaybackBackend};
use super::backend_event::BackendEventU;
use super::events::EngineEventSink;
use super::library_types::{
    AlbumDetailU, AlbumPageU, AlbumSummaryU, ArtistPageU, ArtistSummaryU, TrackDetailU, TrackPageU,
};
use super::types::{
    BridgeInfoU, EngineCommandU, EngineErrorU, QueueScopeU, QueueSectionU, SettingsU, SnapshotU,
    TickModeU,
};

/// A foreign backend registered before the engine started, waiting for the first init to
/// adopt it. `Mutex<Option<..>>` (not `OnceLock`): adoption consumes it exactly once.
static REGISTERED_BACKEND: Mutex<Option<BoxedBackend>> = Mutex::new(None);

/// Registers `backend` for the next engine start (see the module docs). Returns `false`
/// when an engine is already running (too late — the backend is dropped) or another backend
/// is already registered (first registration wins).
///
/// The same Kotlin backend object may be registered by the plugin and passed again to
/// `engine_init` by the service: both wrap the one foreign singleton, and the loser is
/// dropped unused.
#[uniffi::export]
pub fn engine_register_backend(backend: Arc<dyn MobilePlaybackBackend>) -> bool {
    if crate::api::engine::is_running() {
        return false;
    }
    let mut slot = REGISTERED_BACKEND
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if slot.is_some() {
        return false;
    }
    *slot = Some(Box::new(ForeignBackend::new(backend)));
    true
}

/// Takes the registered foreign backend, if any. Called by the frb `init` winner path only.
pub(crate) fn take_registered_backend() -> Option<BoxedBackend> {
    REGISTERED_BACKEND
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take()
}

fn clear_registered_backend() {
    let _ = take_registered_backend();
}

/// Starts the engine with `backend`, or returns the one already running (module docs).
/// `app_dir` is ignored (and `backend` dropped) when an engine already runs.
#[uniffi::export]
pub fn engine_init(
    app_dir: String,
    backend: Arc<dyn MobilePlaybackBackend>,
) -> Result<BridgeInfoU, EngineErrorU> {
    crate::logging::init_logging();
    let info = crate::api::engine::init_bridge(Some(app_dir), move |_dir| {
        (
            EngineOptions::new(Box::new(ForeignBackend::new(backend)))
                .with_platform(Box::new(NullPlatform))
                // WP6.4: adopt a pre-registered opener (the service registers before init).
                .with_uri_opener(super::library_feed::take_registered_uri_opener())
                .with_external_feed_expected(true),
            crate::api::engine::BridgeBackend::Foreign,
        )
    });
    // Whether we won or reused, a still-registered backend can never be adopted now.
    clear_registered_backend();
    info.map(BridgeInfoU::from).map_err(EngineErrorU::from)
}

/// Identity of the running engine (0 before any init), comparable with the frb
/// `instance_id` in the same process. Log both at startup: equal values prove the service
/// and the UI share the one engine (D-12).
#[uniffi::export]
pub fn engine_instance_id() -> u64 {
    crate::api::engine::engine_ptr()
}

/// Whether a bridge engine is running (started, not stopped).
#[uniffi::export]
pub fn engine_is_running() -> bool {
    crate::api::engine::is_running()
}

/// Delivers one backend event to the running engine (plan §3.3's `engine_backend_event`).
///
/// The started foreign backend normally pushes events through the sink object it received in
/// `start`; this top-level form exists for callbacks that outlive a backend restart (and for
/// tests). Returns `false` when no backend event sink is active (engine never started with a
/// foreign backend) or the event kind is unknown to this bridge.
#[uniffi::export]
pub fn engine_backend_event(event: BackendEventU) -> bool {
    let Some(sink) = super::backend::active_sink() else {
        return false;
    };
    let Some(core) = event.to_core() else {
        return false;
    };
    sink(core);
    true
}

/// Runs `future` on the engine runtime and blocks the caller for its result.
///
/// The frb player/query functions are async; the service calls them from binder/IO threads
/// where blocking briefly is correct (track resolution reads the published feed, no disk).
/// **Never call the blocking twins from a backend callback or an engine runtime thread**:
/// the future may need the coordinator, which a re-entrant call would deadlock. The Kotlin
/// backend's player-listener callbacks hand work to the service's IO executor instead.
pub(crate) fn block_on_engine<T, F>(future: F) -> Result<T, EngineErrorU>
where
    T: Send + 'static,
    F: Future<Output = Result<T, crate::api::engine::BridgeError>> + Send + 'static,
{
    // Re-entrancy guard (review finding): when called from a Tokio runtime thread (a
    // backend callback, or any engine-runtime task), blocking here can deadlock the
    // coordinator the future is waiting on. Fail fast instead; Kotlin callers must hop
    // to an IO/binder thread first (the documented contract above).
    if tokio::runtime::Handle::try_current().is_ok() {
        return Err(EngineErrorU::Internal(
            "blocking engine call from a runtime thread would deadlock;              call it from a plain (binder/IO) thread instead"
                .to_owned(),
        ));
    }
    let engine = crate::api::engine::engine().map_err(EngineErrorU::from)?;
    let (tx, rx) = std::sync::mpsc::channel();
    let _task = engine.spawn(async move {
        let result = future.await;
        let _ = tx.send(result);
    });
    rx.recv()
        .map_err(|_| EngineErrorU::query_failed())?
        .map_err(EngineErrorU::from)
}

/// The engine's current snapshot (the service's ad-hoc read; prefer `events` for changes).
#[uniffi::export]
pub fn snapshot() -> Result<SnapshotU, EngineErrorU> {
    let engine = crate::api::engine::engine().map_err(EngineErrorU::from)?;
    let snapshot = block_on_engine(async move {
        engine
            .snapshot()
            .await
            .map_err(|_| crate::api::engine::BridgeError::engine_closed())
    })?;
    Ok(SnapshotU::from_snapshot(&snapshot))
}

/// Subscribes `sink` to engine state changes (see [`super::events`]). A newer call retires
/// the previous uniffi subscription. Fails with `NotInitialized` when no engine runs yet —
/// call `engine_init` (or let Dart's `init` adopt the registered backend) first.
#[uniffi::export]
pub fn engine_events(sink: Arc<dyn EngineEventSink>) -> Result<(), EngineErrorU> {
    let engine = crate::api::engine::engine().map_err(EngineErrorU::from)?;
    super::events::start_events(engine, sink)
}

/// Sends a payload-free command (transport toggles, rescan). Fire-and-forget: results arrive
/// as snapshots/events, never as this call's return beyond acceptance.
#[uniffi::export]
pub fn engine_send(command: EngineCommandU) -> Result<(), EngineErrorU> {
    crate::api::player::send(command.to_frb()).map_err(EngineErrorU::from)
}

/// Seeks to an absolute position in seconds (clamped at 0, must be finite).
#[uniffi::export]
pub fn engine_seek(seconds: f64) -> Result<(), EngineErrorU> {
    crate::api::player::seek(seconds).map_err(EngineErrorU::from)
}

/// Sets the linear volume (`0.0..=1.0`, clamped; must be finite).
#[uniffi::export]
pub fn engine_set_volume(volume: f64) -> Result<(), EngineErrorU> {
    crate::api::player::set_volume(volume).map_err(EngineErrorU::from)
}

/// Sets how often the engine emits position ticks. The service maps its foreground state
/// here (or leaves the engine default while the UI is alive).
#[uniffi::export]
pub fn engine_set_tick_mode(mode: TickModeU) -> Result<(), EngineErrorU> {
    crate::api::player::set_tick_mode(mode.to_frb()).map_err(EngineErrorU::from)
}

/// Starts a new playback source from library track ids. Ids that no longer exist are
/// skipped; `start_index` addresses the caller's list (pre-resolution), like the frb twin.
#[uniffi::export]
pub fn engine_play_tracks(
    track_keys: Vec<String>,
    start_index: Option<u32>,
    shuffle: Option<bool>,
) -> Result<(), EngineErrorU> {
    block_on_engine(async move {
        crate::api::player::play_source(
            azurose_engine::protocol::types::SourceDescriptor {
                kind: azurose_engine::protocol::types::SourceKind::Library,
                title: None,
                key: None,
            },
            track_keys,
            start_index,
            shuffle,
        )
        .await
    })
}

/// Plays one album by its opaque album key, in stored order.
#[uniffi::export]
pub fn engine_play_album(
    album_key: String,
    start_index: Option<u32>,
    shuffle: Option<bool>,
) -> Result<(), EngineErrorU> {
    block_on_engine(
        async move { crate::api::player::play_album(album_key, start_index, shuffle).await },
    )
}

/// Inserts tracks at the front of the user "Play next" section.
#[uniffi::export]
pub fn engine_insert_play_next(track_keys: Vec<String>) -> Result<(), EngineErrorU> {
    block_on_engine(async move { crate::api::player::insert_play_next(track_keys).await })
}

/// Appends tracks to the end of the user "Play next" section.
#[uniffi::export]
pub fn engine_add_to_queue(track_keys: Vec<String>) -> Result<(), EngineErrorU> {
    block_on_engine(async move { crate::api::player::add_to_queue(track_keys).await })
}

/// Removes one queue row.
#[uniffi::export]
pub fn engine_remove_from_queue(section: QueueSectionU, index: u32) -> Result<(), EngineErrorU> {
    crate::api::player::remove_from_queue(section.to_frb(), index).map_err(EngineErrorU::from)
}

/// Moves one queue row inside its section or across the two sections.
#[uniffi::export]
pub fn engine_move_in_queue(
    from_section: QueueSectionU,
    from_index: u32,
    to_section: QueueSectionU,
    to_index: u32,
) -> Result<(), EngineErrorU> {
    crate::api::player::move_in_queue(
        crate::api::player::QueueRefDto {
            section: from_section.to_frb(),
            index: from_index,
        },
        crate::api::player::QueueRefDto {
            section: to_section.to_frb(),
            index: to_index,
        },
    )
    .map_err(EngineErrorU::from)
}

/// Clears the whole queue, only "Play next", only the source, or everything unplayed.
#[uniffi::export]
pub fn engine_clear_queue(scope: QueueScopeU) -> Result<(), EngineErrorU> {
    crate::api::player::clear_queue(scope.to_frb()).map_err(EngineErrorU::from)
}

/// Jumps to a queue row and starts it.
#[uniffi::export]
pub fn engine_jump_to_queue(section: QueueSectionU, index: u32) -> Result<(), EngineErrorU> {
    crate::api::player::jump_to_queue(section.to_frb(), index).map_err(EngineErrorU::from)
}

/// Parses a library sort key (`"added_desc"`, `"name_asc"`, … — the twelve stored keys in
/// `azurose_core::settings::LIBRARY_SORT_KEYS`). Unknown keys are an error, never a silent
/// default: the browse tree must not sort by a guessed order.
fn parse_sort(key: &str) -> Result<LibrarySort, EngineErrorU> {
    Ok(match key {
        "added_desc" => LibrarySort::AddedDesc,
        "added_asc" => LibrarySort::AddedAsc,
        "name_asc" => LibrarySort::NameAsc,
        "name_desc" => LibrarySort::NameDesc,
        "artist_asc" => LibrarySort::ArtistAsc,
        "artist_desc" => LibrarySort::ArtistDesc,
        "year_desc" => LibrarySort::YearDesc,
        "year_asc" => LibrarySort::YearAsc,
        "played_desc" => LibrarySort::PlayedDesc,
        "played_asc" => LibrarySort::PlayedAsc,
        "plays_desc" => LibrarySort::PlaysDesc,
        "plays_asc" => LibrarySort::PlaysAsc,
        other => {
            return Err(EngineErrorU::invalid(format!(
                "unknown library sort key {other:?}"
            )));
        }
    })
}

fn page_limit(limit: u32) -> u32 {
    // The browse tree pages by Media3's page/pageSize; 500 matches the frb bridge cap so a
    // misbehaving controller asking for `Int.MAX_VALUE` rows still gets a bounded page.
    limit.min(crate::api::engine::MAX_PAGE_ROWS)
}

/// One page of the album grid — the service's browse root (`sort` is a stored sort key).
#[uniffi::export]
pub fn albums_page(
    sort: String,
    artist_key: Option<String>,
    offset: u32,
    limit: u32,
) -> Result<AlbumPageU, EngineErrorU> {
    let sort = parse_sort(&sort)?;
    let filter = match artist_key {
        Some(key) => crate::api::library::AlbumFilter::artist(key),
        None => crate::api::library::AlbumFilter::all(),
    };
    let page = block_on_engine(async move {
        crate::api::library::albums_page(sort, filter, offset, page_limit(limit)).await
    })?;
    Ok(AlbumPageU {
        items: page.items.into_iter().map(AlbumSummaryU::from).collect(),
        offset: page.offset,
        total: page.total,
        generation: page.generation,
    })
}

/// One page of the artist grid.
#[uniffi::export]
pub fn artists_page(sort: String, offset: u32, limit: u32) -> Result<ArtistPageU, EngineErrorU> {
    let sort = parse_sort(&sort)?;
    let filter = crate::api::library::ArtistFilter::all();
    let page = block_on_engine(async move {
        crate::api::library::artists_page(sort, filter, offset, page_limit(limit)).await
    })?;
    Ok(ArtistPageU {
        items: page.items.into_iter().map(ArtistSummaryU::from).collect(),
        offset: page.offset,
        total: page.total,
        generation: page.generation,
    })
}

fn parse_track_scope(
    kind: &str,
    key: Option<String>,
    id: Option<i64>,
) -> Result<TrackScope, EngineErrorU> {
    // Same requirements as the frb `TrackScopeDto::to_engine`, kept explicit here so the
    // error stays an `EngineErrorU::Invalid` (the frb validation is module-private).
    Ok(match kind {
        "all" => TrackScope::All,
        "liked" => TrackScope::Liked,
        "album" => TrackScope::Album(require_key(&key, "an album scope needs its key")?.clone()),
        "artist" => TrackScope::Artist(require_key(&key, "an artist scope needs its key")?.clone()),
        "playlist" => TrackScope::Playlist(
            id.ok_or_else(|| EngineErrorU::invalid("a playlist scope needs its id"))?,
        ),
        "smart_playlist" => TrackScope::SmartPlaylist(
            id.ok_or_else(|| EngineErrorU::invalid("a playlist scope needs its id"))?,
        ),
        other => {
            return Err(EngineErrorU::invalid(format!(
                "unknown track scope kind {other:?}"
            )));
        }
    })
}

fn require_key<'a>(key: &'a Option<String>, message: &str) -> Result<&'a String, EngineErrorU> {
    key.as_ref().ok_or_else(|| EngineErrorU::invalid(message))
}

/// One page of track details for a scope (`kind`: `"all"`, `"album"`, `"artist"`,
/// `"playlist"`, `"liked"`, `"smart_playlist"`; album/artist take `key`, playlists take
/// `id`). Rows are enriched with play URIs/covers/ReplayGain from the engine feed.
#[uniffi::export]
pub fn tracks_page(
    scope_kind: String,
    scope_key: Option<String>,
    scope_id: Option<i64>,
    sort: String,
    offset: u32,
    limit: u32,
) -> Result<TrackPageU, EngineErrorU> {
    let scope = parse_track_scope(&scope_kind, scope_key, scope_id)?;
    let sort = parse_sort(&sort)?;
    let engine = crate::api::engine::engine().map_err(EngineErrorU::from)?;
    let page_engine = Arc::clone(&engine);
    let page = block_on_engine(async move {
        page_engine
            .tracks_page(
                scope,
                sort,
                crate::api::library::TrackFilter::all(),
                offset,
                page_limit(limit),
            )
            .await
            .map_err(crate::api::engine::BridgeError::from)
    })?;
    // Enrich in order: resolve the page's keys against the published feed (duplicates in a
    // playlist scope keep their occurrences). A key that vanished falls back to its summary.
    let keys: Vec<String> = page.items.iter().map(|t| t.key.clone()).collect();
    let playables = block_on_engine(async move {
        engine
            .tracks_by_keys(&keys)
            .await
            .map_err(crate::api::engine::BridgeError::from)
    })?;
    let mut playables = playables.into_iter().peekable();
    let mut items = Vec::with_capacity(page.items.len());
    for summary in &page.items {
        // `tracks_by_keys` preserves request order and skips missing ids, so the next
        // playable matches this row exactly when its key is this row's key.
        let detail = match playables.next_if(|p| p.runtime_key() == summary.key) {
            Some(playable) => TrackDetailU::from_playable(&playable),
            None => TrackDetailU::from_summary(summary),
        };
        items.push(detail);
    }
    Ok(TrackPageU {
        items,
        offset: page.offset,
        total: page.total,
        generation: page.generation,
    })
}

/// One album with all its tracks in stored order (browse children of an album node), or
/// `None` when the key is unknown to the current library generation.
#[uniffi::export]
pub fn album_detail(album_key: String) -> Result<Option<AlbumDetailU>, EngineErrorU> {
    let engine = crate::api::engine::engine().map_err(EngineErrorU::from)?;
    let query_key = album_key.clone();
    let tracks = block_on_engine(async move {
        engine
            .album_tracks(query_key)
            .await
            .map_err(crate::api::engine::BridgeError::from)
    })?;
    if tracks.is_empty() {
        return Ok(None);
    }
    let details: Vec<TrackDetailU> = tracks.iter().map(TrackDetailU::from_playable).collect();
    Ok(Some(AlbumDetailU::from_tracks(album_key, details)))
}

/// One track by id (the tag editor's read, mobile MediaSession metadata enrichment, and
/// browse `onGetItem` for a track node), or `None` when the id is unknown. Falls back to the
/// engine's active playback `TrackRef` so non-library streams (such as `ytm:<video_id>`) still
/// carry title/artist/album/duration/cover metadata for the system media notification.
#[uniffi::export]
pub fn track_by_id(track_id: String) -> Result<Option<TrackDetailU>, EngineErrorU> {
    let engine = crate::api::engine::engine().map_err(EngineErrorU::from)?;
    // YouTube Music tracks are RAM-only (`ytm:<video_id>`) and never live in the local library
    // index; skip the `tracks_by_keys` library query roundtrip and read the snapshot directly.
    if !track_id.starts_with("ytm:") {
        let query_engine = Arc::clone(&engine);
        let lookup_id = track_id.clone();
        let tracks = block_on_engine(async move {
            query_engine
                .tracks_by_keys(std::slice::from_ref(&lookup_id))
                .await
                .map_err(crate::api::engine::BridgeError::from)
        })?;
        if let Some(track) = tracks.first() {
            return Ok(Some(TrackDetailU::from_playable(track)));
        }
    }
    let snapshot = block_on_engine(async move {
        engine
            .snapshot()
            .await
            .map_err(|_| crate::api::engine::BridgeError::engine_closed())
    })?;
    Ok(snapshot
        .playback
        .current
        .as_ref()
        .filter(|current| current.key == track_id)
        .map(TrackDetailU::from_track_ref))
}

/// The coordinator's live settings, typed for the service (see [`SettingsU`]).
#[uniffi::export]
pub fn load_settings() -> Result<SettingsU, EngineErrorU> {
    let engine = crate::api::engine::engine().map_err(EngineErrorU::from)?;
    let settings = block_on_engine(async move {
        engine
            .settings()
            .await
            .map_err(crate::api::engine::BridgeError::from)
    })?;
    Ok(SettingsU::from_settings(&settings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_keys_parse_and_unknown_keys_fail() {
        for key in azurose_core::settings::LIBRARY_SORT_KEYS {
            assert!(parse_sort(key).is_ok(), "{key} must parse");
        }
        assert!(matches!(parse_sort("bogus"), Err(EngineErrorU::Invalid(_))));
    }

    #[test]
    fn block_on_engine_fails_fast_on_a_runtime_thread() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime");
        let err = runtime
            .block_on(async {
                block_on_engine(async { Ok::<(), crate::api::engine::BridgeError>(()) })
            })
            .expect_err("re-entrant blocking call must fail fast, not deadlock");
        assert!(
            matches!(err, EngineErrorU::Internal(_)),
            "expected the re-entrancy guard error, got {err:?}"
        );
    }

    #[test]
    fn track_scopes_validate_like_the_frb_dto() {
        assert!(parse_track_scope("all", None, None).is_ok());
        assert!(parse_track_scope("album", Some("A\u{1f}B".to_owned()), None).is_ok());
        assert!(matches!(
            parse_track_scope("album", None, None),
            Err(EngineErrorU::Invalid(_))
        ));
        assert!(matches!(
            parse_track_scope("playlist", None, None),
            Err(EngineErrorU::Invalid(_))
        ));
        assert!(matches!(
            parse_track_scope("everything", None, None),
            Err(EngineErrorU::Invalid(_))
        ));
    }
}
