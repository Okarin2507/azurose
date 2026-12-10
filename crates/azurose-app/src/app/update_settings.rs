use std::time::Duration;

use azurose_core::{
    PEQ_MAX_BANDS, PEQ_MAX_FREQ, PEQ_MAX_GAIN, PEQ_MAX_PREAMP, PEQ_MAX_Q, PEQ_MIN_FREQ,
    PEQ_MIN_GAIN, PEQ_MIN_PREAMP, PEQ_MIN_Q, PeqBand, PeqFilterType, PeqProfile,
};
use azurose_linux::{
    ArtworkProviders, pick_music_files, pick_music_folders, pick_peq_export_file,
    pick_peq_import_file,
};
use iced::{Point, Task};

use super::{App, Message};
use crate::media::artist_art::{ArtistKey, ArtistSource};
use crate::overlays::context_menu;
use crate::controller::{ControllerCommand, NoticeKind};
use crate::motion;
use crate::ui::reorder;
use crate::ui::smooth_scroll;
use azurose_linux::artwork_lookup::ArtistSources;

impl App {
    pub(super) fn handle_settings_and_ui_message(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::SetEqEnabled(enabled) => {
                if self.direct_active {
                    return Task::none();
                }
                self.settings.eq_enabled = enabled;
                let _ = self.cmd_tx.send(ControllerCommand::SetEqEnabled(enabled));
                Task::none()
            }
            Message::SelectPeqProfile(name) => {
                if self.direct_active {
                    return Task::none();
                }
                let found = self
                    .settings
                    .peq_profiles
                    .iter()
                    .find(|p| p.name.eq_ignore_ascii_case(&name))
                    .cloned()
                    .or_else(|| PeqProfile::find_builtin(&name));
                if let Some(profile) = found {
                    self.peq_ui.saving_profile = false;
                    self.peq_ui.selected_band = None;
                    self.settings.peq_profile = profile.clone();
                    self.peq_ui.sync_from_profile(&self.settings.peq_profile);
                    let _ = self.cmd_tx.send(ControllerCommand::ApplyPeqProfile {
                        profile,
                        enable_if_off: true,
                        emit_settings: true,
                    });
                }
                Task::none()
            }
            Message::TogglePeqSaveBar(open) => {
                self.peq_ui.saving_profile = open;
                if open {
                    let cur = self.settings.peq_profile.name.trim();
                    self.peq_ui.profile_name_buf = if cur.is_empty()
                        || cur.eq_ignore_ascii_case("CUSTOM")
                        || PeqProfile::is_builtin_name(cur)
                    {
                        "My PEQ".to_owned()
                    } else {
                        cur.to_owned()
                    };
                }
                Task::none()
            }
            Message::PeqSaveNameChanged(name) => {
                self.peq_ui.profile_name_buf = name.chars().take(64).collect();
                Task::none()
            }
            Message::SavePeqProfileSubmit => {
                let trimmed = self.peq_ui.profile_name_buf.trim();
                if trimmed.is_empty() {
                    return self
                        .toasts
                        .push(NoticeKind::Warn, "PEQ · enter a profile name".to_owned());
                }
                if PeqProfile::is_builtin_name(trimmed) {
                    return self.toasts.push(
                        NoticeKind::Warn,
                        "PEQ · choose a name different from built-in presets".to_owned(),
                    );
                }
                let mut profile = self.settings.peq_profile.clone();
                profile.name = trimmed.to_owned();
                self.peq_ui.saving_profile = false;
                self.settings.peq_profile = profile.clone();
                let _ = self.cmd_tx.send(ControllerCommand::SavePeqProfile(profile));
                Task::none()
            }
            Message::DeletePeqProfile(name) => {
                let _ = self.cmd_tx.send(ControllerCommand::DeletePeqProfile(name));
                Task::none()
            }
            Message::ResetPeqFlat => {
                if self.direct_active {
                    return Task::none();
                }
                let flat = PeqProfile::flat();
                self.peq_ui.selected_band = None;
                self.peq_ui.saving_profile = false;
                self.settings.peq_profile = flat.clone();
                self.peq_ui.sync_from_profile(&self.settings.peq_profile);
                let _ = self.cmd_tx.send(ControllerCommand::ApplyPeqProfile {
                    profile: flat,
                    enable_if_off: false,
                    emit_settings: true,
                });
                Task::none()
            }
            Message::PeqToggleAutoPreamp => {
                if self.direct_active {
                    return Task::none();
                }
                self.settings.peq_profile.auto_preamp = !self.settings.peq_profile.auto_preamp;
                if self.settings.peq_profile.auto_preamp {
                    self.settings.peq_profile.preamp = self.settings.peq_profile.auto_preamp_db();
                }
                self.peq_ui.sync_preamp(&self.settings.peq_profile);
                self.push_peq_live(false);
                Task::none()
            }
            Message::PeqPreampInput(raw) => {
                if self.direct_active {
                    return Task::none();
                }
                self.peq_ui.preamp_buf = raw.clone();
                if let Ok(v) = raw.trim().replace(',', ".").parse::<f64>()
                    && v.is_finite()
                {
                    self.settings.peq_profile.auto_preamp = false;
                    self.settings.peq_profile.preamp = v.clamp(PEQ_MIN_PREAMP, PEQ_MAX_PREAMP);
                    self.push_peq_live(false);
                }
                Task::none()
            }
            Message::PeqPreampCommit => {
                self.peq_ui.sync_preamp(&self.settings.peq_profile);
                Task::none()
            }
            Message::PeqPreampStep(delta) => {
                if self.direct_active {
                    return Task::none();
                }
                let base = self.settings.peq_profile.effective_preamp_db();
                self.settings.peq_profile.auto_preamp = false;
                self.settings.peq_profile.preamp =
                    (((base + delta) * 10.0).round() / 10.0).clamp(PEQ_MIN_PREAMP, PEQ_MAX_PREAMP);
                self.peq_ui.sync_preamp(&self.settings.peq_profile);
                self.push_peq_live(false);
                Task::none()
            }
            Message::PeqSelectBand(sel) => {
                self.peq_ui.selected_band =
                    sel.filter(|&i| i < self.settings.peq_profile.bands.len());
                Task::none()
            }
            Message::PeqAddBand => {
                if self.direct_active || self.settings.peq_profile.bands.len() >= PEQ_MAX_BANDS {
                    return Task::none();
                }
                let freq = next_suggested_band_freq(&self.settings.peq_profile.bands);
                self.settings.peq_profile.bands.push(PeqBand::new(
                    PeqFilterType::Pk,
                    freq,
                    0.0,
                    1.41,
                ));
                self.mark_peq_custom_if_builtin();
                let new_idx = self.settings.peq_profile.bands.len() - 1;
                self.peq_ui.selected_band = Some(new_idx);
                self.peq_ui.sync_from_profile(&self.settings.peq_profile);
                self.push_peq_live(false);
                Task::none()
            }
            Message::PeqRemoveBand(idx) => {
                if self.direct_active || idx >= self.settings.peq_profile.bands.len() {
                    return Task::none();
                }
                self.settings.peq_profile.bands.remove(idx);
                self.mark_peq_custom_if_builtin();
                if self.peq_ui.selected_band == Some(idx) {
                    self.peq_ui.selected_band = None;
                } else if let Some(sel) = self.peq_ui.selected_band
                    && sel > idx
                {
                    self.peq_ui.selected_band = Some(sel - 1);
                }
                self.peq_ui.sync_from_profile(&self.settings.peq_profile);
                self.push_peq_live(false);
                Task::none()
            }
            Message::PeqToggleBand(idx) => {
                if self.direct_active {
                    return Task::none();
                }
                if let Some(band) = self.settings.peq_profile.bands.get_mut(idx) {
                    band.enabled = !band.enabled;
                    self.mark_peq_custom_if_builtin();
                    self.peq_ui.sync_preamp(&self.settings.peq_profile);
                    self.push_peq_live(false);
                }
                Task::none()
            }
            Message::PeqSetBandType(idx, next) => {
                if self.direct_active {
                    return Task::none();
                }
                if let Some(band) = self.settings.peq_profile.bands.get_mut(idx) {
                    if band.filter_type == next {
                        return Task::none();
                    }
                    band.filter_type = next;
                    if !next.uses_gain() {
                        band.gain = 0.0;
                    }
                    band.q = retuned_q(band.q, next);
                    let updated = band.clone();
                    self.mark_peq_custom_if_builtin();
                    self.peq_ui.sync_band(idx, &updated);
                    self.peq_ui.sync_preamp(&self.settings.peq_profile);
                    self.push_peq_live(false);
                }
                Task::none()
            }
            Message::PeqDragBand { band, freq, gain } => {
                if self.direct_active {
                    return Task::none();
                }
                if let Some(b) = self.settings.peq_profile.bands.get_mut(band) {
                    b.freq = freq.clamp(PEQ_MIN_FREQ, PEQ_MAX_FREQ);
                    if b.filter_type.uses_gain() {
                        b.gain = ((gain * 10.0).round() / 10.0).clamp(PEQ_MIN_GAIN, PEQ_MAX_GAIN);
                    }
                    let updated = b.clone();
                    self.peq_ui.selected_band = Some(band);
                    self.mark_peq_custom_if_builtin();
                    self.peq_ui.sync_band(band, &updated);
                    self.peq_ui.sync_preamp(&self.settings.peq_profile);
                    self.push_peq_live(false);
                }
                Task::none()
            }
            Message::PeqScrollBandQ { band, q } => {
                if self.direct_active {
                    return Task::none();
                }
                if let Some(b) = self.settings.peq_profile.bands.get_mut(band) {
                    b.q = ((q * 100.0).round() / 100.0).clamp(PEQ_MIN_Q, PEQ_MAX_Q);
                    let updated = b.clone();
                    self.peq_ui.selected_band = Some(band);
                    self.mark_peq_custom_if_builtin();
                    self.peq_ui.sync_band(band, &updated);
                    self.peq_ui.sync_preamp(&self.settings.peq_profile);
                    self.push_peq_live(false);
                }
                Task::none()
            }
            Message::PeqBandFreqInput(idx, raw) => {
                if self.direct_active {
                    return Task::none();
                }
                if let Some(slot) = self.peq_ui.band_inputs.get_mut(idx) {
                    slot.freq = raw.clone();
                }
                if let Ok(v) = raw.trim().replace(',', ".").parse::<f64>()
                    && v.is_finite()
                    && (PEQ_MIN_FREQ..=PEQ_MAX_FREQ).contains(&v)
                    && let Some(b) = self.settings.peq_profile.bands.get_mut(idx)
                {
                    b.freq = v;
                    self.peq_ui.selected_band = Some(idx);
                    self.mark_peq_custom_if_builtin();
                    self.peq_ui.sync_preamp(&self.settings.peq_profile);
                    self.push_peq_live(false);
                }
                Task::none()
            }
            Message::PeqBandGainInput(idx, raw) => {
                if self.direct_active {
                    return Task::none();
                }
                if let Some(slot) = self.peq_ui.band_inputs.get_mut(idx) {
                    slot.gain = raw.clone();
                }
                if let Ok(v) = raw.trim().replace(',', ".").parse::<f64>()
                    && v.is_finite()
                    && let Some(b) = self.settings.peq_profile.bands.get_mut(idx)
                    && b.filter_type.uses_gain()
                {
                    b.gain = v.clamp(PEQ_MIN_GAIN, PEQ_MAX_GAIN);
                    self.peq_ui.selected_band = Some(idx);
                    self.mark_peq_custom_if_builtin();
                    self.peq_ui.sync_preamp(&self.settings.peq_profile);
                    self.push_peq_live(false);
                }
                Task::none()
            }
            Message::PeqBandQInput(idx, raw) => {
                if self.direct_active {
                    return Task::none();
                }
                if let Some(slot) = self.peq_ui.band_inputs.get_mut(idx) {
                    slot.q = raw.clone();
                }
                if let Ok(v) = raw.trim().replace(',', ".").parse::<f64>()
                    && v.is_finite()
                    && (PEQ_MIN_Q..=PEQ_MAX_Q).contains(&v)
                    && let Some(b) = self.settings.peq_profile.bands.get_mut(idx)
                {
                    b.q = v;
                    self.peq_ui.selected_band = Some(idx);
                    self.mark_peq_custom_if_builtin();
                    self.peq_ui.sync_preamp(&self.settings.peq_profile);
                    self.push_peq_live(false);
                }
                Task::none()
            }
            Message::PeqBandInputCommit(idx) => {
                if let Some(b) = self.settings.peq_profile.bands.get(idx).cloned() {
                    self.peq_ui.sync_band(idx, &b);
                }
                Task::none()
            }
            Message::ImportPeqPick => {
                Task::perform(pick_peq_import_file(), Message::PeqImportPicked)
            }
            Message::PeqImportPicked(Ok(Some(path))) => {
                let _ = self.cmd_tx.send(ControllerCommand::ImportPeqFile(path));
                Task::none()
            }
            Message::PeqImportPicked(Ok(None)) => Task::none(),
            Message::PeqImportPicked(Err(err)) => self.toasts.push(NoticeKind::Error, err),
            Message::ExportPeqPick => {
                let suggested =
                    PeqProfile::suggest_export_filename(&self.settings.peq_profile.name);
                Task::perform(pick_peq_export_file(suggested), Message::PeqExportPicked)
            }
            Message::PeqExportPicked(Ok(Some(dest))) => {
                let _ = self.cmd_tx.send(ControllerCommand::ExportPeqFile {
                    profile: self.settings.peq_profile.clone(),
                    dest,
                });
                Task::none()
            }
            Message::PeqExportPicked(Ok(None)) => Task::none(),
            Message::PeqExportPicked(Err(err)) => self.toasts.push(NoticeKind::Error, err),
            Message::SelectReplayGain(choice) => {
                if self.direct_active && self.direct_mixer_control.is_none() {
                    return Task::none();
                }
                self.settings.replay_gain = choice.as_str().to_owned();
                let _ = self
                    .cmd_tx
                    .send(ControllerCommand::SetReplayGain(choice.as_str().to_owned()));
                Task::none()
            }
            Message::SetCrossfadeSeconds(secs) => {
                if self.direct_active {
                    return Task::none();
                }
                self.settings.crossfade_seconds = secs;
                let _ = self
                    .cmd_tx
                    .send(ControllerCommand::SetCrossfadeSeconds(secs));
                Task::none()
            }
            Message::PickFiles => {
                self.add_music_menu_open = false;
                Task::perform(pick_music_files(), Message::FilesPicked)
            }
            Message::FilesPicked(Ok(files)) => {
                if !files.is_empty() {
                    let _ = self.cmd_tx.send(ControllerCommand::ScanFiles(files));
                }
                Task::none()
            }
            Message::FilesPicked(Err(err)) => self.toasts.push(NoticeKind::Error, err),
            Message::PickFolders => {
                self.add_music_menu_open = false;
                Task::perform(pick_music_folders(), Message::FoldersPicked)
            }
            Message::FoldersPicked(Ok(folders)) => {
                if !folders.is_empty() {
                    let _ = self.cmd_tx.send(ControllerCommand::ScanFolders(folders));
                }
                Task::none()
            }
            Message::FoldersPicked(Err(err)) => self.toasts.push(NoticeKind::Error, err),
            Message::RemoveLibraryFolder(f) => {
                let _ = self.cmd_tx.send(ControllerCommand::RemoveLibraryFolder(f));
                Task::none()
            }
            Message::RescanLibrary => {
                let _ = self.cmd_tx.send(ControllerCommand::RescanLibrary);
                Task::none()
            }
            Message::ResyncCovers => {
                let _ = self.cmd_tx.send(ControllerCommand::ResyncCovers);
                Task::none()
            }
            Message::ScanReplayGain => {
                let _ = self.cmd_tx.send(ControllerCommand::ScanReplayGain);
                Task::none()
            }
            Message::CancelReplayGain => {
                let _ = self.cmd_tx.send(ControllerCommand::CancelReplayGain);
                Task::none()
            }
            Message::OpenLyricsBatchModal => {
                if let Some(batch) = &mut self.lyrics_batch {
                    batch.minimized = false;
                } else {
                    let mut state =
                        crate::media::lyrics_fetch::LyricsBatchState::from_settings(&self.settings);
                    let dirs = self
                        .settings
                        .library_folders
                        .iter()
                        .map(std::path::PathBuf::from)
                        .collect();
                    state.add_targets(dirs, true);
                    self.lyrics_batch = Some(state);
                }
                Task::none()
            }
            Message::CloseLyricsBatchModal => {
                if self.lyrics_batch.as_ref().is_some_and(|b| !b.running) {
                    self.lyrics_batch = None;
                }
                Task::none()
            }
            Message::MinimizeLyricsBatchModal => {
                if let Some(batch) = &mut self.lyrics_batch {
                    batch.minimized = true;
                }
                Task::none()
            }
            Message::RestoreLyricsBatchModal => {
                if let Some(batch) = &mut self.lyrics_batch {
                    batch.minimized = false;
                }
                Task::none()
            }
            Message::LyricsBatchPickFolders => {
                if self.lyrics_batch.as_ref().is_some_and(|b| b.running) {
                    return Task::none();
                }
                Task::perform(pick_music_folders(), Message::LyricsBatchFoldersPicked)
            }
            Message::LyricsBatchFoldersPicked(Ok(folders)) => {
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.add_targets(folders, true);
                }
                Task::none()
            }
            Message::LyricsBatchFoldersPicked(Err(err)) => self.toasts.push(NoticeKind::Error, err),
            Message::LyricsBatchPickFiles => {
                if self.lyrics_batch.as_ref().is_some_and(|b| b.running) {
                    return Task::none();
                }
                Task::perform(pick_music_files(), Message::LyricsBatchFilesPicked)
            }
            Message::LyricsBatchFilesPicked(Ok(files)) => {
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.add_targets(files, false);
                }
                Task::none()
            }
            Message::LyricsBatchFilesPicked(Err(err)) => self.toasts.push(NoticeKind::Error, err),
            Message::LyricsBatchAddLibraryFolder(folder) => {
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.add_targets(vec![std::path::PathBuf::from(folder)], true);
                }
                Task::none()
            }
            Message::LyricsBatchAddAllLibraryFolders => {
                let dirs = self
                    .settings
                    .library_folders
                    .iter()
                    .map(std::path::PathBuf::from)
                    .collect();
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.add_targets(dirs, true);
                }
                Task::none()
            }
            Message::LyricsBatchRemoveTarget(idx) => {
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                    && idx < batch.targets.len()
                {
                    batch.targets.remove(idx);
                }
                Task::none()
            }
            Message::LyricsBatchClearTargets => {
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.targets.clear();
                }
                Task::none()
            }
            Message::LyricsBatchSetSaveMode(mode) => {
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.save_mode = mode;
                }
                Task::none()
            }
            Message::LyricsBatchToggleSkipExisting(v) => {
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.skip_existing = v;
                }
                Task::none()
            }
            Message::LyricsBatchToggleLrclib(v) => {
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.use_lrclib = v;
                }
                Task::none()
            }
            Message::LyricsBatchToggleNetease(v) => {
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.use_netease = v;
                }
                Task::none()
            }
            Message::LyricsBatchToggleKugou(v) => {
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.use_kugou = v;
                }
                Task::none()
            }
            Message::LyricsBatchToggleLyricsOvh(v) => {
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.use_lyrics_ovh = v;
                }
                Task::none()
            }
            Message::LyricsBatchStart => {
                self.lyrics_batch_seq = self.lyrics_batch_seq.wrapping_add(1);
                let job_id = self.lyrics_batch_seq;
                let Some(batch) = &mut self.lyrics_batch else {
                    return Task::none();
                };
                if batch.running || batch.targets.is_empty() || !batch.any_provider() {
                    return Task::none();
                }
                batch.reset_progress(job_id);
                let targets = batch.targets.iter().map(|t| t.path.clone()).collect();
                let providers = azurose_linux::LyricProviders {
                    lrclib: batch.use_lrclib,
                    netease: batch.use_netease,
                    kugou: batch.use_kugou,
                    lyrics_ovh: batch.use_lyrics_ovh,
                };
                let _ = self.cmd_tx.send(ControllerCommand::StartLyricsBatch {
                    job_id,
                    targets,
                    save_mode: batch.save_mode,
                    skip_existing: batch.skip_existing,
                    providers,
                });
                Task::none()
            }
            Message::LyricsBatchCancel => {
                let _ = self.cmd_tx.send(ControllerCommand::CancelLyricsBatch);
                Task::none()
            }
            Message::SetGpuPreference(opt) => {
                self.settings.gpu_preference = opt.0;
                self.push_settings();
                Task::none()
            }
            Message::SetDisplayBackend(opt) => {
                self.settings.display_backend = opt.0;
                self.push_settings();
                Task::none()
            }
            Message::SetColorScheme(scheme) => {
                self.settings.color_scheme = scheme;
                self.refresh_theme();
                self.push_settings();
                Task::none()
            }
            Message::ToggleAnimations(v) => {
                self.settings.enable_animations = v;
                let snap = self.sync_animations();
                self.push_settings();
                snap
            }
            Message::SetDirectBridge(opt) => {
                self.settings.direct_volume_bridge = opt.0;
                self.push_settings();
                Task::none()
            }
            Message::ToggleTray(v) => {
                self.settings.enable_tray = v;
                self.push_settings();
                Task::none()
            }
            Message::ToggleDiscordRpc(v) => {
                self.settings.enable_discord_rpc = v;
                self.push_settings();
                Task::none()
            }
            Message::ToggleDiscordArtwork(v) => {
                self.settings.discord_fetch_artwork = v;
                self.push_settings();
                Task::none()
            }
            Message::ToggleArtworkItunes(v) => {
                self.settings.artwork_itunes = v;
                self.sync_artwork_providers();
                self.push_settings();
                Task::none()
            }
            Message::ToggleArtworkDeezer(v) => {
                self.settings.artwork_deezer = v;
                self.sync_artwork_providers();
                self.push_settings();
                Task::none()
            }
            Message::ToggleArtworkMusicbrainz(v) => {
                self.settings.artwork_musicbrainz = v;
                self.sync_artwork_providers();
                self.push_settings();
                Task::none()
            }
            Message::ToggleArtworkDiscogs(v) => {
                self.settings.artwork_discogs = v;
                self.sync_artwork_providers();
                self.push_settings();
                Task::none()
            }
            Message::ToggleArtistSource(source, v) => {
                let s = &mut self.settings;
                *match source {
                    ArtistSource::Deezer => &mut s.artist_deezer,
                    ArtistSource::Netease => &mut s.artist_netease,
                    ArtistSource::TheAudioDb => &mut s.artist_theaudiodb,
                    ArtistSource::Fanart => &mut s.artist_fanart,
                    ArtistSource::Discogs => &mut s.artist_discogs,
                } = v;
                if v {
                    self.artist_art.retry_failed();
                }
                self.push_settings();
                self.apply_artist_sources()
            }
            Message::ArtistKeyChanged(field, v) => {
                match field {
                    ArtistKey::TheAudioDb => self.settings.theaudiodb_key = v,
                    ArtistKey::Fanart => self.settings.fanart_key = v,
                }
                self.artwork_keys_typed()
            }
            Message::RefreshArtistPictures => {
                let clear = self.refresh_artist_pictures();
                let toast = self.toasts.push(
                    NoticeKind::Info,
                    "Artist pictures cleared · custom pictures preserved".to_owned(),
                );
                super::batch_tasks(vec![clear, toast])
            }
            Message::ToggleLyricsLrclib(v) => {
                self.settings.lyrics_lrclib = v;
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.use_lrclib = v;
                }
                self.push_settings();
                Task::none()
            }
            Message::ToggleLyricsNetease(v) => {
                self.settings.lyrics_netease = v;
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.use_netease = v;
                }
                self.push_settings();
                Task::none()
            }
            Message::ToggleLyricsKugou(v) => {
                self.settings.lyrics_kugou = v;
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.use_kugou = v;
                }
                self.push_settings();
                Task::none()
            }
            Message::ToggleLyricsOvh(v) => {
                self.settings.lyrics_ovh = v;
                if let Some(batch) = &mut self.lyrics_batch
                    && !batch.running
                {
                    batch.use_lyrics_ovh = v;
                }
                self.push_settings();
                Task::none()
            }
            Message::DiscogsTokenChanged(v) => {
                self.settings.discogs_token = v;
                self.artwork_keys_typed()
            }
            Message::ArtworkKeysCommit(seq) => {
                if self.artwork_keys_dirty && (seq == 0 || seq == self.artwork_keys_gen) {
                    self.sync_artwork_providers();
                    self.push_settings();
                    return self.apply_artist_sources();
                }
                Task::none()
            }
            Message::ToggleArtworkKeysVisible => {
                self.artwork_keys_visible = !self.artwork_keys_visible;
                Task::none()
            }
            Message::ToggleWatchFolders(v) => {
                self.settings.watch_folders = v;
                self.push_settings();
                Task::none()
            }
            Message::ToggleStartupScan(v) => {
                self.settings.scan_on_startup = v;
                self.push_settings();
                Task::none()
            }
            Message::ToggleAutoReplayGain(v) => {
                self.settings.auto_replay_gain = v;
                self.push_settings();
                Task::none()
            }
            Message::ToggleListeningStats(v) => {
                self.settings.listening_stats = v;
                if !v && self.active_tab == crate::Tab::Stats {
                    self.active_tab = crate::Tab::Library;
                }
                self.push_settings();
                Task::none()
            }
            Message::ToggleRecapPopups(v) => {
                self.settings.recap_popups = v;
                self.push_settings();
                Task::none()
            }
            Message::ToggleYtmEnabled(v) => {
                self.settings.ytm_enabled = v;
                if !v && self.active_tab == crate::Tab::YouTubeMusic {
                    self.active_tab = crate::Tab::Library;
                }
                self.push_settings();
                if v && self.ytm_tool_status.is_none() {
                    let _ = self.cmd_tx.send(ControllerCommand::ProbeYtmTools);
                }
                self.detect_ytm_browsers(false)
            }
            Message::SetYtmQuality(quality) => {
                self.settings.ytm_quality = quality;
                self.push_settings();
                Task::none()
            }
            Message::SetYtmVideoMaxHeight(height) => {
                self.settings.ytm_video_max_height = height;
                self.push_settings();
                Task::none()
            }
            Message::ToggleYtmAutoplayRadio(v) => {
                self.settings.ytm_autoplay_radio = v;
                self.push_settings();
                Task::none()
            }
            Message::ToggleYtmDiscordButton(v) => {
                self.settings.ytm_discord_button = v;
                self.push_settings();
                Task::none()
            }
            Message::ProbeYtmTools => {
                let _ = self.cmd_tx.send(ControllerCommand::ProbeYtmTools);
                Task::none()
            }
            Message::PickYtmCookiesFile => Task::perform(
                azurose_linux::pick_cookies_file(),
                Message::YtmCookiesFilePicked,
            ),
            Message::YtmCookiesFilePicked(res) => match res {
                Ok(Some(path)) => {
                    let _ = self
                        .cmd_tx
                        .send(ControllerCommand::ImportYtmCookiesFile(path));
                    Task::none()
                }
                Ok(None) => Task::none(),
                Err(err) => self.toasts.push(NoticeKind::Error, err),
            },
            Message::DetectYtmBrowsers => self.detect_ytm_browsers(true),
            Message::YtmBrowsersDetected(detection) => {
                self.ytm_browsers_detecting = false;
                self.ytm_browser_pick = None;
                self.ytm_browsers = Some(detection);
                Task::none()
            }
            Message::PickYtmBrowser(index) => {
                if self
                    .ytm_browsers
                    .as_ref()
                    .is_some_and(|d| index < d.sources.len())
                {
                    self.ytm_browser_pick = Some(index);
                }
                self.ytm_browser_menu_open = false;
                Task::none()
            }
            Message::ToggleYtmBrowserMenu => {
                self.ytm_browser_menu_open = !self.ytm_browser_menu_open;
                Task::none()
            }
            Message::CloseYtmBrowserMenu => {
                self.ytm_browser_menu_open = false;
                Task::none()
            }
            Message::ImportYtmCookiesBrowser(source) => {
                // The chosen browser first; if it has no signed-in session the other detected
                // browsers are tried in order, so one click finds the right one.
                let others = self.ytm_browsers.as_deref().map_or_else(Vec::new, |d| {
                    d.sources.iter().filter(|s| **s != source).cloned().collect()
                });
                let mut sources = vec![source];
                sources.extend(others);
                let _ = self
                    .cmd_tx
                    .send(ControllerCommand::ImportYtmCookiesBrowser(sources));
                Task::none()
            }
            Message::ToggleYtmManualCookies => {
                self.ytm_manual_cookies_open = !self.ytm_manual_cookies_open;
                if !self.ytm_manual_cookies_open && self.ytm_cookie_paste_open {
                    self.ytm_cookie_paste_open = false;
                    self.ytm_cookie_paste_buf = crate::controller::RedactedString::default();
                }
                Task::none()
            }
            Message::DismissYtmConnectBanner => {
                self.settings.ytm_connect_banner_dismissed = true;
                self.push_settings();
                Task::none()
            }
            Message::ToggleYtmCookiePaste => {
                self.ytm_cookie_paste_open = !self.ytm_cookie_paste_open;
                if !self.ytm_cookie_paste_open {
                    self.ytm_cookie_paste_buf = crate::controller::RedactedString::default();
                }
                Task::none()
            }
            Message::YtmCookiePasteChanged(val) => {
                self.ytm_cookie_paste_buf = val;
                Task::none()
            }
            Message::SubmitYtmCookiePaste => {
                let raw = std::mem::take(&mut self.ytm_cookie_paste_buf);
                self.ytm_cookie_paste_open = false;
                if raw.as_str().trim().is_empty() {
                    return Task::none();
                }
                let _ = self
                    .cmd_tx
                    .send(ControllerCommand::ImportYtmCookiesHeader(raw));
                Task::none()
            }
            Message::SignOutYtm => {
                self.ytm_cookie_paste_open = false;
                self.ytm_cookie_paste_buf = crate::controller::RedactedString::default();
                let _ = self.cmd_tx.send(ControllerCommand::SignOutYtm);
                Task::none()
            }
            Message::DismissYtmReauthNotice => {
                let _ = self.cmd_tx.send(ControllerCommand::DismissYtmReauthNotice);
                Task::none()
            }
            Message::ToggleAccentFromCover(v) => {
                self.settings.accent_from_cover = v;
                self.push_settings();
                Task::none()
            }
            Message::ToggleShowTitlebar(v) => {
                self.settings.show_titlebar = v;
                self.push_settings();
                Task::none()
            }
            Message::ToggleMinimizeToTray(v) => {
                self.settings.minimize_to_tray = Some(v);
                self.push_settings();
                Task::none()
            }
            Message::ToastExpire(id) => self.toasts.expire(id),
            Message::ToastCopy(id) => match self.toasts.text(id) {
                Some(t) => iced::clipboard::write(t.to_owned()),
                None => Task::none(),
            },
            Message::ToastRemove(id) => {
                self.toasts.remove(id);
                Task::none()
            }
            Message::ToggleSortMenu => {
                self.sort_menu_open = !self.sort_menu_open;
                self.add_music_menu_open = false;
                Task::none()
            }
            Message::ToggleAddMusicMenu => {
                self.add_music_menu_open = !self.add_music_menu_open;
                self.sort_menu_open = false;
                Task::none()
            }
            Message::ToggleShortcutsModal => {
                self.show_shortcuts_modal = !self.show_shortcuts_modal;
                Task::none()
            }
            Message::OpenTrackMenu {
                track,
                album_artist,
                album_year,
                removable_playlist,
                pos,
            } => {
                self.context_menu = Some(context_menu::ContextMenu {
                    pos,
                    kind: context_menu::ContextMenuKind::Track {
                        track: Box::new(track),
                        album_artist,
                        album_year,
                        removable_playlist,
                    },
                });
                Task::none()
            }
            Message::OpenAlbumMenu(key, pos) => {
                self.context_menu = Some(context_menu::ContextMenu {
                    pos,
                    kind: context_menu::ContextMenuKind::Album(key),
                });
                Task::none()
            }
            Message::OpenPlaylistMenu(view, pos) => {
                let tracks = self.detail_tracks(&crate::features::library::DetailCtx::Playlist(view));
                self.context_menu = Some(context_menu::ContextMenu {
                    pos,
                    kind: context_menu::ContextMenuKind::Playlist { view, tracks },
                });
                Task::none()
            }
            Message::OpenDetailMenu(ctx, pos) => {
                self.context_menu = Some(context_menu::ContextMenu {
                    pos,
                    kind: context_menu::ContextMenuKind::DetailMore(ctx),
                });
                Task::none()
            }
            Message::OpenYtmTrackMenu(track, pos) => {
                self.context_menu = Some(context_menu::ContextMenu {
                    pos,
                    kind: context_menu::ContextMenuKind::YtmTrack(Box::new(track)),
                });
                Task::none()
            }
            Message::CloseContextMenu => {
                self.context_menu = None;
                Task::none()
            }
            Message::ShotStep(i) => self.shot_step(i),
            Message::ShotGo(i) => self.shot_go(i),
            Message::ShotHover(p) => {
                motion::dev::set_cursor(p);
                Task::none()
            }
            Message::ShotWheel(n) => {
                smooth_scroll::dev::wheel(n, Point::new(400.0, 500.0));
                Task::none()
            }
            Message::ShotDrag(act) => {
                reorder::dev::act(act);
                Task::none()
            }
            Message::ShotTaken(i, s) => self.shot_taken(i, s),
            _ => Task::none(),
        }
    }

    pub(super) fn sync_artwork_providers(&self) {
        let resolver = azurose_linux::artwork_lookup::shared_resolver();
        resolver.set_providers(ArtworkProviders::from_settings(&self.settings));
        resolver.set_artist_sources(ArtistSources::from_settings(&self.settings));
    }

    /// The browser the "Connect with" buttons import from: the user's pick, else the
    /// desktop default, else the first detected one.
    #[cfg(feature = "youtube-music")]
    pub(crate) fn ytm_connect_browser(&self) -> Option<&azurose_core::YtmBrowserSource> {
        let detection = self.ytm_browsers.as_deref()?;
        self.ytm_browser_pick
            .and_then(|i| detection.sources.get(i))
            .or_else(|| detection.preferred())
    }

    /// Detects browsers usable for YouTube Music sign-in off the UI thread. Runs once per
    /// session unless `force`d; a no-op without the `youtube-music` feature or when disabled.
    pub(super) fn detect_ytm_browsers(&mut self, force: bool) -> Task<Message> {
        #[cfg(feature = "youtube-music")]
        {
            if !self.settings.ytm_enabled
                || self.ytm_browsers_detecting
                || (self.ytm_browsers.is_some() && !force)
            {
                return Task::none();
            }
            self.ytm_browsers_detecting = true;
            Task::perform(
                async {
                    tokio::task::spawn_blocking(azurose_linux::ytm::detect_browsers)
                        .await
                        .unwrap_or_default()
                },
                |detection| Message::YtmBrowsersDetected(std::sync::Arc::new(detection)),
            )
        }
        #[cfg(not(feature = "youtube-music"))]
        {
            let _ = force;
            Task::none()
        }
    }

    /// A key or token was typed: saved and applied once typing stops for 400 ms (or on Enter).
    fn artwork_keys_typed(&mut self) -> Task<Message> {
        self.artwork_keys_dirty = true;
        self.artwork_keys_gen = self.artwork_keys_gen.wrapping_add(1);
        let seq = self.artwork_keys_gen;
        Task::perform(tokio::time::sleep(Duration::from_millis(400)), move |_| {
            Message::ArtworkKeysCommit(seq)
        })
    }

    pub(super) fn push_settings(&mut self) {
        self.mini_pos_dirty = false;
        self.artwork_keys_dirty = false;
        let _ = self.cmd_tx.send(ControllerCommand::UpdateSettings(Box::new(
            self.settings.clone(),
        )));
    }

    fn mark_peq_custom_if_builtin(&mut self) {
        if PeqProfile::is_builtin_name(&self.settings.peq_profile.name) {
            self.settings.peq_profile.name = "CUSTOM".to_owned();
        }
    }

    fn push_peq_live(&mut self, enable_if_off: bool) {
        let profile = self.settings.peq_profile.clone();
        let _ = self.cmd_tx.send(ControllerCommand::ApplyPeqProfile {
            profile,
            enable_if_off,
            emit_settings: false,
        });
    }
}

/// Picks a clean default frequency for a newly added band that avoids overlapping existing nodes.
fn next_suggested_band_freq(bands: &[PeqBand]) -> f64 {
    const CANDIDATES: [f64; 10] = [
        60.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 3000.0, 4000.0, 6000.0, 8000.0,
    ];
    for &c in &CANDIDATES {
        let occupied = bands.iter().any(|b| {
            let ratio = (b.freq / c).max(c / b.freq);
            ratio < 1.18
        });
        if !occupied {
            return c;
        }
    }
    1000.0
}

/// The Q a band gets when its type changes: a default Q of one family (peaking 1.41, shelf and
/// pass 0.71) becomes the other's; a Q the user tuned is kept.
fn retuned_q(q: f64, to: PeqFilterType) -> f64 {
    const PEAK_Q: f64 = 1.41;
    const SLOPE_Q: f64 = 0.71;
    let near = |v: f64| (q - v).abs() < 0.05;
    match to {
        PeqFilterType::Pk if near(SLOPE_Q) => PEAK_Q,
        PeqFilterType::Lsq | PeqFilterType::Hsq | PeqFilterType::Lp | PeqFilterType::Hp
            if near(PEAK_Q) =>
        {
            SLOPE_Q
        }
        _ => q,
    }
}

#[cfg(test)]
mod tests {
    use super::retuned_q;
    use azurose_core::PeqFilterType;

    #[test]
    fn type_change_swaps_default_q_and_keeps_a_tuned_one() {
        assert_eq!(retuned_q(1.41, PeqFilterType::Lsq), 0.71);
        assert_eq!(retuned_q(1.41, PeqFilterType::Hp), 0.71);
        assert_eq!(retuned_q(0.71, PeqFilterType::Pk), 1.41);
        assert_eq!(retuned_q(0.71, PeqFilterType::Hsq), 0.71);
        assert_eq!(retuned_q(2.5, PeqFilterType::Lsq), 2.5);
        assert_eq!(retuned_q(0.5, PeqFilterType::Pk), 0.5);
    }
}
