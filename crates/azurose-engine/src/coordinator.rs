//! The coordinator actor: one task, one `select!` loop, one event sequencer.
//!
//! Every backend event, timer, signal and [`Command`] lands here. Handlers live in
//! [`crate::handlers`] and only mutate coordinator state; every protocol [`Event`] is emitted from
//! this actor through [`Emitter`], so `seq` is monotonic even while off-thread work runs.
//!
//! The loop and shutdown order are a straight port of `legacy/desktop-iced/src/controller/mod.rs`.

mod bootstrap;
mod shutdown;
mod snapshot;

/// Builds a coordinator without running its loop, for handler unit tests.
#[cfg(test)]
pub(crate) use bootstrap::build as build_for_tests;

use std::future::pending;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use azurose_core::platform::{PlatformEvent, PlatformServices, PowerProfile, RenderTier};
use azurose_core::{Album, AppSettings, CollectionsData, PlayStats};
use azurose_online::{DiscordRpcService, DiscordRpcStatus};
use tokio::sync::{mpsc, oneshot};
use tracing::{info, warn};

use crate::backend::{BackendEvent, CrossfadeMode, OutputStatus};
use crate::crossfade::CrossfadeState;
use crate::emit::Emitter;
use crate::handlers::collections::PlaylistState;
use crate::handlers::library::LibraryState;
use crate::handlers::listens::ListenState;
use crate::handlers::lyrics::LyricsState;
use crate::handlers::replaygain::ReplayGainState;
use crate::handlers::tags::TagState;
use crate::handlers::ytm::YtmState;
use crate::handlers::ytm_video::YtmVideoState;
use crate::protocol::Command;
use crate::protocol::command::engine;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::snapshot::Snapshot;
use crate::protocol::types::{DeviceOption, NoticeCode, NoticeKind, NoticeParam, PlaybackTickMode};
use crate::queries::{FeedCell, LibraryFeed, QueryRequest};
use crate::queue::{PlayTracker, PlaybackQueue};

pub(crate) use bootstrap::CoordinatorStart;
pub(crate) use bootstrap::run;

/// How long the actor holds back the neutral power tier while the platform reports its first
/// profile. A platform with no profile (headless, no power-profiles-daemon) gets the neutral tier
/// after this deadline; a reporting platform normally answers well inside it.
const POWER_TIER_DEADLINE: Duration = Duration::from_millis(500);

/// The coordinator's whole mutable state.
pub(crate) struct Coordinator {
    pub(crate) settings: AppSettings,
    /// The audio backend (libmpv on the desktop, a foreign backend on mobile).
    pub(crate) backend: Box<dyn crate::backend::PlaybackBackend>,
    pub(crate) backend_rx: Option<mpsc::UnboundedReceiver<BackendEvent>>,
    /// The engine-side state of the running crossfade; the backend executes it.
    pub(crate) crossfade: CrossfadeState,
    /// The last output/bit-perfect status the backend reported.
    pub(crate) output_status: OutputStatus,
    /// A fallback to the system output while the saved Direct device is unavailable.
    pub(crate) output_override: Option<String>,
    pub(crate) output_retries: u32,
    pub(crate) volume_lock_told: bool,
    pub(crate) mpv_next: Option<crate::protocol::types::QueueRef>,
    pub(crate) playback_failures: u32,
    pub(crate) last_playback_emit: Option<(Instant, i64, bool, f64)>,
    /// The last seek's target and when it was sent: a `time-pos` reply already in flight still
    /// carries the old position and must not move the seek bar back.
    pub(crate) seek_guard: Option<(f64, Instant)>,
    pub(crate) playback_tick_mode: PlaybackTickMode,
    pub(crate) discord_rpc: Option<DiscordRpcService>,
    pub(crate) discord_status_rx: Option<mpsc::UnboundedReceiver<DiscordRpcStatus>>,
    /// The host's OS integration; every publish goes through it (`NullPlatform` in tests).
    pub(crate) platform: Box<dyn PlatformServices>,
    /// Inbound platform events (media keys, tray, power, colour scheme, second launch).
    pub(crate) platform_rx: Option<mpsc::UnboundedReceiver<PlatformEvent>>,
    pub(crate) shutting_down: bool,
    pub(crate) persist_tx: mpsc::UnboundedSender<crate::persist::PersistMsg>,
    pub(crate) power_profile: PowerProfile,
    pub(crate) render_tier: RenderTier,
    /// A `PowerTierChanged` was emitted: the platform's first profile arrived or the deadline
    /// in [`Coordinator::run`] fired.
    pub(crate) power_tier_announced: bool,
    pub(crate) albums: Arc<[Album]>,
    /// The collections, shared with the query feed. Mutations go through `Arc::make_mut`.
    pub(crate) collections: Arc<CollectionsData>,
    /// The play stats, shared with the query feed. Mutations go through `Arc::make_mut`.
    pub(crate) stats: Arc<PlayStats>,
    pub(crate) listen_tx: mpsc::UnboundedSender<crate::listen_writer::ListenWriterMsg>,
    pub(crate) queue: PlaybackQueue,
    /// The single undo slot (GAP-E4); `None` when nothing is undoable.
    pub(crate) undo: Option<crate::undo::UndoSlot>,
    /// The next undo token. Tokens are never reused, so a stale button cannot match a new slot.
    pub(crate) undo_next_token: u64,
    /// How long an undo slot stays valid; [`crate::undo::UNDO_WINDOW`] outside tests.
    pub(crate) undo_window: Duration,
    /// Covers whose undo slot was dropped: released after the next persist flush.
    pub(crate) pending_undo_cover_gc: Vec<String>,
    pub(crate) play_tracker: PlayTracker,
    pub(crate) mpv_loaded_track_id: Option<String>,
    pub(crate) pending_restore_seek: Option<f64>,
    pub(crate) crossfade_attempted_track_id: Option<String>,
    pub(crate) is_playing: bool,
    pub(crate) position_s: f64,
    pub(crate) duration_s: f64,
    pub(crate) buffering: bool,
    /// App volume (0..=1). The single volume stage the engine knows: the backend maps it to
    /// mpv, the Direct hardware control or the bridge sink.
    pub(crate) shared_vol: f64,
    pub(crate) shared_muted: bool,
    pub(crate) settings_dirty_since: Option<Instant>,
    pub(crate) session_last_saved: Instant,
    /// Bumped for every `QueueChanged` so clients can invalidate cached pages.
    pub(crate) queue_revision: u64,
    /// Bumped when the queue's current entry (row) moves to another row or is removed/replaced,
    /// including a second copy of the same id; a retry, resume, resolve completion or repeat-one
    /// replay of the same row keeps it. Only `sync_entry_gen` writes it, from the queue's flag.
    /// The queue undo slot compares it so a duplicate id cannot hide an entry change.
    pub(crate) entry_gen: u64,
    /// Library load counter for `Library::Changed` (core has no generation of its own).
    pub(crate) library_generation: u64,
    /// Bumped together with every `Settings::Saved` event; `Snapshot` exposes it.
    ///
    /// Atomic because `emit` takes `&self` everywhere (position ticks, volume echoes) and the
    /// coordinator future must stay `Send`.
    pub(crate) settings_generation: AtomicU64,
    /// Bumped with every `Collections::Updated`; `Snapshot` exposes it.
    pub(crate) collections_generation: AtomicU64,
    /// Bumped with every `Collections::StatsUpdated`; `Snapshot` exposes it.
    pub(crate) stats_generation: AtomicU64,
    /// The slot the coordinator publishes the immutable [`LibraryFeed`] into before emitting a
    /// library/collections/stats event (see `crate::queries`).
    pub(crate) feed: Arc<FeedCell>,
    /// Bumped on every feed publish (one monotonic id for the whole feed, see [`LibraryFeed`]).
    pub(crate) feed_id: AtomicU64,
    /// The last `DevicesUpdated` list, so a snapshot can label the selected output.
    pub(crate) last_devices: Vec<DeviceOption>,
    /// The last `StreamInfoUpdated` payload (YouTube Music); kept for late attach.
    pub(crate) last_stream_info: Mutex<Option<crate::protocol::types::StreamInfo>>,
    /// The last `AccentPaletteChanged` payload; kept for late attach.
    pub(crate) last_accent: Mutex<Option<crate::protocol::snapshot::AccentSnapshot>>,
    /// The last `SystemColorScheme` preference the platform reported.
    pub(crate) last_system_dark: Mutex<Option<bool>>,
    /// The last `TrayAvailable` the platform reported.
    pub(crate) last_tray_available: Mutex<Option<bool>>,
    /// Monotonic engine start, for `Position::at_mono_ms`.
    pub(crate) started_at: Instant,
    pub(crate) library: LibraryState,
    pub(crate) playlists: PlaylistState,
    pub(crate) listens: ListenState,
    pub(crate) lyrics: LyricsState,
    pub(crate) tags: TagState,
    pub(crate) replaygain: ReplayGainState,
    pub(crate) ytm: YtmState,
    pub(crate) ytm_video: YtmVideoState,
    /// The active decoded-video surface (P10), shared with the engine handle so the platform
    /// texture C-ABI can read frames. Cleared as soon as the coordinator drops the surface.
    #[cfg_attr(not(feature = "ytm"), allow(dead_code))] // only the ytm video handler publishes it
    pub(crate) video_surface: Arc<std::sync::RwLock<Option<Arc<dyn crate::backend::VideoSurface>>>>,
    pub(crate) emitter: Emitter,
}

pub(crate) async fn recv_opt<T>(rx: &mut Option<mpsc::UnboundedReceiver<T>>) -> Option<T> {
    match rx.as_mut() {
        Some(receiver) => receiver.recv().await,
        None => pending().await,
    }
}

/// The signal streams the host prepared before the actor started, plus a signal that arrived
/// before Tokio's handlers existed ([`crate::early_signal`]).
pub(crate) struct ShutdownSignals {
    pub(crate) sigterm: Option<tokio::signal::unix::Signal>,
    pub(crate) sigint: Option<tokio::signal::unix::Signal>,
    pub(crate) early: Option<i32>,
    /// The early latch value read *before* Tokio's streams existed. `None` means a signal seen in
    /// `early` landed in the install window and may also be queued by Tokio.
    pub(crate) early_before_streams: Option<i32>,
}

impl Coordinator {
    /// The protocol reference for one track, with the album key resolved against the album's
    /// own artist (WP5.6): a track's `artist` can differ from its album artist on compilations,
    /// while the library route keys albums by `(name, album artist)`.
    pub(crate) fn track_ref(
        &self,
        track: &azurose_core::PlayableTrack,
    ) -> crate::protocol::types::TrackRef {
        let album_artist = track.local_track().and_then(|local| {
            self.albums
                .iter()
                .find(|album| album.tracks.iter().any(|t| t.id == local.id))
                .map(|album| album.artist.as_str())
        });
        crate::protocol::types::TrackRef::from_playable(track, album_artist)
    }

    /// The single sequencer: every protocol event goes through here.
    ///
    /// Bumping `settings_generation` here (rather than at each saved-settings call site) keeps
    /// every `Settings::Saved` producer in step with the snapshot field. The same applies to
    /// `collections_generation` / `stats_generation`, and those two plus `Library::Changed`
    /// publish the query feed *before* the event goes out (WP3.5).
    pub(crate) fn emit(&self, kind: EventKind) -> u64 {
        match &kind {
            EventKind::Settings(event::settings::Event::Saved(_)) => {
                self.settings_generation.fetch_add(1, Ordering::Relaxed);
            }
            EventKind::Collections(event::collections::Event::Updated) => {
                self.collections_generation.fetch_add(1, Ordering::Relaxed);
                self.publish_feed();
            }
            EventKind::Collections(event::collections::Event::StatsUpdated) => {
                self.stats_generation.fetch_add(1, Ordering::Relaxed);
                self.publish_feed();
            }
            // `emit_library_changed` bumped `library_generation` and replaced `albums` already.
            EventKind::Library(event::library::Event::Changed { .. }) => self.publish_feed(),
            // Sporadic platform/audio payloads are kept so a late attach sees them in the
            // snapshot instead of waiting for the next occurrence (they may never emit again).
            EventKind::Audio(event::audio::Event::StreamInfoUpdated(info)) => {
                *self
                    .last_stream_info
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(info.clone());
            }
            EventKind::Transport(event::transport::Event::AccentPaletteChanged {
                palette,
                track_id,
            }) => {
                *self
                    .last_accent
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) =
                    Some(crate::protocol::snapshot::AccentSnapshot {
                        palette: *palette,
                        track_id: track_id.clone(),
                    });
            }
            EventKind::Platform(platform) => match platform {
                event::platform::Event::SystemColorScheme { dark } => {
                    *self
                        .last_system_dark
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(*dark);
                }
                event::platform::Event::TrayAvailable(available) => {
                    *self
                        .last_tray_available
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(*available);
                }
                _ => {}
            },
            _ => {}
        }
        self.emitter.emit(kind)
    }

    /// Publishes the immutable feed a library page is computed from.
    ///
    /// Runs *before* the event that describes the change reaches subscribers, so a query issued
    /// after a host saw the event reads a feed at least as new as that event. Only `Arc` clones
    /// and one atomic increment happen here; grouping and sorting stay with the query tasks.
    pub(crate) fn publish_feed(&self) {
        self.feed.publish(Arc::new(LibraryFeed {
            feed_id: self.feed_id.fetch_add(1, Ordering::Relaxed) + 1,
            albums: Arc::clone(&self.albums),
            library_generation: self.library_generation,
            stats: Arc::clone(&self.stats),
            stats_generation: self.stats_generation.load(Ordering::Relaxed),
            collections: Arc::clone(&self.collections),
            collections_generation: self.collections_generation.load(Ordering::Relaxed),
        }));
    }

    /// Sets the app volume.
    pub(crate) fn set_master_volume(&mut self, volume: f64) {
        self.shared_vol = volume.clamp(0.0, 1.0);
    }

    /// Sets the app mute.
    pub(crate) fn set_master_muted(&mut self, muted: bool) {
        self.shared_muted = muted;
    }

    pub(crate) fn notice(&self, kind: NoticeKind, text: impl Into<String>) {
        self.notice_coded(kind, text, None, Vec::new());
    }

    /// Emits a coded notice (GAP-E6): `code`/`params` let the host localize the message while
    /// `text` stays the English fallback for hosts that do not (CLI, logs).
    pub(crate) fn notice_coded(
        &self,
        kind: NoticeKind,
        text: impl Into<String>,
        code: Option<NoticeCode>,
        params: Vec<NoticeParam>,
    ) {
        let text = text.into();
        // Toasts are transient; keep a copy in the log so a missed message can still be read.
        let code_name = code.map(|c| c.as_str());
        match kind {
            NoticeKind::Error | NoticeKind::Warn => warn!(?kind, ?code_name, "{text}"),
            NoticeKind::Info | NoticeKind::Success => info!(?kind, ?code_name, "{text}"),
        }
        self.emit(EventKind::Engine(event::engine::Event::Notice {
            kind,
            text,
            code,
            params,
        }));
    }

    /// Emits `Audio::OutputDeviceLost` when the selected device vanished from `next` (GAP-E9).
    ///
    /// `prev` is the device list before the update. Only a device that was present before and
    /// is selected now counts, so the first device list (or an unrelated unplug) stays silent.
    /// The lost device's label comes from the previous list.
    pub(crate) fn note_output_device_lost(&self, prev: &[DeviceOption], next: &[DeviceOption]) {
        let selected = &self.settings.audio_device;
        if selected.is_empty() || selected == "auto" {
            return;
        }
        if next.iter().any(|device| &device.id == selected) {
            return;
        }
        let Some(lost) = prev.iter().find(|device| &device.id == selected) else {
            return;
        };
        self.emit(EventKind::Audio(event::audio::Event::OutputDeviceLost {
            device_id: lost.id.clone(),
            device_name: lost.label.clone(),
        }));
        self.notice_coded(
            NoticeKind::Error,
            format!("{0} is not available. Choose another output.", lost.label),
            Some(NoticeCode::OutputDeviceLost),
            vec![
                NoticeParam::new("device_id", lost.id.clone()),
                NoticeParam::new("device_name", lost.label.clone()),
            ],
        );
    }

    pub(crate) fn effective_poll_interval(&self) -> Duration {
        match self.playback_tick_mode {
            PlaybackTickMode::Active => Duration::from_millis(self.render_tier.poll_interval_ms),
            PlaybackTickMode::Unfocused => {
                Duration::from_millis(self.render_tier.poll_interval_ms.max(500))
            }
            PlaybackTickMode::Paused => {
                Duration::from_millis(self.render_tier.poll_interval_ms.max(1500))
            }
        }
    }

    /// Applies the current profile to the backends without announcing a tier.
    ///
    /// Used at bootstrap: the engine needs a poll interval immediately, but the neutral
    /// `Unknown` tier is not announced while the platform may still report the real profile.
    pub(crate) fn set_render_tier(&mut self) {
        self.render_tier = RenderTier::resolve(self.power_profile);
        let interval = self.effective_poll_interval();
        self.backend.set_poll_interval(interval);
    }

    pub(crate) fn apply_render_tier(&mut self) {
        self.set_render_tier();
        self.power_tier_announced = true;
        self.emit(EventKind::Platform(
            event::platform::Event::PowerTierChanged {
                profile: protocol_power_profile(self.power_profile),
                tier: protocol_render_tier(self.render_tier),
            },
        ));
    }

    async fn handle_command(&mut self, cmd: Command) {
        match cmd {
            Command::Transport(cmd) => self.handle_transport_command(cmd).await,
            Command::Audio(cmd) => self.handle_audio_command(cmd).await,
            Command::Settings(cmd) => match cmd {
                crate::protocol::command::settings::Command::Update(next) => {
                    self.apply_updated_settings(*next).await;
                }
                crate::protocol::command::settings::Command::UpdateUiState(patch) => {
                    self.apply_ui_state_patch(patch);
                }
            },
            Command::Collections(cmd) => self.handle_collections_command(cmd).await,
            Command::Playlists(cmd) => self.handle_playlists_command(cmd),
            Command::Library(cmd) => self.handle_library_command(cmd).await,
            Command::Tags(cmd) => self.handle_tags_command(cmd).await,
            Command::Lyrics(cmd) => self.handle_lyrics_command(cmd),
            Command::History(cmd) => self.route_listen_command(cmd),
            Command::Ytm(cmd) => self.handle_ytm_command(cmd).await,
            // `Engine::Shutdown` is handled by the select loop before dispatch.
            Command::Engine(engine::Command::Shutdown) => {}
            Command::Engine(engine::Command::Undo { token }) => self.undo(token).await,
        }
    }

    /// The main actor loop. Shutdown is signalled by a command, SIGTERM/SIGINT or a closed channel.
    async fn run(
        mut self,
        mut cmd_rx: mpsc::UnboundedReceiver<Command>,
        snapshot_rx: mpsc::UnboundedReceiver<oneshot::Sender<Snapshot>>,
        query_rx: mpsc::UnboundedReceiver<QueryRequest>,
        mut signals: ShutdownSignals,
        closed: tokio::sync::watch::Sender<bool>,
    ) {
        let mut hw_poll_tick = tokio::time::interval(Duration::from_secs(1));
        hw_poll_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut fade_interval = tokio::time::interval(Duration::from_millis(40));
        fade_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut sigterm = signals.sigterm.take();
        let mut sigint = signals.sigint.take();
        let mut snapshot_rx = Some(snapshot_rx);
        let mut query_rx = Some(query_rx);
        let power_tier_deadline = tokio::time::Instant::now() + POWER_TIER_DEADLINE;

        loop {
            tokio::select! {
                _ = async { match sigterm.as_mut() {
                    Some(s) => { s.recv().await; }
                    None => pending::<()>().await,
                }} => {
                    info!("Received SIGTERM; shutting down cleanly");
                    shutdown::run_signal_shutdown(&mut self, &mut cmd_rx, &mut sigterm, &mut sigint)
                        .await;
                    break;
                }
                _ = async { match sigint.as_mut() {
                    Some(s) => { s.recv().await; }
                    None => pending::<()>().await,
                }} => {
                    info!("Received SIGINT; shutting down cleanly");
                    shutdown::run_signal_shutdown(&mut self, &mut cmd_rx, &mut sigterm, &mut sigint)
                        .await;
                    break;
                }
                cmd = cmd_rx.recv() => {
                    match cmd {
                        Some(Command::Engine(engine::Command::Shutdown)) | None => {
                            self.shutdown().await;
                            self.emit(EventKind::Engine(event::engine::Event::ShutdownComplete));
                            break;
                        }
                        Some(c) => self.handle_command(c).await,
                    }
                }
                // The actor is the snapshot producer: at this instant `latest_seq` is the seq of
                // the last emitted event and the state matches it exactly.
                reply = recv_opt(&mut snapshot_rx) => {
                    match reply {
                        Some(reply) => {
                            let _ = reply.send(self.snapshot());
                        }
                        None => {
                            // Every `Engine` is gone; nothing can request a snapshot again.
                            snapshot_rx = None;
                        }
                    }
                }
                // Queue pages, recaps, collections, stats and settings: small reads answered
                // between two events. Library pages never take this path.
                request = recv_opt(&mut query_rx) => {
                    match request {
                        Some(request) => self.handle_query_request(request),
                        None => query_rx = None,
                    }
                }
                evt = recv_opt(&mut self.backend_rx) => {
                    match evt {
                        Some(e) => self.handle_backend_event(e).await,
                        None => self.backend_rx = None,
                    }
                }
                _ = fade_interval.tick(), if self.crossfade.is_active()
                    && self.backend.caps().crossfade == CrossfadeMode::EngineSpare => {
                    self.step_crossfade_tick().await;
                }
                platform_evt = recv_opt(&mut self.platform_rx) => {
                    match platform_evt {
                        Some(evt) => self.handle_platform_event(evt).await,
                        None => self.platform_rx = None,
                    }
                }
                // The platform reports its live profile in its first event; until it does (or a
                // headless platform never does), the neutral tier is held back so a slow
                // power-profiles-daemon does not flash animations/polling at the wrong tier.
                _ = tokio::time::sleep_until(power_tier_deadline), if !self.power_tier_announced => {
                    self.apply_render_tier();
                }
                // The single undo slot expires on its own; the UI is told to withdraw the button.
                _ = async {
                    match self.undo.as_ref() {
                        Some(slot) => tokio::time::sleep_until(
                            tokio::time::Instant::from_std(slot.deadline),
                        )
                        .await,
                        None => pending::<()>().await,
                    }
                } => {
                    self.expire_undo().await;
                }
                discord_st = recv_opt(&mut self.discord_status_rx) => {
                    match discord_st {
                        Some(st) => {
                            self.emit(EventKind::Platform(
                                event::platform::Event::DiscordRpcStatus(
                                    protocol_discord_status(st),
                                ),
                            ));
                        }
                        None => self.discord_status_rx = None,
                    }
                }
                watch_paths = recv_opt(&mut self.library.watch_rx) => {
                    match watch_paths {
                        Some(paths) => self.handle_watched_paths(paths),
                        None => self.library.watch_rx = None,
                    }
                }
                scan_msg = recv_opt(&mut self.library.scan_rx) => {
                    self.handle_scan_msg(scan_msg).await;
                }
                rg_apply_msg = recv_opt(&mut self.library.rg_apply_rx) => {
                    self.handle_external_rg_msg(rg_apply_msg).await;
                }
                online_msg = recv_opt(&mut self.library.online_rx) => {
                    self.handle_library_online_msg(online_msg).await;
                }
                tag_msg = recv_opt(&mut self.tags.done_rx) => {
                    self.handle_tag_msg(tag_msg).await;
                }
                pl_msg = recv_opt(&mut self.playlists.io_rx) => {
                    self.handle_playlist_io_msg(pl_msg).await;
                }
                listen_msg = recv_opt(&mut self.listens.msg_rx) => {
                    self.handle_listens_msg(listen_msg).await;
                }
                listen_load = recv_opt(&mut self.listens.load_rx) => {
                    self.handle_listens_loaded(listen_load);
                }
                lyrics_msg = recv_opt(&mut self.lyrics.msg_rx) => {
                    self.handle_lyrics_msg(lyrics_msg);
                }
                rg_msg = recv_opt(&mut self.replaygain.msg_rx) => {
                    self.handle_rg_msg(rg_msg).await;
                }
                ytm_msg = recv_opt(&mut self.ytm.msg_rx) => {
                    self.handle_ytm_msg(ytm_msg).await;
                }
                ytm_video_msg = recv_opt(&mut self.ytm_video.msg_rx) => {
                    self.handle_ytm_video_msg(ytm_video_msg).await;
                }
                _ = hw_poll_tick.tick() => {
                    self.refresh_active_playback_watch();
                    self.poll_external_mixer_and_save().await;
                    self.expire_hidden_ytm_video();
                    self.flush_pending_undo_covers().await;
                }
            }
        }
        // Mark the engine closed *before* the snapshot/query receivers (parameters) drop, so an
        // attach that fails with `Closed` can rely on `Engine::is_closed()` being true.
        let _ = closed.send(true);
    }
}

pub(crate) fn unix_signal(
    kind: tokio::signal::unix::SignalKind,
) -> Option<tokio::signal::unix::Signal> {
    tokio::signal::unix::signal(kind).ok()
}

fn protocol_power_profile(profile: PowerProfile) -> crate::protocol::types::PowerProfile {
    match profile {
        PowerProfile::Performance => crate::protocol::types::PowerProfile::Performance,
        PowerProfile::PowerSaver => crate::protocol::types::PowerProfile::PowerSaver,
        PowerProfile::Unknown => crate::protocol::types::PowerProfile::Unknown,
    }
}

fn protocol_render_tier(tier: RenderTier) -> crate::protocol::types::RenderTier {
    crate::protocol::types::RenderTier {
        enable_animations: tier.enable_animations,
        poll_interval_ms: tier.poll_interval_ms,
        scan_threads: tier.scan_threads,
    }
}

fn protocol_discord_status(status: DiscordRpcStatus) -> crate::protocol::types::DiscordRpcStatus {
    match status {
        DiscordRpcStatus::Disabled => crate::protocol::types::DiscordRpcStatus::Disabled,
        DiscordRpcStatus::WaitingForDiscord => {
            crate::protocol::types::DiscordRpcStatus::WaitingForDiscord
        }
        DiscordRpcStatus::Connected => crate::protocol::types::DiscordRpcStatus::Connected,
        DiscordRpcStatus::Rejected => crate::protocol::types::DiscordRpcStatus::Rejected,
    }
}
