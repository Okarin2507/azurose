//! PEQ profiles, the DSP chain and per-item ReplayGain tags.
//!
//! PEQ commands keep their behaviour from `legacy/desktop-iced/src/controller/audio.rs:918-1211`;
//! the actual `af` chain and the Direct-DAC gain are applied by the backend.

use std::path::{Path, PathBuf};
use std::time::Instant;

use azurose_core::{
    PeqProfile, PlayableTrack, ReplayGainTags, Track, read_replaygain_tags,
};

use crate::backend::{MediaItem, MediaSource, ReplayGainMode};
use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::NoticeKind;

/// Cache cap for ReplayGain tags read for the Direct DAC's hardware control.
const RG_TAG_CACHE_CAP: usize = 64;

impl Coordinator {
    /// The backend item for a queue track, including the ReplayGain tags the Direct path needs.
    pub(crate) fn media_item(&mut self, track: &PlayableTrack) -> Option<MediaItem> {
        let local = track.local_track()?;
        Some(
            MediaItem {
                key: track.runtime_key().to_owned(),
                source: MediaSource::LocalFile(PathBuf::from(&local.file_path)),
                gain: self.track_gain(local),
                bits_per_sample: local.bits_per_sample,
            },
        )
    }

    /// ReplayGain tags for a local file, read only on a Direct output (mpv applies them itself
    /// everywhere else). Cached per path; the ReplayGain handler drops entries it rewrites.
    fn track_gain(&mut self, track: &Track) -> Option<ReplayGainTags> {
        if !self.is_direct_output() {
            return None;
        }
        let path = track.file_path.clone();
        if let Some(tags) = self.rg_tag_cache.get(&path) {
            return Some(*tags);
        }
        let tags = read_replaygain_tags(Path::new(&path));
        if self.rg_tag_cache.len() + 1 > RG_TAG_CACHE_CAP {
            self.rg_tag_cache.clear();
        }
        self.rg_tag_cache.insert(path, tags);
        Some(tags)
    }

    /// Drops a cached tag read after a ReplayGain scan rewrote the file.
    pub(crate) fn forget_track_gain(&mut self, path: &Path) {
        self.rg_tag_cache.remove(&path.to_string_lossy().into_owned());
    }

    pub(crate) async fn set_eq_enabled(&mut self, enabled: bool) {
        if self.output_status.direct_active {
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
        if self.output_status.direct_active {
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
            self.apply_dsp_live();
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
            self.apply_dsp_live();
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
                if !self.output_status.direct_active {
                    self.settings.eq_enabled = true;
                    self.apply_dsp();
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
        if self.output_status.direct_active && self.output_status.mixer_control.is_none() {
            // Mixerless DAC: there is no hardware control to apply ReplayGain on.
            self.emit(EventKind::Settings(event::settings::Event::Saved(
                Box::new(self.settings.clone()),
            )));
            return;
        }
        self.settings.replay_gain = ReplayGainMode::from_setting(&mode).as_setting().to_owned();
        self.finish_dsp_update().await;
    }

    async fn finish_dsp_update(&mut self) {
        self.apply_dsp();
        self.emit_direct_status();
        self.settings_dirty_since = Some(Instant::now());
        self.emit(EventKind::Settings(event::settings::Event::Saved(
            Box::new(self.settings.clone()),
        )));
    }
}
