//! The hardware mixer writer: the coalesced ALSA writer, or a recorder in tests.

#[cfg(test)]
use std::sync::Arc;
use std::time::Duration;

use azurose_audio_linux::{CoalescedHwWriter, HwGain};

/// What a test recorder collected from [`HwWriter`].
#[cfg(test)]
#[derive(Default)]
pub(crate) struct Recording {
    pub(super) gains: std::sync::Mutex<Vec<(i32, String, HwGain)>>,
    pub(super) mutes: std::sync::Mutex<Vec<(i32, String, bool)>>,
}

/// One hardware mixer stage. Production uses the coalesced ALSA writer; unit tests record the
/// exact gain/mute writes instead of touching a card.
pub(super) struct HwWriter {
    real: Option<CoalescedHwWriter>,
    #[cfg(test)]
    recording: Option<Arc<Recording>>,
}

impl HwWriter {
    pub(super) fn real() -> Self {
        Self {
            real: Some(CoalescedHwWriter::new()),
            #[cfg(test)]
            recording: None,
        }
    }

    #[cfg(test)]
    pub(super) fn recording(recording: Arc<Recording>) -> Self {
        Self {
            real: None,
            recording: Some(recording),
        }
    }

    pub(super) fn push_gain(&self, card: i32, control: impl Into<String>, gain: HwGain) {
        let control = control.into();
        if let Some(real) = &self.real {
            real.push_gain(card, control, gain);
        } else {
            #[cfg(test)]
            if let Some(recording) = &self.recording {
                recording
                    .gains
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .push((card, control, gain));
            }
        }
    }

    pub(super) fn push_mute(
        &self,
        card: i32,
        control: impl Into<String>,
        muted: bool,
        restore: HwGain,
    ) {
        let control = control.into();
        if let Some(real) = &self.real {
            real.push_mute(card, control, muted, restore);
        } else {
            #[cfg(test)]
            if let Some(recording) = &self.recording {
                recording
                    .mutes
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .push((card, control, muted));
            }
        }
    }

    pub(super) fn recently_wrote(&self, window: Duration) -> bool {
        self.real
            .as_ref()
            .is_some_and(|real| real.recently_wrote(window))
    }

    pub(super) fn write_generation(&self) -> u64 {
        self.real
            .as_ref()
            .map_or(0, |real| real.write_generation())
    }

    pub(super) async fn flush(&self) {
        if let Some(real) = &self.real {
            real.flush().await;
        }
    }

    pub(super) async fn flush_timeout(&self, timeout: Duration) {
        if let Some(real) = &self.real {
            real.flush_timeout(timeout).await;
        }
    }
}
