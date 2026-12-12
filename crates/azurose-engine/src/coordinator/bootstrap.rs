//! Coordinator construction and startup: load stores, start the services, then hand over to the
//! actor loop. Port of `legacy/desktop-iced/src/controller/mod.rs:186-429`.
//!
//! TEMPORARY(WP3.3/WP3.4): mpv, ALSA/PipeWire and the platform services are started directly
//! here; `PlaybackBackend` / `PlatformServices` replace them then.

use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::{Duration, Instant};

use azurose_audio_linux::CoalescedHwWriter;
use azurose_audio_mpv::MpvEngine;
use azurose_core::{
    Album, AppSettings, CollectionsData, CollectionsStore, CoverPaths, LibraryStore, PlayStats,
    SessionStore,
};
use azurose_online::{ArtworkProviders, DiscordRpcService, resolve_client_id};
use azurose_platform_linux::{MprisService, PowerProfileMonitor, RenderTier, TrayService};
use tokio::sync::mpsc;
use tracing::{info, warn};

use super::Coordinator;
use crate::crossfade::CrossfadeManager;
use crate::emit::Emitter;
use crate::handlers::audio;
use crate::listen_writer::spawn_listen_writer;
use crate::persist::{SavedState, spawn_persist_worker};
use crate::protocol::Command;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::snapshot::Snapshot;
use crate::queue::{PlayTracker, PlaybackQueue};
use crate::runtime::EngineOptions;

pub(crate) async fn run(
    cmd_rx: mpsc::UnboundedReceiver<Command>,
    snapshot_rx: mpsc::UnboundedReceiver<tokio::sync::oneshot::Sender<Snapshot>>,
    emitter: Emitter,
    closed: tokio::sync::watch::Sender<bool>,
    mut startup: EngineOptions,
) {
    let cold_open_uris = std::mem::take(&mut startup.open_uris);
    let mut coord = build(&mut startup, emitter).await;

    coord.sync_discord_rpc();
    coord.initialize_audio_output().await;
    coord.refresh_devices().await;
    coord.sync_folder_watcher().await;
    coord.spawn_rsgain_probe(false);
    coord.init_ytm_auth_startup();
    if !cold_open_uris.is_empty() {
        coord.open_uris(cold_open_uris).await;
    }
    coord.start_startup_sync();

    coord
        .run(cmd_rx, snapshot_rx, startup.single_instance_rx.take())
        .await;
    // Wake `next_event`/attached streams instead of letting them wait on a channel no one sends
    // to any more (the `Engine` keeps a broadcaster clone alive for future subscribers).
    let _ = closed.send(true);
}

async fn build(startup: &mut EngineOptions, emitter: Emitter) -> Coordinator {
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

    let settings = startup.settings.take().unwrap_or_else(AppSettings::load);
    let (mpv_tx, mpv_rx) = mpsc::unbounded_channel();
    let mut mpv = MpvEngine::new(mpv_tx);
    let hw_writer = CoalescedHwWriter::new();

    let enable_tray = settings.enable_tray;
    let ((power_profile, ppd_rx), mpris_res, tray_res) = tokio::join!(
        PowerProfileMonitor::start(),
        MprisService::start(),
        async move { enable_tray.then_some(TrayService::start().await) },
    );
    let mut scheme_rx = Some(azurose_platform_linux::portal::watch_color_scheme());
    let render_tier = RenderTier::resolve(power_profile);
    mpv.set_poll_interval(Duration::from_millis(render_tier.poll_interval_ms));

    let (mpris, mpris_rx) = match mpris_res {
        Ok((svc, rx)) => (Some(svc), Some(rx)),
        Err(err) => {
            warn!(error = %err, "MPRIS disabled/unavailable");
            (None, None)
        }
    };

    let (tray, tray_rx) = match tray_res {
        Some(Ok((svc, rx))) => (Some(svc), Some(rx)),
        Some(Err(err)) => {
            warn!(error = %err, "System tray unavailable");
            (None, None)
        }
        None => (None, None),
    };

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
    let (peq_preamp, peq_specs) = audio::peq_filter_specs(&settings.peq_profile);
    let crossfade = CrossfadeManager::new(
        settings.audio_device.clone(),
        settings.replay_gain.clone(),
        settings.eq_enabled,
        peq_preamp,
        peq_specs,
    );

    let mut settings = settings;
    if !azurose_core::CROSSFADE_CHOICES.contains(&settings.crossfade_seconds) {
        settings.crossfade_seconds = 0;
    }

    let mut coord = Coordinator {
        settings,
        mpv,
        mpv_rx: Some(mpv_rx),
        crossfade,
        hw_writer,
        reservation: None,
        pw_bridge: None,
        pw_rx: None,
        pw_bridge_node_id: None,
        direct_card: None,
        direct_control: None,
        direct_sink_vol: 1.0,
        direct_sink_muted: false,
        direct_rg_db: 0.0,
        rg_tag_cache: Default::default(),
        direct_hw_baseline: None,
        direct_control_has_db: false,
        pw_early_events: Vec::new(),
        default_sink_pinned: false,
        output_override: None,
        output_retries: 0,
        volume_lock_told: false,
        mpv_next: None,
        playback_failures: 0,
        last_playback_emit: None,
        seek_guard: None,
        playback_tick_mode: crate::protocol::types::PlaybackTickMode::Active,
        mpris,
        mpris_rx,
        discord_rpc,
        discord_status_rx,
        tray,
        tray_rx,
        shutting_down: false,
        persist_tx,
        power_profile,
        render_tier,
        albums: Arc::from(Vec::new()),
        collections: CollectionsData::default(),
        stats: PlayStats::default(),
        listen_tx,
        queue: PlaybackQueue::default(),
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
        current_vol: initial_vol,
        current_muted: false,
        last_audio_path: azurose_audio_mpv::AudioPath {
            input: None,
            output: None,
        },
        last_hw_params: None,
        last_sample_alteration: None,
        peq_af_dirty_since: None,
        settings_dirty_since: None,
        session_last_saved: Instant::now(),
        queue_revision: 0,
        library_generation: 0,
        settings_generation: AtomicU64::new(0),
        last_devices: Vec::new(),
        started_at: Instant::now(),
        power_profile_rx: Some(ppd_rx),
        scheme_rx: scheme_rx.take(),
        library: crate::handlers::library::LibraryState::new(),
        playlists: crate::handlers::collections::PlaylistState::new(),
        listens: crate::handlers::listens::ListenState::start(),
        lyrics: crate::handlers::lyrics::LyricsState::new(),
        tags: crate::handlers::tags::TagState::new(),
        replaygain: crate::handlers::replaygain::ReplayGainState::new(),
        ytm: crate::handlers::ytm::YtmState::new(),
        ytm_video: crate::handlers::ytm_video::YtmVideoState::new(),
        emitter,
    };

    coord.apply_render_tier();
    coord.emit(EventKind::Platform(event::platform::Event::TrayAvailable(
        coord.tray.is_some(),
    )));
    if coord.discord_rpc.is_none() {
        coord.emit(EventKind::Platform(
            event::platform::Event::DiscordRpcStatus(
                crate::protocol::types::DiscordRpcStatus::Disabled,
            ),
        ));
    }
    coord.sync_tray_toggles().await;
    coord
        .load_initial_state(library_task, saved_state_task)
        .await;

    info!(workers = crate::runtime::Engine::WORKERS, "Engine started");
    coord
}
