//! The Android platform feed in the engine (WP6.4): the Kotlin MediaStore/SAF snapshot
//! ([`ExternalFeed`]) and its opener, plus ReplayGain results measured by the platform
//! decoder (MediaCodec PCM → the bridge `R128BatchScanner`, ADR 0003 R1).
//!
//! Desktop never sets a feed: scans stay folder-only and this module is inert. On Android
//! the platform plugin/service pushes a fresh snapshot before scanning (the legacy
//! `LibraryScanner` gather-then-scan shape), and `scan.rs` folds it into every scan as a
//! second [`TrackSource`](azurose_core::scanner::TrackSource). Tag writes and ReplayGain
//! writes route SAF logical ids (`/saf/<document id>`) through the opener's read-write
//! descriptors (core's `TagWriter::write_fd` backend); see `handlers::tags` and
//! [`FeedRgAccess`] below.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use azurose_core::scanner::{
    ExternalFeed, RootStatus, TrackSource, is_saf_path, remember_volume_roots,
};
use azurose_core::{
    CoverPaths, RgAccess, RgAlbumJob, RgApplyReport, RgWriteAccess, TagEdit, TagWriter,
    apply_replay_gain_results,
};
use tokio::sync::mpsc;
use tracing::warn;

use crate::coordinator::Coordinator;
use crate::protocol::types::NoticeKind;

/// Scratch dir for the fd tag backend's backup/work copies: app-private on every platform
/// (`filesDir` on Android, the app dir elsewhere), created on demand by `write_fd`.
pub(crate) fn fd_scratch_dir() -> PathBuf {
    CoverPaths::app_dir().join("tag-scratch")
}

/// Sweeps stale fd-backend scratch files left by a killed process (core doc: the platform
/// calls this at start-up; here the first feed registration is that moment).
fn sweep_fd_scratch() {
    // `sweep_scratch` exists because this crate enables core's `fd-io` feature.
    if let Err(err) = azurose_core::sweep_scratch(&fd_scratch_dir()) {
        warn!(error = %err, "Sweeping the tag scratch dir failed");
    }
}

/// One tag edit against one track id, through whichever backend can reach the file:
/// SAF logical ids only exist behind a descriptor (the feed opener, read-write mode);
/// real paths try the crash-safe path backend first and fall back to the opener for
/// scoped-storage paths the app may not write directly (Android MediaStore rows).
/// Returns `Ok(())` or the failure message for the per-file report.
pub(crate) fn write_tag_for_id(
    feed: Option<&ExternalFeed>,
    path: &Path,
    edit: &TagEdit,
) -> Result<(), String> {
    let id = path.to_string_lossy();
    if is_saf_path(&id) {
        let feed = feed.ok_or_else(|| "SAF track without a platform feed".to_owned())?;
        let mut file = feed
            .open_rw(&id)
            .ok_or_else(|| "cannot open the SAF document for writing".to_owned())?;
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("flac")
            .to_owned();
        return TagWriter::write_fd(&mut file, &ext, &fd_scratch_dir(), edit)
            .map_err(|e| e.to_string());
    }
    match TagWriter::write(path, edit) {
        Ok(()) => Ok(()),
        Err(path_err) => {
            // Scoped storage (Android): the path is readable by the scanner but not
            // writable by the app; the platform opener resolves it to a MediaStore row.
            if let Some(feed) = feed
                && let Some(mut file) = feed.open_rw(&id)
            {
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("flac")
                    .to_owned();
                return TagWriter::write_fd(&mut file, &ext, &fd_scratch_dir(), edit)
                    .map_err(|e| e.to_string());
            }
            Err(path_err.to_string())
        }
    }
}

/// Fresh `(mtime_ms, size)` stamps for SAF ids, read through the opener after a write
/// (the stored feed's stamps predate the edit). Ids the opener cannot open are skipped.
pub(crate) fn fresh_saf_stamps(
    feed: &ExternalFeed,
    ids: &[PathBuf],
) -> Vec<(String, i64, i64)> {
    let mut out = Vec::new();
    for id in ids {
        let id = id.to_string_lossy().into_owned();
        let Some(file) = feed.open(&id) else { continue };
        let Ok(meta) = file.metadata() else { continue };
        let Some(mtime) = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        else {
            continue;
        };
        out.push((
            id,
            mtime.as_millis() as i64,
            meta.len() as i64,
        ));
    }
    out
}

/// The narrowed feed for a post-tag-write rescan (review fix 5): only the edited SAF
/// documents, no roots, with their fresh stamps — never the full feed (a one-file edit
/// must not re-read the whole library with `force`).
pub(crate) fn narrowed_feed_after_write(
    feed: &ExternalFeed,
    saf_ids: &[PathBuf],
) -> (ExternalFeed, Vec<(String, i64, i64)>) {
    let logical: Vec<String> = saf_ids.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    let refs: Vec<&str> = logical.iter().map(String::as_str).collect();
    let mut narrowed = feed.subset(&refs);
    let stamps = fresh_saf_stamps(feed, saf_ids);
    for (id, mtime_ms, size) in &stamps {
        narrowed.update_saf_stamp(id, *mtime_ms, *size);
    }
    (narrowed, stamps)
}

/// The [`RgWriteAccess`] gate for platform-measured ReplayGain: SAF tracks are writable
/// when a feed opener can open them read-write, real paths mirror the desktop gate.
pub(crate) struct FeedRgAccess {
    pub(crate) feed: Option<ExternalFeed>,
}

impl RgWriteAccess for FeedRgAccess {
    fn check(&self, id: &str) -> RgAccess {
        if is_saf_path(id) {
            return match &self.feed {
                Some(feed) if feed.has_opener() => RgAccess::Writable,
                _ => RgAccess::NeedsPermission,
            };
        }
        match std::fs::metadata(id) {
            Ok(meta) if meta.permissions().readonly() => RgAccess::ReadOnly,
            _ => RgAccess::Writable,
        }
    }

    fn open_rw(&self, id: &str) -> Option<File> {
        self.feed.as_ref()?.open_rw(id)
    }

    fn scratch_dir(&self) -> PathBuf {
        fd_scratch_dir()
    }
}

impl Coordinator {
    /// Stores a fresh platform feed snapshot (WP6.4). Remembers the volume roots a
    /// successful MediaStore query saw (ADR 0001 C2.6: an ejected card becomes `Absent`,
    /// suspect, never silently emptied) and sweeps the fd scratch dir once.
    pub(crate) fn set_external_feed(&mut self, mut feed: ExternalFeed) {
        let first = self.library.external_feed.is_none();
        if let Some(opener) = &self.library.uri_opener {
            feed.set_opener(Arc::clone(opener));
        }
        if !feed.volume_roots().is_empty() {
            let seen: Vec<String> = feed
                .volume_roots()
                .iter()
                .filter(|r| r.status == RootStatus::Complete)
                .map(|r| r.root.clone())
                .collect();
            if !seen.is_empty() {
                let absent = remember_volume_roots(&mut self.settings, &seen);
                for root in absent {
                    feed.add_volume_root(root.root.clone(), root.status);
                }
                self.save_settings_async();
            }
        }
        if first {
            sweep_fd_scratch();
        }
        self.library.external_feed = Some(feed);
    }

    /// Applies ReplayGain measured by the platform decoder (WP6.4): one blocking apply
    /// (tag writes through the fd/path backends, one atomic `library.json` save in core),
    /// reported back to the actor loop. Batches queue while a scan, the engine's own
    /// ReplayGain scan, a tag write, or another apply is running (review fix: the bridge
    /// call already returned acceptance, so dropping a busy batch would lose it silently).
    pub(crate) fn start_external_replay_gain(&mut self, jobs: Vec<RgAlbumJob>) {
        if jobs.is_empty() {
            return;
        }
        self.library.rg_apply_queue.push_back(jobs);
        self.kick_external_replay_gain();
    }

    /// Starts the next queued platform ReplayGain apply when the apply slot is free.
    pub(crate) fn kick_external_replay_gain(&mut self) {
        if self.library.rg_apply_pending
            || self.library.scan_cancel.is_some()
            || self.replaygain.cancel.is_some()
            || self.tags.in_flight
        {
            return;
        }
        let Some(jobs) = self.library.rg_apply_queue.pop_front() else {
            return;
        };
        let feed = self.library.external_feed.clone();
        let (tx, rx) = mpsc::unbounded_channel();
        self.library.rg_apply_rx = Some(rx);
        self.library.rg_apply_pending = true;
        tokio::task::spawn_blocking(move || {
            let access = FeedRgAccess { feed };
            let result =
                apply_replay_gain_results(&jobs, &access, false).map_err(|e| e.to_string());
            let _ = tx.send(result);
        });
    }

    pub(crate) async fn handle_external_rg_msg(
        &mut self,
        msg: Option<Result<RgApplyReport, String>>,
    ) {
        let Some(result) = msg else {
            self.library.rg_apply_rx = None;
            self.library.rg_apply_pending = false;
            return;
        };
        self.library.rg_apply_pending = false;
        match result {
            Ok(report) => {
                if report.tracks_updated > 0 {
                    self.reload_library(true).await;
                }
                let mut parts = Vec::new();
                if report.written > 0 {
                    parts.push(format!("{} tagged", report.written));
                }
                if report.write_failed > 0 {
                    parts.push(format!("{} write-failed", report.write_failed));
                }
                if report.needs_permission > 0 {
                    parts.push(format!("{} need permission", report.needs_permission));
                }
                if report.skipped > 0 {
                    parts.push(format!("{} skipped", report.skipped));
                }
                if parts.is_empty() {
                    parts.push("no changes".to_owned());
                }
                self.notice(
                    if report.write_failed > 0 || report.needs_permission > 0 {
                        NoticeKind::Warn
                    } else {
                        NoticeKind::Success
                    },
                    format!("ReplayGain applied · {}", parts.join(", ")),
                );
            }
            Err(err) => self.notice(NoticeKind::Error, format!("ReplayGain failed · {err}")),
        }
        // Chain the next queued batch, then let pending scans/tags proceed if none started.
        self.kick_external_replay_gain();
        self.drain_pending_work().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use azurose_core::scanner::{SafFile, UriOpener};
    use std::collections::HashMap;
    use std::io::Write;

    /// Maps `content://` URIs to real temp files, like the Android resolver seam.
    struct MapOpener {
        map: HashMap<String, PathBuf>,
    }

    impl UriOpener for MapOpener {
        fn open(&self, uri: &str) -> Option<File> {
            self.map.get(uri).and_then(|p| File::open(p).ok())
        }
        fn open_rw(&self, uri: &str) -> Option<File> {
            self.map.get(uri).and_then(|p| {
                std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(p)
                    .ok()
            })
        }
    }

    fn write_wav(path: &Path) {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&36u32.to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&44_100u32.to_le_bytes());
        wav.extend_from_slice(&176_400u32.to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        // 0.25 s of stereo silence so lofty accepts the container.
        let data = vec![0u8; 44_100 / 4 * 4];
        wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
        wav.extend_from_slice(&data);
        // RIFF size covers everything after the first 8 bytes.
        let riff_len = (wav.len() - 8) as u32;
        wav[4..8].copy_from_slice(&riff_len.to_le_bytes());
        std::fs::write(path, wav).unwrap();
    }

    #[test]
    fn saf_tag_write_goes_through_the_fd_backend_and_preserves_the_file_on_refusal() {
        let (_guard, dir) = crate::test_util::app_dir("external-tag-write");
        let backing = dir.path().join("song.wav");
        write_wav(&backing);
        let before = std::fs::read(&backing).unwrap();

        let mut map = HashMap::new();
        map.insert("content://tree/song.wav".to_owned(), backing.clone());
        let mut feed = ExternalFeed::new();
        feed.set_opener(Arc::new(MapOpener { map }));
        feed.add_saf_file(SafFile {
            document_id: "primary:Music/song.wav".to_owned(),
            uri: "content://tree/song.wav".to_owned(),
            mtime_ms: 0,
            size: before.len() as i64,
        });

        let edit = TagEdit {
            title: Some("Fd Title".to_owned()),
            ..TagEdit::default()
        };
        let logical = Path::new("/saf/primary:Music/song.wav");
        write_tag_for_id(Some(&feed), logical, &edit).expect("fd write succeeds");
        let after = std::fs::read(&backing).unwrap();
        assert_ne!(before, after, "the fd backend rewrote the backing file");
        assert!(
            after.starts_with(b"RIFF"),
            "audio bytes survive the rewrite"
        );

        // A revoked grant (opener refuses) is a per-file error, original untouched.
        let denied = ExternalFeed::new();
        let err = write_tag_for_id(Some(&denied), logical, &edit).expect_err("no opener, no write");
        assert!(err.contains("cannot open"), "unexpected error: {err}");
        assert_eq!(after, std::fs::read(&backing).unwrap());
    }

    #[test]
    fn rg_gate_reports_saf_without_opener_as_needing_permission() {
        let access = FeedRgAccess { feed: None };
        assert_eq!(
            access.check("/saf/primary:Music/a.flac"),
            RgAccess::NeedsPermission
        );
        let mut feed = ExternalFeed::new();
        feed.set_opener(Arc::new(MapOpener {
            map: HashMap::new(),
        }));
        let access = FeedRgAccess { feed: Some(feed) };
        assert_eq!(
            access.check("/saf/primary:Music/a.flac"),
            RgAccess::Writable
        );
        let _ = std::io::stdout().flush();
    }
}
