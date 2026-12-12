//! Backend event reconciliation: main stream, spare crossfade stream and their failures.

use azurose_core::backend::{BackendErrorKind, BackendEvent, StreamInfo};
use tracing::warn;

use azurose_core::backend::PlaybackBackend as _;

use super::MpvBackend;
use crate::mpv_engine::{AO_INIT_FAILED, EngineEvent};

impl MpvBackend {
    pub(super) fn handle_main_event(&mut self, event: EngineEvent) {
        match event {
            EngineEvent::TimePos(position) => self.emit(BackendEvent::Position(position)),
            EngineEvent::Duration(duration) => self.emit(BackendEvent::Duration(duration)),
            EngineEvent::Pause(paused) => self.emit(BackendEvent::Pause(paused)),
            EngineEvent::FileLoaded => self.emit(BackendEvent::FileLoaded),
            EngineEvent::Buffering(buffering) => self.emit(BackendEvent::Buffering(buffering)),
            EngineEvent::EndOfFile => self.emit(BackendEvent::Ended),
            EngineEvent::AdvancedToNext(key) => {
                if let Some(item) = self.next.take() {
                    self.direct.set_item_gain(item.gain);
                    self.current = Some(item);
                }
                if self.direct.is_active() {
                    self.direct.refresh_gain(&self.engine);
                }
                self.emit(BackendEvent::Advanced { key });
            }
            EngineEvent::PlaybackFailed { path, reason } => {
                let kind = if reason == AO_INIT_FAILED {
                    BackendErrorKind::Output
                } else {
                    BackendErrorKind::Playback
                };
                self.emit(BackendEvent::Error {
                    key: path,
                    reason,
                    kind,
                });
            }
            EngineEvent::Exited => self.emit(BackendEvent::Exited),
            EngineEvent::AudioPathChanged(path) => {
                self.audio_path = path.clone();
                self.emit(BackendEvent::StreamInfo(StreamInfo {
                    audio_path: path,
                    alteration: self.direct.alteration(),
                }));
            }
        }
    }

    pub(super) fn handle_spare_event(&mut self, event: EngineEvent) {
        match event {
            EngineEvent::AudioPathChanged(path) => {
                if let Ok(mut rt) = self.crossfade.lock() {
                    rt.spare_audio_path = Some(path);
                }
            }
            EngineEvent::TimePos(position) => {
                if let Ok(mut rt) = self.crossfade.lock()
                    && rt.is_active()
                {
                    rt.spare_position_s = Some(position.max(0.0));
                }
            }
            EngineEvent::Duration(duration) => {
                if let Ok(mut rt) = self.crossfade.lock()
                    && rt.is_active()
                {
                    rt.spare_duration_s =
                        (duration.is_finite() && duration > 0.0).then_some(duration);
                }
            }
            EngineEvent::PlaybackFailed { path, reason } => {
                warn!(path, reason, "Spare crossfade mpv playback failed");
                self.fail_crossfade(&reason);
            }
            EngineEvent::Exited => {
                warn!("Spare crossfade mpv exited unexpectedly");
                self.fail_crossfade("spare stream exited");
                let mut rt = self.crossfade.lock().unwrap_or_else(|p| p.into_inner());
                rt.drop_dead_spare();
            }
            EngineEvent::FileLoaded
            | EngineEvent::Buffering(_)
            | EngineEvent::Pause(_)
            | EngineEvent::EndOfFile
            | EngineEvent::AdvancedToNext(_) => {}
        }
    }

    pub(super) fn fail_crossfade(&mut self, reason: &str) {
        let was_active = self
            .crossfade
            .lock()
            .map(|rt| rt.is_active())
            .unwrap_or(false);
        if was_active {
            self.cancel_crossfade(self.volume, self.muted);
            self.emit(BackendEvent::CrossfadeFailed(reason.to_owned()));
        }
    }

    pub(super) fn drain_events(&mut self) {
        let mut main = Vec::new();
        if let Some(rx) = self.main_rx.as_mut() {
            while let Ok(event) = rx.try_recv() {
                main.push(event);
            }
        }
        let mut spare = Vec::new();
        if let Ok(mut rt) = self.crossfade.lock()
            && let Some(rx) = rt.spare_rx.as_mut()
        {
            while let Ok(event) = rx.try_recv() {
                spare.push(event);
            }
        }
        for event in main {
            self.handle_main_event(event);
        }
        for event in spare {
            self.handle_spare_event(event);
        }
    }
}
