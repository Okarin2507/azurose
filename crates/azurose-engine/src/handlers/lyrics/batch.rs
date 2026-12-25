//! The batched online lyrics fetch: up to six workers, progress, embed/tag writes.
//!
//! Port of `legacy/desktop-iced/src/controller/lyrics_batch.rs`. All protocol events are emitted
//! by the coordinator; workers only send [`LyricsMsg`]s.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use azurose_core::{LyricsLoader, Scanner, Track, TrackLocator};
use azurose_online::lyrics_lookup::{
    FetchLyricsError, LyricProviders as OnlineLyricProviders, LyricQuery, OnlineLyricsResolver,
};

use super::{LyricsMsg, save_batch_lyrics};
use crate::coordinator::Coordinator;
use crate::protocol::types::{
    BatchItemOutcome, BatchLogEntry, LyricProviders, LyricSaveMode, LyricsBatchProgress,
    LyricsBatchSummary, NoticeCode, NoticeKind, NoticeParam,
};

const BATCH_WORKERS: usize = 6;

pub(crate) struct LyricsBatchDone {
    pub(crate) summary: LyricsBatchSummary,
    pub(crate) embedded_paths: Vec<PathBuf>,
    pub(crate) touched_paths: HashSet<PathBuf>,
}

#[derive(Default)]
struct BatchStats {
    processed: usize,
    found_synced: usize,
    found_plain: usize,
    skipped: usize,
    not_found: usize,
    failed: usize,
    cancelled: bool,
    embedded_paths: Vec<PathBuf>,
    touched_paths: HashSet<PathBuf>,
}

fn format_track_label(title: &str, artist: &str) -> String {
    if artist.trim().is_empty() {
        title.to_owned()
    } else {
        format!("{artist} - {title}")
    }
}

impl Coordinator {
    pub(crate) fn start_lyrics_batch(
        &mut self,
        job_id: u64,
        targets: Vec<PathBuf>,
        save_mode: LyricSaveMode,
        skip_existing: bool,
        providers: LyricProviders,
    ) {
        if let Some(prev) = self.lyrics.batch_cancel.take() {
            prev.store(true, Ordering::Relaxed);
        }
        if targets.is_empty() || !providers.any_enabled() {
            self.emit_batch_finished(LyricsBatchSummary {
                job_id,
                total: 0,
                found_synced: 0,
                found_plain: 0,
                skipped: 0,
                not_found: 0,
                failed: 0,
                cancelled: false,
            });
            return;
        }

        let cancel = Arc::new(AtomicBool::new(false));
        self.lyrics.batch_cancel = Some(Arc::clone(&cancel));

        // The batch works on files, so everything below is a real path, never a `root:` ID.
        let targets: Vec<PathBuf> = targets
            .iter()
            .map(|target| TrackLocator::path(&target.to_string_lossy()))
            .collect();
        let mut meta_map: HashMap<PathBuf, (String, String, String, Option<f64>)> = HashMap::new();
        for album in self.albums.iter() {
            for t in &album.tracks {
                let dur = (t.duration.is_finite() && t.duration > 0.0).then_some(t.duration);
                meta_map.insert(
                    t.local_path(),
                    (t.title.clone(), t.artist.clone(), t.album.clone(), dur),
                );
            }
        }

        let needs_embed = matches!(save_mode, LyricSaveMode::EmbedTag | LyricSaveMode::Both);
        let playing_path = (needs_embed && self.is_playing)
            .then(|| {
                self.queue
                    .current()
                    .and_then(|t| t.local_track())
                    .map(Track::local_path)
            })
            .flatten();
        let spare_path = needs_embed
            .then(|| {
                self.crossfade
                    .active_track()
                    .and_then(|t| t.local_track())
                    .map(Track::local_path)
            })
            .flatten();

        let tx = self.lyrics.sender();
        let providers = OnlineLyricProviders {
            lrclib: providers.lrclib,
            netease: providers.netease,
            kugou: providers.kugou,
            lyrics_ovh: providers.lyrics_ovh,
        };
        tokio::task::spawn_blocking(move || {
            let _ = tx.send(LyricsMsg::BatchProgress(LyricsBatchProgress {
                job_id,
                phase: "discovering".to_owned(),
                discovered_total: 0,
                processed: 0,
                current_track: "Discovering audio files…".to_owned(),
                latest: None,
            }));

            let raw_files = Scanner::discover(&targets);
            let mut seen = HashSet::new();
            let files: Vec<PathBuf> = raw_files
                .into_iter()
                .filter(|p| seen.insert(p.clone()))
                .collect();
            let discovered_total = files.len();

            let _ = tx.send(LyricsMsg::BatchProgress(LyricsBatchProgress {
                job_id,
                phase: "fetching".to_owned(),
                discovered_total,
                processed: 0,
                current_track: String::new(),
                latest: None,
            }));

            let resolver = OnlineLyricsResolver::shared_resolver();
            let next_idx = AtomicUsize::new(0);
            let stats = Mutex::new(BatchStats::default());

            if !files.is_empty() {
                let workers = discovered_total.clamp(1, BATCH_WORKERS);
                let progress_tx = tx.clone();
                std::thread::scope(|scope| {
                    for _ in 0..workers {
                        let progress_tx = progress_tx.clone();
                        let files = &files;
                        let stats = &stats;
                        let next_idx = &next_idx;
                        let cancel = &cancel;
                        let meta_map = &meta_map;
                        let playing_path = playing_path.clone();
                        let spare_path = spare_path.clone();
                        scope.spawn(move || {
                            loop {
                                if cancel.load(Ordering::Relaxed) {
                                    let mut g = stats.lock().unwrap_or_else(|p| p.into_inner());
                                    g.cancelled = true;
                                    break;
                                }
                                let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                                let Some(path) = files.get(idx) else {
                                    break;
                                };

                                let (track_label, outcome, did_embed, did_touch) = if skip_existing
                                    && LyricsLoader::has_lyrics(path)
                                {
                                    let label = meta_map
                                        .get(path)
                                        .map(|(title, artist, _, _)| {
                                            format_track_label(title, artist)
                                        })
                                        .unwrap_or_else(|| {
                                            path.file_stem()
                                                .and_then(|s| s.to_str())
                                                .map(|s| s.trim().to_owned())
                                                .unwrap_or_default()
                                        });
                                    (label, BatchItemOutcome::Skipped, false, false)
                                } else {
                                    let (title, artist, album, duration_s) =
                                        meta_map.get(path).cloned().unwrap_or_else(|| {
                                            LyricsLoader::probe_track_metadata(path)
                                        });
                                    let track_label = format_track_label(&title, &artist);

                                    let query =
                                        LyricQuery::normalized(&title, &artist, &album, duration_s);
                                    match resolver.fetch_best(&query, providers, cancel) {
                                        Ok(cand) => match cand.best_text() {
                                            Some(text) => match save_batch_lyrics(
                                                path,
                                                text,
                                                save_mode,
                                                playing_path.as_deref(),
                                                spare_path.as_deref(),
                                            ) {
                                                Ok(did_embed) => {
                                                    let outcome = if cand.is_synced() {
                                                        BatchItemOutcome::Synced(
                                                            cand.source.to_owned(),
                                                        )
                                                    } else {
                                                        BatchItemOutcome::Plain(
                                                            cand.source.to_owned(),
                                                        )
                                                    };
                                                    (track_label, outcome, did_embed, true)
                                                }
                                                Err(err) => (
                                                    track_label,
                                                    BatchItemOutcome::Failed(err),
                                                    false,
                                                    false,
                                                ),
                                            },
                                            None => (
                                                track_label,
                                                BatchItemOutcome::NotFound,
                                                false,
                                                false,
                                            ),
                                        },
                                        Err(FetchLyricsError::Cancelled) => {
                                            let mut g =
                                                stats.lock().unwrap_or_else(|p| p.into_inner());
                                            g.cancelled = true;
                                            break;
                                        }
                                        Err(
                                            FetchLyricsError::NotFound
                                            | FetchLyricsError::InvalidQuery,
                                        ) => {
                                            (track_label, BatchItemOutcome::NotFound, false, false)
                                        }
                                        Err(err) => (
                                            track_label,
                                            BatchItemOutcome::Failed(err.to_string()),
                                            false,
                                            false,
                                        ),
                                    }
                                };

                                let mut g = stats.lock().unwrap_or_else(|p| p.into_inner());
                                g.processed += 1;
                                match &outcome {
                                    BatchItemOutcome::Synced(_) => g.found_synced += 1,
                                    BatchItemOutcome::Plain(_) => g.found_plain += 1,
                                    BatchItemOutcome::Skipped => g.skipped += 1,
                                    BatchItemOutcome::NotFound => g.not_found += 1,
                                    BatchItemOutcome::Failed(_) => g.failed += 1,
                                }
                                if did_embed {
                                    g.embedded_paths.push(path.clone());
                                }
                                if did_touch {
                                    g.touched_paths.insert(path.clone());
                                }
                                let _ = progress_tx.send(LyricsMsg::BatchProgress(
                                    LyricsBatchProgress {
                                        job_id,
                                        phase: "fetching".to_owned(),
                                        discovered_total,
                                        processed: g.processed,
                                        current_track: track_label.clone(),
                                        latest: Some(BatchLogEntry {
                                            track_label,
                                            outcome,
                                        }),
                                    },
                                ));
                            }
                        });
                    }
                });
            }

            let stats = stats.into_inner().unwrap_or_else(|p| p.into_inner());
            let cancelled = stats.cancelled || cancel.load(Ordering::Relaxed);

            let _ = tx.send(LyricsMsg::BatchDone(Some(LyricsBatchDone {
                summary: LyricsBatchSummary {
                    job_id,
                    total: discovered_total,
                    found_synced: stats.found_synced,
                    found_plain: stats.found_plain,
                    skipped: stats.skipped,
                    not_found: stats.not_found,
                    failed: stats.failed,
                    cancelled,
                },
                embedded_paths: stats.embedded_paths,
                touched_paths: stats.touched_paths,
            })));
        });
    }

    pub(crate) fn cancel_lyrics_batch(&mut self) {
        if let Some(cancel) = &self.lyrics.batch_cancel {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    pub(crate) fn handle_lyrics_batch_done(&mut self, done: Option<LyricsBatchDone>) {
        self.lyrics.batch_cancel = None;
        let Some(done) = done else {
            return;
        };

        let now = Instant::now();
        for p in done.embedded_paths {
            self.library.suppress_watch_paths.insert(p, now);
        }

        if let Some(cur) = self.queue.current().cloned()
            && cur
                .local_track()
                .is_some_and(|t| done.touched_paths.contains(&t.local_path()))
        {
            self.load_lyrics_async(&cur);
        }

        let s = &done.summary;
        self.emit_batch_finished(s.clone());

        let found_total = s.found_synced + s.found_plain;
        let batch_params = vec![
            NoticeParam::new("synced", s.found_synced.to_string()),
            NoticeParam::new("plain", s.found_plain.to_string()),
            NoticeParam::new("skipped", s.skipped.to_string()),
            NoticeParam::new("not_found", s.not_found.to_string()),
            NoticeParam::new("failed", s.failed.to_string()),
        ];
        let (kind, msg, code) = if s.cancelled {
            (
                NoticeKind::Info,
                format!(
                    "Lyrics cancelled · {} synced, {} plain",
                    s.found_synced, s.found_plain
                ),
                NoticeCode::LyricsBatchCancelled,
            )
        } else if found_total > 0 {
            (
                NoticeKind::Success,
                format!(
                    "Lyrics done · {} synced, {} plain, {} skipped",
                    s.found_synced, s.found_plain, s.skipped
                ),
                NoticeCode::LyricsBatchFinished,
            )
        } else if s.failed > 0 {
            (
                NoticeKind::Error,
                format!("Lyrics failed · {} errors", s.failed),
                NoticeCode::LyricsBatchFinished,
            )
        } else {
            (
                NoticeKind::Info,
                format!(
                    "Lyrics done · {} skipped, {} not found",
                    s.skipped, s.not_found
                ),
                NoticeCode::LyricsBatchFinished,
            )
        };
        self.notice_coded(kind, msg, Some(code), batch_params);
    }
}

/// Keeps the unused-import checker honest when the feature matrix drops `scanner`.
#[allow(dead_code)]
fn _path(_: &Path) {}
