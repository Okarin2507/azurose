//! Direct-DAC gain/mute staging, ReplayGain on the hardware control, and PEQ/ReplayGain commands.
//!
//! Port of `legacy/desktop-iced/src/controller/audio.rs:918-1211`.

use std::path::{Path, PathBuf};
use std::time::Instant;

use azurose_audio_linux::HwGain;
use azurose_audio_mpv::MpvEngine;
use azurose_core::{PeqProfile, ReplayGainTags, read_replaygain_tags};

use super::device::{direct_gain, peq_filter_specs};
use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::NoticeKind;

/// Cache cap for ReplayGain tags read for the direct DAC's control.
const RG_TAG_CACHE_CAP: usize = 64;

impl Coordinator {
    pub(crate) fn direct_hw_gain(&self) -> HwGain {
        direct_gain(self.direct_sink_vol, self.current_vol, self.direct_rg_db)
    }

    pub(crate) fn push_direct_gain(&self) {
        if let (Some(card), Some(ctrl)) = (self.direct_card, self.direct_control.as_deref()) {
            // While muted the level is not written at all: controls without a mute switch mute
            // by level, so a gain write would let sound through. Unmuting writes it first.
            if !self.direct_muted() {
                self.hw_writer.push_gain(card, ctrl, self.direct_hw_gain());
            }
        }
    }

    pub(crate) fn direct_muted(&self) -> bool {
        self.current_muted || self.direct_sink_muted
    }

    pub(crate) fn push_direct_mute(&self) {
        if let (Some(card), Some(ctrl)) = (self.direct_card, self.direct_control.as_deref()) {
            let gain = self.direct_hw_gain();
            let muted = self.direct_muted();
            if !muted {
                // The level may be stale from while muted; set it before the switch opens.
                self.hw_writer.push_gain(card, ctrl, gain);
            }
            self.hw_writer.push_mute(card, ctrl, muted, gain);
        }
    }

    /// ReplayGain (dB) the DAC's hardware control applies for the current track in direct mode,
    /// following mpv's rules. Reads tags off the async runtime and caches them by path.
    pub(crate) async fn direct_rg_for_current(&mut self) -> f64 {
        let mode = MpvEngine::normalize_replay_gain(&self.settings.replay_gain);
        if mode == "no" || self.direct_control.is_none() || !self.direct_control_has_db {
            return 0.0;
        }
        let mut paths: Vec<String> = Vec::with_capacity(2);
        let Some(current) = self
            .queue
            .current()
            .and_then(|t| t.local_track())
            .map(|t| t.file_path.clone())
        else {
            return 0.0;
        };
        paths.push(current.clone());
        if let Some(next_local) = self
            .queue
            .next_auto()
            .and_then(|next_ref| self.queue.track_at(next_ref))
            .and_then(|t| t.local_track())
        {
            paths.push(next_local.file_path.clone());
        }
        let missing: Vec<String> = paths
            .into_iter()
            .filter(|p| !self.rg_tag_cache.contains_key(p))
            .collect();
        if !missing.is_empty() {
            let read = tokio::task::spawn_blocking(move || {
                missing
                    .into_iter()
                    .map(|p| {
                        let tags = read_replaygain_tags(Path::new(&p));
                        (p, tags)
                    })
                    .collect::<Vec<_>>()
            })
            .await
            .unwrap_or_default();
            if self.rg_tag_cache.len() + read.len() > RG_TAG_CACHE_CAP {
                self.rg_tag_cache.clear();
            }
            self.rg_tag_cache.extend(read);
        }
        self.rg_tag_cache
            .get(&current)
            .copied()
            .unwrap_or(ReplayGainTags::default())
            .gain_db(mode)
    }

    /// Re-applies the hardware ReplayGain after a track change or a mode change in direct mode.
    pub(crate) async fn refresh_direct_rg(&mut self) {
        if self.direct_card.is_none() || self.direct_control.is_none() {
            return;
        }
        let rg = self.direct_rg_for_current().await;
        if (rg - self.direct_rg_db).abs() > 0.005 {
            self.direct_rg_db = rg;
            self.push_direct_gain();
        }
        self.emit_direct_status();
    }

    pub(super) fn tell_volume_is_locked(&mut self) {
        if self.volume_lock_told {
            return;
        }
        self.volume_lock_told = true;
        self.notice(
            NoticeKind::Info,
            "Direct output · this card has no volume control: volume stays at 100%, use the DAC's own volume",
        );
    }

    pub(crate) async fn set_eq_enabled(&mut self, enabled: bool) {
        if self.direct_card.is_some() {
            self.emit(EventKind::Settings(event::settings::Event::Saved(
                Box::new(self.settings.clone()),
            )));
            return;
        }
        self.settings.eq_enabled = enabled;
        self.finish_dsp_update().await;
    }

    pub(crate) async fn apply_peq_profile(
        &mut self,
        profile: PeqProfile,
        enable_if_off: bool,
        emit_settings: bool,
    ) {
        if self.direct_card.is_some() {
            self.emit(EventKind::Settings(event::settings::Event::Saved(
                Box::new(self.settings.clone()),
            )));
            return;
        }
        let clean = profile.sanitized();
        self.settings.peq_profile = clean;
        if enable_if_off && !self.settings.eq_enabled {
            self.settings.eq_enabled = true;
            self.finish_dsp_update().await;
            return;
        }
        if self.settings.eq_enabled && !self.is_direct_output() {
            let (preamp, specs) = peq_filter_specs(&self.settings.peq_profile);
            let sr = self.current_sample_rate_hz();
            let used_af_cmd = self.mpv.update_peq_live(preamp, &specs, sr);
            self.crossfade.update_peq_live(preamp, &specs, sr);
            self.peq_af_dirty_since = used_af_cmd.then(Instant::now);
        }
        self.settings_dirty_since = Some(Instant::now());
        if emit_settings {
            self.emit(EventKind::Settings(event::settings::Event::Saved(
                Box::new(self.settings.clone()),
            )));
        }
    }

    pub(crate) async fn save_peq_profile(&mut self, profile: PeqProfile) {
        let clean = profile.sanitized();
        if let Some(existing) = self
            .settings
            .peq_profiles
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(&clean.name))
        {
            *existing = clean.clone();
        } else {
            self.settings.peq_profiles.push(clean.clone());
        }
        self.settings.peq_profile = clean.clone();
        if self.settings.eq_enabled && !self.is_direct_output() {
            let (preamp, specs) = peq_filter_specs(&self.settings.peq_profile);
            let sr = self.current_sample_rate_hz();
            let used_af_cmd = self.mpv.update_peq_live(preamp, &specs, sr);
            self.crossfade.update_peq_live(preamp, &specs, sr);
            self.peq_af_dirty_since = used_af_cmd.then(Instant::now);
        }
        self.save_settings_async();
        self.emit(EventKind::Settings(event::settings::Event::Saved(
            Box::new(self.settings.clone()),
        )));
        self.notice(NoticeKind::Success, format!("PEQ saved · {}", clean.name));
    }

    pub(crate) fn delete_peq_profile(&mut self, name: String) {
        let before = self.settings.peq_profiles.len();
        self.settings
            .peq_profiles
            .retain(|p| !p.name.eq_ignore_ascii_case(&name));
        if self.settings.peq_profiles.len() < before {
            if self.settings.peq_profile.name.eq_ignore_ascii_case(&name) {
                self.settings.peq_profile.name = "CUSTOM".to_owned();
            }
            self.save_settings_async();
            self.emit(EventKind::Settings(event::settings::Event::Saved(
                Box::new(self.settings.clone()),
            )));
            self.notice(NoticeKind::Info, format!("PEQ deleted · {}", name));
        }
    }

    pub(crate) async fn import_peq_file(&mut self, path: PathBuf) {
        let res = tokio::task::spawn_blocking(move || PeqProfile::import_file_detailed(&path))
            .await
            .unwrap_or_else(|e| Err(format!("PEQ import task failed: {e}")));
        match res {
            Ok((profile, skipped)) => {
                let name = profile.name.clone();
                let band_count = profile.bands.len();
                if let Some(existing) = self
                    .settings
                    .peq_profiles
                    .iter_mut()
                    .find(|p| p.name.eq_ignore_ascii_case(&name))
                {
                    *existing = profile.clone();
                } else {
                    self.settings.peq_profiles.push(profile.clone());
                }
                self.settings.peq_profile = profile;
                if self.direct_card.is_none() {
                    self.settings.eq_enabled = true;
                    self.apply_mpv_filters_and_gain();
                }
                self.save_settings_async();
                self.emit(EventKind::Settings(event::settings::Event::Saved(
                    Box::new(self.settings.clone()),
                )));
                let skipped_note = if skipped > 0 {
                    format!(", {skipped} unsupported skipped")
                } else {
                    String::new()
                };
                self.notice(
                    if skipped > 0 {
                        NoticeKind::Warn
                    } else {
                        NoticeKind::Success
                    },
                    format!(
                        "PEQ imported · {} ({band_count} band{}{skipped_note})",
                        name,
                        if band_count == 1 { "" } else { "s" }
                    ),
                );
            }
            Err(err) => {
                self.notice(NoticeKind::Error, format!("PEQ import failed · {err}"));
            }
        }
    }

    pub(crate) async fn export_peq_file(&mut self, profile: PeqProfile, dest: PathBuf) {
        let name = profile.name.clone();
        let res = tokio::task::spawn_blocking(move || profile.export_apo_file(&dest))
            .await
            .unwrap_or_else(|e| Err(format!("PEQ export task failed: {e}")));
        match res {
            Ok(()) => {
                self.notice(NoticeKind::Success, format!("PEQ exported · {}", name));
            }
            Err(err) => {
                self.notice(NoticeKind::Error, format!("PEQ export failed · {err}"));
            }
        }
    }

    pub(crate) async fn set_replay_gain(&mut self, mode: String) {
        if self.direct_card.is_some() && self.direct_control.is_none() {
            // Mixerless DAC: there is no hardware control to apply ReplayGain on.
            self.emit(EventKind::Settings(event::settings::Event::Saved(
                Box::new(self.settings.clone()),
            )));
            return;
        }
        self.settings.replay_gain = MpvEngine::normalize_replay_gain(&mode).to_owned();
        // In direct mode mpv keeps `replaygain=no`; the gain goes onto the DAC's control.
        self.finish_dsp_update().await;
        self.refresh_direct_rg().await;
    }

    async fn finish_dsp_update(&mut self) {
        self.apply_mpv_filters_and_gain();
        if self.direct_card.is_some() {
            self.last_sample_alteration = self.mpv.get_sample_alteration().await;
        }
        self.emit_direct_status();
        self.settings_dirty_since = Some(Instant::now());
        self.emit(EventKind::Settings(event::settings::Event::Saved(
            Box::new(self.settings.clone()),
        )));
    }
}
