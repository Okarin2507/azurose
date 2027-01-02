//! Coordinator construction and startup: load stores, start the services, then hand over to the
//! actor loop. Port of `legacy/desktop-iced/src/controller/mod.rs:186-429`.
//!
//! The audio backend and the platform services arrive in [`EngineOptions`] and are started here;
//! the engine itself has no dependency on the audio or platform crates.

use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::{Duration, Instant};

use azurose_core::platform::{
    NullPlatform, PlatformEvent, PlatformEventSender, PlatformStartup, PowerProfile, RenderTier,
};
use azurose_core::{
    Album, AppSettings, CollectionsData, CollectionsStore, CoverPaths, LibraryStore, PlayStats,
    SessionStore,
};
use azurose_online::{ArtworkProviders, DiscordRpcService, resolve_client_id};
use tokio::sync::mpsc;
use tracing::{info, warn};

use super::Coordinator;
use super::ShutdownSignals;
use crate::backend::{BackendEvent, OutputStatus};
use crate::crossfade::CrossfadeState;
use crate::emit::Emitter;
use crate::listen_writer::spawn_listen_writer;
use crate::persist::{SavedState, spawn_persist_worker};
use crate::protocol::Command;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::snapshot::Snapshot;
use crate::queue::{PlayTracker, PlaybackQueue};
use crate::runtime::EngineOptions;

/// Everything the coordinator task needs from the host at start: the protocol wiring, the startup
/// inputs and the signal streams created before any slow startup work.
pub(crate) struct CoordinatorStart {
    pub(crate) emitter: Emitter,
    pub(crate) feed: Arc<crate::queries::FeedCell>,
    pub(crate) query_cache: Arc<crate::queries::QueryCache>,
    pub(crate) closed: tokio::sync::watch::Sender<bool>,
    pub(crate) startup: EngineOptions,
    pub(crate) signals: ShutdownSignals,
    /// The host's way back into the coordinator's platform arm: the same sender the
    /// platform implementation receives at `start`, cloned into the [`Engine`](crate::Engine)
    /// handle so a host that owns a single-instance socket (the Flutter runner's pre-init)
    /// can forward a second launch's paths / Raise after startup (WP5.8).
    pub(crate) platform_events: PlatformEventSender,
    pub(crate) platform_rx: mpsc::UnboundedReceiver<PlatformEvent>,
    /// Shared active-video surface slot, cloned into the [`Engine`](crate::Engine) handle.
    pub(crate) video_surface: Arc<crate::runtime::VideoSurfaceCell>,
}

pub(crate) async fn run(
    mut cmd_rx: mpsc::UnboundedReceiver<Command>,
    snapshot_rx: mpsc::UnboundedReceiver<tokio::sync::oneshot::Sender<Snapshot>>,
    query_rx: mpsc::UnboundedReceiver<crate::queries::QueryRequest>,
    mut start: CoordinatorStart,
) {
    let cold_open_uris = std::mem::take(&mut start.startup.open_uris);
    let mut coord = build(
        &mut start.startup,
        start.emitter,
        start.feed,
        start.query_cache,
        start.platform_events.clone(),
        start.platform_rx,
        start.video_surface,
    )
    .await;

    if let Some(signal) = start.signals.early {
        // Only a signal that landed *between* the pre-registration latch read and the Tokio
        // install can be queued by both. A latch value that already existed before the streams
        // is consumed once, and a later second signal must stay queued for the force-exit arm.
        // Tokio may coalesce same-numbered standard signals, so a burst can still be seen as one;
        // that is the documented residual limit.
        if start.signals.early_before_streams.is_none() {
            let duplicate = match signal {
                libc::SIGTERM => start.signals.sigterm.as_mut(),
                libc::SIGINT => start.signals.sigint.as_mut(),
                _ => None,
            };
            if let Some(stream) = duplicate {
                let _ = tokio::time::timeout(Duration::ZERO, stream.recv()).await;
            }
        }
        // A shutdown signal arrived before the actor's own handlers existed. Startup still loaded
        // the session, so run the one signal-shutdown path: it emits `WindowCommand(Quit)`,
        // flushes settings from a closing UI, shuts down (saving the session), emits
        // `Engine::ShutdownComplete`, and force-exits on a second signal.
        info!("Early shutdown signal; saving the session and exiting");
        super::shutdown::run_signal_shutdown(
            &mut coord,
            &mut cmd_rx,
            &mut start.signals.sigterm,
            &mut start.signals.sigint,
        )
        .await;
        let _ = start.closed.send(true);
        return;
    }

    coord.sync_discord_rpc();
    coord.initialize_audio_output().await;
    coord.refresh_devices().await;
    coord.start_folder_watcher_async();
    coord.spawn_rsgain_probe(false);
    coord.init_ytm_auth_startup();
    if !cold_open_uris.is_empty() {
        coord.open_uris(cold_open_uris).await;
    }
    coord.start_startup_sync();

    coord
        .run(cmd_rx, snapshot_rx, query_rx, start.signals, start.closed)
        .await;
}

pub(crate) async fn build(
    startup: &mut EngineOptions,
    emitter: Emitter,
    feed: Arc<crate::queries::FeedCell>,
    query_cache: Arc<crate::queries::QueryCache>,
    platform_events: PlatformEventSender,
    platform_rx: mpsc::UnboundedReceiver<PlatformEvent>,
    video_surface: Arc<crate::runtime::VideoSurfaceCell>,
) -> Coordinator {
    let library_task = tokio::task::spawn_blocking(move || {
        if let Err(e) = LibraryStore::recover_stashed_covers() {
            warn!(error = %e, "Recovering stashed covers failed");
        }
        LibraryStore::load()
            .map(Arc::<[Album]>::from)
            .map_err(|e| e.to_string())
    });
    // A single result channel for off-thread startup loads: the coordinator emits every protocol
    // event, so the blocking tasks return data instead of sending `ControllerEvent`s themselves.
    let saved_state_task: tokio::task::JoinHandle<SavedState> = tokio::task::spawn_blocking(|| {
        let collections = CollectionsStore::load();
        SavedState {
            collections,
            stats: PlayStats::load(),
            session: SessionStore::load(),
            original_queue: SessionStore::load_original_queue(),
            user_queue: SessionStore::load_user_queue(),
        }
    });

    let settings = match startup.settings.take() {
        Some(s) => s,
        None => match tokio::task::spawn_blocking(AppSettings::load).await {
            Ok(s) => s,
            Err(err) => {
                warn!(error = %err, "Loading settings off-thread failed; using defaults");
                AppSettings::default()
            }
        },
    };
    let startup_undo_window = startup.undo_window;
    let startup_uri_opener = startup.uri_opener.clone();
    let startup_external_feed_expected = startup.external_feed_expected;
    let mut backend = std::mem::replace(
        &mut startup.backend,
        Box::new(crate::backend::SilentBackend::new()),
    );
    let (backend_tx, backend_rx) = mpsc::unbounded_channel::<BackendEvent>();
    backend.start(std::sync::Arc::new(move |event| {
        let _ = backend_tx.send(event);
    }));

    // The host built the OS integration (`NullPlatform` for tests/headless). The engine hands it
    // one event channel and drains that receiver in a single `select!` arm.
    let mut platform = std::mem::replace(&mut startup.platform, Box::new(NullPlatform));
    platform.start(PlatformStartup {
        events: platform_events,
        enable_tray: settings.enable_tray,
    });
    // The platform reports the live power profile in its first inbound event; until then the
    // neutral tier drives the backends but is not announced (the actor's deadline announces it if
    // the platform never reports a profile). The old iced controller awaited PPD before starting,
    // which the platform's own task does now.
    let power_profile = PowerProfile::Unknown;
    let render_tier = RenderTier::resolve(power_profile);
    backend.set_poll_interval(Duration::from_millis(render_tier.poll_interval_ms));

    let artwork_providers = ArtworkProviders::from_settings(&settings);
    azurose_online::artwork_lookup::shared_resolver().set_providers(artwork_providers.clone());
    azurose_online::artwork_lookup::shared_resolver().set_artist_sources(
        azurose_online::artwork_lookup::ArtistSources::from_settings(&settings),
    );

    let (discord_rpc, discord_status_rx) = if settings.enable_discord_rpc {
        let (tx, rx) = mpsc::unbounded_channel();
        let client_id = resolve_client_id(&settings.discord_client_id);
        let svc = DiscordRpcService::start(
            client_id,
            settings.discord_fetch_artwork,
            artwork_providers,
            CoverPaths::app_dir().join("discord-art-cache.json"),
            tx,
        );
        (Some(svc), Some(rx))
    } else {
        (None, None)
    };

    let persist_tx = spawn_persist_worker();
    let listen_tx = spawn_listen_writer();
    let initial_vol = settings.volume.clamp(0.0, 1.0);

    let mut settings = settings;
    if !azurose_core::CROSSFADE_CHOICES.contains(&settings.crossfade_seconds) {
        settings.crossfade_seconds = 0;
    }
    let ytm_video_autoplay = settings.ytm_video_autoplay;

    let mut coord = Coordinator {
        settings,
        backend,
        backend_rx: Some(backend_rx),
        crossfade: CrossfadeState::new(),
        output_status: OutputStatus::default(),
        output_override: None,
        output_retries: 0,
        volume_lock_told: false,
        mpv_next: None,
        playback_failures: 0,
        last_playback_emit: None,
        seek_guard: None,
        playback_tick_mode: crate::protocol::types::PlaybackTickMode::Active,
        discord_rpc,
        discord_status_rx,
        platform,
        platform_rx: Some(platform_rx),
        shutting_down: false,
        persist_tx,
        power_profile,
        render_tier,
        power_tier_announced: false,
        albums: Arc::from(Vec::new()),
        track_album_index: std::collections::HashMap::new(),
        collections: Arc::new(CollectionsData::default()),
        stats: Arc::new(PlayStats::default()),
        listen_tx,
        queue: PlaybackQueue::default(),
        undo: None,
        undo_next_token: 1,
        undo_window: startup_undo_window,
        pending_undo_cover_gc: Vec::new(),
        play_tracker: PlayTracker::default(),
        mpv_loaded_track_id: None,
        pending_restore_seek: None,
        crossfade_attempted_track_id: None,
        is_playing: false,
        position_s: 0.0,
        duration_s: 0.0,
        buffering: false,
        shared_vol: initial_vol,
        shared_muted: false,
        settings_dirty_since: None,
        session_last_saved: Instant::now(),
        queue_revision: 0,
        entry_gen: 0,
        library_generation: 0,
        settings_generation: AtomicU64::new(0),
        collections_generation: AtomicU64::new(0),
        stats_generation: AtomicU64::new(0),
        feed,
        query_cache,
        last_idle_trim: Instant::now(),
        feed_id: AtomicU64::new(0),
        last_devices: Vec::new(),
        last_stream_info: std::sync::Mutex::new(None),
        last_accent: std::sync::Mutex::new(None),
        last_system_dark: std::sync::Mutex::new(None),
        last_tray_available: std::sync::Mutex::new(None),
        started_at: Instant::now(),
        library: crate::handlers::library::LibraryState::new()
            .with_uri_opener(startup_uri_opener)
            .with_external_feed_expected(startup_external_feed_expected),
        playlists: crate::handlers::collections::PlaylistState::new(),
        listens: crate::handlers::listens::ListenState::start(),
        lyrics: crate::handlers::lyrics::LyricsState::new(),
        tags: crate::handlers::tags::TagState::new(),
        replaygain: crate::handlers::replaygain::ReplayGainState::new(),
        ytm: crate::handlers::ytm::YtmState::new(),
        ytm_video: crate::handlers::ytm_video::YtmVideoState::new(ytm_video_autoplay),
        video_surface,
        emitter,
    };

    coord.set_render_tier();
    if coord.discord_rpc.is_none() {
        coord.emit(EventKind::Platform(
            event::platform::Event::DiscordRpcStatus(
                crate::protocol::types::DiscordRpcStatus::Disabled,
            ),
        ));
    }
    coord.sync_tray_toggles();
    coord
        .load_initial_state(library_task, saved_state_task)
        .await;

    info!(workers = crate::runtime::Engine::WORKERS, "Engine started");
    coord
}
