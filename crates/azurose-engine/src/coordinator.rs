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

use std::collections::HashMap;
use std::future::pending;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use azurose_audio_linux::{
    AlsaHwParams, BridgeEvent, CoalescedHwWriter, DeviceReservation, HwVolume, PipeWireBridge,
};
use azurose_audio_mpv::{AudioPath, EngineEvent, MpvEngine};
use azurose_core::{Album, AppSettings, CollectionsData, PlayStats, ReplayGainTags};
use azurose_online::{DiscordRpcService, DiscordRpcStatus};
use azurose_platform_linux::{MprisCommand, MprisService, PowerProfile, RenderTier, TrayCommand};
use tokio::sync::{mpsc, oneshot};
use tracing::{info, warn};

use crate::crossfade::CrossfadeManager;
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
use crate::protocol::types::{DeviceOption, NoticeKind, PlaybackTickMode};
use crate::queue::{PlayTracker, PlaybackQueue};

pub(crate) use bootstrap::run;

/// The coordinator's whole mutable state.
pub(crate) struct Coordinator {
    pub(crate) settings: AppSettings,
    pub(crate) mpv: MpvEngine,
    pub(crate) mpv_rx: Option<mpsc::UnboundedReceiver<EngineEvent>>,
    pub(crate) crossfade: CrossfadeManager,
    pub(crate) hw_writer: CoalescedHwWriter,
    pub(crate) reservation: Option<DeviceReservation>,
    pub(crate) pw_bridge: Option<PipeWireBridge>,
    pub(crate) pw_rx: Option<mpsc::UnboundedReceiver<BridgeEvent>>,
    pub(crate) pw_bridge_node_id: Option<u32>,
    pub(crate) direct_card: Option<i32>,
    pub(crate) direct_control: Option<String>,
    /// Direct mode's system volume stage (the bridge sink; PipeWire's sink level before direct).
    pub(crate) direct_sink_vol: f64,
    pub(crate) direct_sink_muted: bool,
    /// ReplayGain (dB) currently applied on the direct DAC's hardware control.
    pub(crate) direct_rg_db: f64,
    pub(crate) rg_tag_cache: HashMap<String, ReplayGainTags>,
    /// Last mixer reading in direct mode with the hw writer generation it was taken at.
    pub(crate) direct_hw_baseline: Option<(u64, Option<HwVolume>, Option<bool>)>,
    /// The direct DAC's control has a dB scale (ReplayGain needs one).
    pub(crate) direct_control_has_db: bool,
    /// Bridge events received while connecting, replayed once direct state is set.
    pub(crate) pw_early_events: Vec<BridgeEvent>,
    /// The bridge pinned the system default sink; a recovery file records the previous one.
    pub(crate) default_sink_pinned: bool,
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
    pub(crate) mpris: Option<MprisService>,
    pub(crate) mpris_rx: Option<mpsc::UnboundedReceiver<MprisCommand>>,
    pub(crate) discord_rpc: Option<DiscordRpcService>,
    pub(crate) discord_status_rx: Option<mpsc::UnboundedReceiver<DiscordRpcStatus>>,
    pub(crate) tray: Option<azurose_platform_linux::TrayService>,
    pub(crate) tray_rx: Option<mpsc::UnboundedReceiver<TrayCommand>>,
    pub(crate) shutting_down: bool,
    pub(crate) persist_tx: mpsc::UnboundedSender<crate::persist::PersistMsg>,
    pub(crate) power_profile: PowerProfile,
    pub(crate) render_tier: RenderTier,
    pub(crate) albums: Arc<[Album]>,
    pub(crate) collections: CollectionsData,
    pub(crate) stats: PlayStats,
    pub(crate) listen_tx: mpsc::UnboundedSender<crate::listen_writer::ListenWriterMsg>,
    pub(crate) queue: PlaybackQueue,
    pub(crate) play_tracker: PlayTracker,
    pub(crate) mpv_loaded_track_id: Option<String>,
    pub(crate) pending_restore_seek: Option<f64>,
    pub(crate) crossfade_attempted_track_id: Option<String>,
    pub(crate) is_playing: bool,
    pub(crate) position_s: f64,
    pub(crate) duration_s: f64,
    pub(crate) buffering: bool,
    pub(crate) shared_vol: f64,
    pub(crate) shared_muted: bool,
    pub(crate) current_vol: f64,
    pub(crate) current_muted: bool,
    pub(crate) last_audio_path: AudioPath,
    pub(crate) last_hw_params: Option<AlsaHwParams>,
    pub(crate) last_sample_alteration: Option<String>,
    /// Live `af-command` edits were sent and mpv's `af` property still needs a settled sync.
    pub(crate) peq_af_dirty_since: Option<Instant>,
    pub(crate) settings_dirty_since: Option<Instant>,
    pub(crate) session_last_saved: Instant,
    /// Bumped for every `QueueChanged` so clients can invalidate cached pages.
    pub(crate) queue_revision: u64,
    /// Library load counter for `Library::Changed` (core has no generation of its own).
    pub(crate) library_generation: u64,
    /// Bumped together with every `Settings::Saved` event; `Snapshot` exposes it.
    ///
    /// Atomic because `emit` takes `&self` everywhere (position ticks, volume echoes) and the
    /// coordinator future must stay `Send`.
    pub(crate) settings_generation: AtomicU64,
    /// The last `DevicesUpdated` list, so a snapshot can label the selected output.
    pub(crate) last_devices: Vec<DeviceOption>,
    /// Monotonic engine start, for `Position::at_mono_ms`.
    pub(crate) started_at: Instant,
    pub(crate) power_profile_rx: Option<mpsc::UnboundedReceiver<PowerProfile>>,
    pub(crate) scheme_rx: Option<mpsc::UnboundedReceiver<bool>>,
    pub(crate) library: LibraryState,
    pub(crate) playlists: PlaylistState,
    pub(crate) listens: ListenState,
    pub(crate) lyrics: LyricsState,
    pub(crate) tags: TagState,
    pub(crate) replaygain: ReplayGainState,
    pub(crate) ytm: YtmState,
    pub(crate) ytm_video: YtmVideoState,
    pub(crate) emitter: Emitter,
}

pub(crate) async fn recv_opt<T>(rx: &mut Option<mpsc::UnboundedReceiver<T>>) -> Option<T> {
    match rx.as_mut() {
        Some(receiver) => receiver.recv().await,
        None => pending().await,
    }
}

impl Coordinator {
    /// The single sequencer: every protocol event goes through here.
    ///
    /// Bumping `settings_generation` here (rather than at each saved-settings call site) keeps
    /// every `Settings::Saved` producer in step with the snapshot field.
    pub(crate) fn emit(&self, kind: EventKind) -> u64 {
        if matches!(&kind, EventKind::Settings(event::settings::Event::Saved(_))) {
            self.settings_generation.fetch_add(1, Ordering::Relaxed);
        }
        self.emitter.emit(kind)
    }

    pub(crate) fn notice(&self, kind: NoticeKind, text: impl Into<String>) {
        let text = text.into();
        // Toasts are transient; keep a copy in the log so a missed message can still be read.
        match kind {
            NoticeKind::Error | NoticeKind::Warn => warn!(?kind, "{text}"),
            NoticeKind::Info | NoticeKind::Success => info!(?kind, "{text}"),
        }
        self.emit(EventKind::Engine(event::engine::Event::Notice {
            kind,
            text,
        }));
    }

    pub(crate) fn apply_render_tier(&mut self) {
        self.render_tier = RenderTier::resolve(self.power_profile);
        let interval = Duration::from_millis(self.render_tier.poll_interval_ms);
        self.mpv.set_poll_interval(interval);
        self.crossfade.set_poll_interval(interval);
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
        }
    }

    /// The main actor loop. Shutdown is signalled by a command, SIGTERM/SIGINT or a closed channel.
    async fn run(
        mut self,
        mut cmd_rx: mpsc::UnboundedReceiver<Command>,
        snapshot_rx: mpsc::UnboundedReceiver<oneshot::Sender<Snapshot>>,
        mut single_instance_rx: Option<
            mpsc::UnboundedReceiver<azurose_platform_linux::SingleInstanceCommand>,
        >,
    ) {
        let mut hw_poll_tick = tokio::time::interval(Duration::from_secs(1));
        hw_poll_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut fade_interval = tokio::time::interval(Duration::from_millis(40));
        fade_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut sigterm = unix_signal(tokio::signal::unix::SignalKind::terminate());
        let mut sigint = unix_signal(tokio::signal::unix::SignalKind::interrupt());
        let mut snapshot_rx = Some(snapshot_rx);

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
                evt = recv_opt(&mut self.mpv_rx) => {
                    match evt {
                        Some(e) => self.handle_mpv_event(e).await,
                        None => self.mpv_rx = None,
                    }
                }
                spare_evt = recv_opt(&mut self.crossfade.spare_rx) => {
                    match spare_evt {
                        Some(e) => self.handle_spare_mpv_event(e).await,
                        None => {
                            self.crossfade.spare_rx = None;
                            if self.crossfade.is_active() {
                                self.crossfade.cancel(&self.mpv, self.shared_vol, self.shared_muted);
                            }
                        }
                    }
                }
                _ = fade_interval.tick(), if self.crossfade.is_active() => {
                    self.step_crossfade().await;
                }
                pw_evt = recv_opt(&mut self.pw_rx) => {
                    match pw_evt {
                        Some(e) => self.handle_pw_bridge_event(e).await,
                        None => {
                            self.handle_pw_bridge_event(BridgeEvent::Disconnected(
                                "event channel closed".to_owned(),
                            ))
                            .await;
                        }
                    }
                }
                ppd = recv_opt(&mut self.power_profile_rx) => {
                    match ppd {
                        Some(profile) => {
                            self.power_profile = profile;
                            self.apply_render_tier();
                        }
                        None => self.power_profile_rx = None,
                    }
                }
                dark = recv_opt(&mut self.scheme_rx) => {
                    match dark {
                        Some(dark) => {
                            self.emit(EventKind::Platform(
                                event::platform::Event::SystemColorScheme { dark },
                            ));
                        }
                        None => self.scheme_rx = None,
                    }
                }
                mpris_cmd = recv_opt(&mut self.mpris_rx) => {
                    match mpris_cmd {
                        Some(mc) => self.handle_mpris_command(mc).await,
                        None => self.mpris_rx = None,
                    }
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
                tray_cmd = recv_opt(&mut self.tray_rx) => {
                    match tray_cmd {
                        Some(tc) => self.handle_tray_command(tc).await,
                        None => {
                            self.tray_rx = None;
                            self.tray = None;
                            self.emit(EventKind::Platform(event::platform::Event::TrayAvailable(false)));
                        }
                    }
                }
                si_cmd = recv_opt(&mut single_instance_rx) => {
                    match si_cmd {
                        Some(azurose_platform_linux::SingleInstanceCommand::Raise) => {
                            self.emit(EventKind::Platform(event::platform::Event::WindowCommand(
                                crate::protocol::types::WindowAction::Raise,
                            )));
                        }
                        Some(azurose_platform_linux::SingleInstanceCommand::OpenUris(uris)) => {
                            self.open_uris(uris).await;
                            self.emit(EventKind::Platform(event::platform::Event::WindowCommand(
                                crate::protocol::types::WindowAction::Raise,
                            )));
                        }
                        None => single_instance_rx = None,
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
                }
            }
        }
    }
}

fn unix_signal(kind: tokio::signal::unix::SignalKind) -> Option<tokio::signal::unix::Signal> {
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
