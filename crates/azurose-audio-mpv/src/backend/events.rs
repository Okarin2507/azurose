//! Backend event reconciliation: main stream, spare crossfade stream and their failures.
//!
//! The worker awaits both mpv event channels and pushes the translated events to the engine; it
//! never waits for the engine to poll.

use azurose_core::backend::{BackendErrorKind, BackendEvent, StreamInfo};
use tracing::warn;

use super::direct;
use super::worker::{BackendWorker, Command};
use crate::mpv_engine::{AO_INIT_FAILED, EngineEvent};

impl BackendWorker {
    pub(super) fn handle_main_event(&mut self, event: EngineEvent) {
        match event {
            EngineEvent::TimePos(position) => self.emit(BackendEvent::Position(position)),
            EngineEvent::Duration(duration) => self.emit(BackendEvent::Duration(duration)),
            EngineEvent::Pause(paused) => self.emit(BackendEvent::Pause(paused)),
            EngineEvent::FileLoaded => self.emit(BackendEvent::FileLoaded),
            EngineEvent::Buffering(buffering) => self.emit(BackendEvent::Buffering(buffering)),
            EngineEvent::EndOfFile => self.emit(BackendEvent::Ended),
            EngineEvent::AdvancedToNext(key) => {
                let mut promoted = None;
                if let Some(item) = self.next.take() {
                    self.direct.set_item_gain(item.gain);
                    promoted = Some(item.clone());
                    self.current = Some(item);
                }
                if self.direct.is_active() {
                    self.direct.refresh_gain();
                }
                if let Some(item) = promoted {
                    // The Direct DAC's ReplayGain follows the gapless advance; a missing tag
                    // read is started now and applied through `Command::ItemGain`.
                    self.spawn_gain_read_if_needed(&item);
                }
                self.emit(BackendEvent::Advanced { key });
            }
            EngineEvent::PlaybackFailed { path, reason } => {
                let kind = if reason == AO_INIT_FAILED {
                    BackendErrorKind::Output
                } else {
                    BackendErrorKind::Playback
                };
                if kind == BackendErrorKind::Output {
                    // Naming the card's holders means walking `/proc`: do that off the worker
                    // and report the failure when the answer is in.
                    self.report_output_failure(path, reason);
                } else {
                    self.emit(BackendEvent::Error {
                        key: path,
                        reason,
                        kind,
                        holders: Vec::new(),
                    });
                }
            }
            EngineEvent::Exited => {
                // The main engine owns the fade's volume; cancel before the coordinator hears
                // about the exit so the spare stops and the UI never sees a half-faded track.
                self.crossfade.cancel(&self.engine, self.volume, self.muted);
                self.emit(BackendEvent::Exited);
                self.running.store(false, std::sync::atomic::Ordering::Release);
                self.video_supported
                    .store(false, std::sync::atomic::Ordering::Release);
            }
            EngineEvent::AudioPathChanged(path) => {
                self.audio_path = path.clone();
                self.emit(BackendEvent::StreamInfo(StreamInfo {
                    audio_path: path,
                    alteration: self.direct.alteration(),
                    bit_perfect_reasons: self.direct.bit_perfect_reasons(),
                }));
            }
        }
    }

    pub(super) fn handle_spare_event(&mut self, event: EngineEvent) {
        match event {
            EngineEvent::AudioPathChanged(path) => {
                if self.crossfade.is_active() {
                    self.crossfade.spare_audio_path = Some(path);
                }
            }
            EngineEvent::TimePos(position) => {
                if self.crossfade.is_active() {
                    self.crossfade.spare_position_s = Some(position.max(0.0));
                }
            }
            EngineEvent::Duration(duration) => {
                if self.crossfade.is_active() {
                    self.crossfade.spare_duration_s =
                        (duration.is_finite() && duration > 0.0).then_some(duration);
                }
            }
            EngineEvent::PlaybackFailed { path, reason } => {
                warn!(path, reason, "Spare crossfade mpv playback failed");
                // The old controller logged a spare failure and fell back silently; the engine
                // clears its fade state on `CrossfadeFailed` without raising a notice.
                self.fail_crossfade(&reason);
            }
            EngineEvent::Exited => {
                warn!("Spare crossfade mpv exited unexpectedly");
                self.fail_crossfade("spare stream exited");
                self.crossfade.drop_dead_spare();
            }
            EngineEvent::FileLoaded
            | EngineEvent::Buffering(_)
            | EngineEvent::Pause(_)
            | EngineEvent::EndOfFile
            | EngineEvent::AdvancedToNext(_) => {}
        }
    }

    pub(super) fn handle_bridge_event(&mut self, event: direct::BridgeEvent) {
        let outcome = self.direct.on_bridge_event(event);
        if let Some(muted) = outcome.app_muted {
            // Mixerless Direct: the bridge's mute *is* the app mute. Apply it through the
            // normal path so mpv is muted too, not just the reported state.
            self.set_mute_impl(muted);
            self.emit(BackendEvent::VolumeChanged {
                volume: self.volume,
                muted,
            });
        }
        if outcome.status_changed {
            self.emit(BackendEvent::Status(self.status_sync()));
        }
    }

    /// Scans `/proc` for the card's holders off the worker and reports the output failure
    /// through the command channel once the scan is done.
    fn report_output_failure(&self, key: String, reason: String) {
        let device = self.direct.device().map(str::to_owned);
        let commands = self.commands.clone();
        tokio::spawn(async move {
            let holders = match device {
                Some(device) => tokio::task::spawn_blocking(move || direct::pcm_holders(&device))
                    .await
                    .unwrap_or_default(),
                None => Vec::new(),
            };
            let _ = commands.send(Command::OutputFailure {
                key,
                reason,
                holders,
            });
        });
    }

    pub(super) fn fail_crossfade(&mut self, reason: &str) {
        if self.crossfade.is_active() {
            self.crossfade.cancel(&self.engine, self.volume, self.muted);
            self.emit(BackendEvent::CrossfadeFailed(reason.to_owned()));
        }
    }
}
