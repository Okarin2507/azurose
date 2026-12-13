//! Lyrics loading, accent-palette extraction and the batched online lyrics fetch.
//!
//! Port of `legacy/desktop-iced/src/controller/lyrics_batch.rs` plus the lyrics/accent loaders
//! from `controller/playback.rs`. Worker progress is sent as [`LyricsMsg`] and emitted by the
//! coordinator, so the event stream keeps one sequencer.

mod batch;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use azurose_core::{
    CoverPalette, CoverPaths, LyricsDoc, LyricsLoader, PlayableTrack, extract_cover_palette,
};
use tokio::sync::mpsc;

use crate::coordinator::Coordinator;
use crate::protocol::command::lyrics::Command as LyricsCommand;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{
    LyricSaveMode, LyricsBatchProgress, LyricsBatchSummary, LyricsSaveTarget, NoticeCode,
    NoticeKind, NoticeParam,
};
#[cfg(feature = "ytm")]
use azurose_online::lyrics_lookup::{
    LyricProviders as OnlineLyricProviders, LyricQuery, OnlineLyricsResolver,
};

pub(crate) use batch::LyricsBatchDone;

pub(crate) enum LyricsMsg {
    Loaded {
        track_id: String,
        doc: Option<LyricsDoc>,
    },
    Accent {
        track_id: String,
        palette: Option<CoverPalette>,
    },
    BatchProgress(LyricsBatchProgress),
    BatchDone(Option<LyricsBatchDone>),
    /// One chosen online candidate was saved (GAP-B2); `error` carries the failure text.
    Applied {
        track_id: String,
        doc: Option<LyricsDoc>,
        error: Option<String>,
    },
}

pub(crate) struct LyricsState {
    pub(crate) cancel: Option<Arc<AtomicBool>>,
    pub(crate) msg_rx: Option<mpsc::UnboundedReceiver<LyricsMsg>>,
    msg_tx: mpsc::UnboundedSender<LyricsMsg>,
    pub(crate) batch_cancel: Option<Arc<AtomicBool>>,
}

impl LyricsState {
    pub(crate) fn new() -> Self {
        let (msg_tx, msg_rx) = mpsc::unbounded_channel();
        Self {
            cancel: None,
            msg_rx: Some(msg_rx),
            msg_tx,
            batch_cancel: None,
        }
    }

    pub(crate) fn sender(&self) -> mpsc::UnboundedSender<LyricsMsg> {
        self.msg_tx.clone()
    }
}

impl Coordinator {
    pub(crate) fn handle_lyrics_command(&mut self, cmd: LyricsCommand) {
        match cmd {
            LyricsCommand::ReloadCurrent => {
                if let Some(cur) = self.queue.current().cloned() {
                    self.load_lyrics_async(&cur);
                }
            }
            LyricsCommand::StartBatch {
                job_id,
                targets,
                save_mode,
                skip_existing,
                providers,
            } => {
                self.start_lyrics_batch(job_id, targets, save_mode, skip_existing, providers);
            }
            LyricsCommand::CancelBatch => self.cancel_lyrics_batch(),
            LyricsCommand::ApplyLyrics {
                track_id,
                text,
                target,
            } => self.apply_online_lyrics(track_id, text, target),
        }
    }

    /// Saves one picker-chosen candidate (GAP-B2) off the actor; the [`LyricsMsg::Applied`]
    /// completion re-emits `Lyrics::Updated` when the saved track is the current one.
    pub(crate) fn apply_online_lyrics(
        &mut self,
        track_id: String,
        text: String,
        target: LyricsSaveTarget,
    ) {
        if text.trim().is_empty() {
            self.notice_coded(
                NoticeKind::Error,
                "Lyrics not saved · the chosen lyrics are empty",
                Some(NoticeCode::LyricsNotSaved),
                vec![NoticeParam::new("error", "empty lyrics")],
            );
            return;
        }
        // The sidecar target needs the track's file; the cache target keys on the track id alone
        // and also works for tracks outside the library (mobile).
        let audio_path = match target {
            LyricsSaveTarget::Sidecar => {
                let found = self
                    .albums
                    .iter()
                    .flat_map(|album| album.tracks.iter())
                    .find(|track| track.id == track_id)
                    .map(|track| PathBuf::from(&track.file_path));
                let Some(path) = found else {
                    self.notice_coded(
                        NoticeKind::Error,
                        "Lyrics not saved · track not found in the library",
                        Some(NoticeCode::LyricsNotSaved),
                        vec![
                            NoticeParam::new("error", "track not found"),
                            NoticeParam::new("track", track_id.clone()),
                        ],
                    );
                    return;
                };
                Some(path)
            }
            LyricsSaveTarget::Cache => None,
        };
        let tx = self.lyrics.sender();
        tokio::task::spawn_blocking(move || {
            let (doc, error) = match apply_fetched_lyrics(
                &track_id,
                &text,
                target,
                audio_path.as_deref(),
            ) {
                Ok(doc) => (doc, None),
                Err(err) => (None, Some(err)),
            };
            let _ = tx.send(LyricsMsg::Applied {
                track_id,
                doc,
                error,
            });
        });
    }

    pub(crate) fn cancel_lyrics_load(&mut self) {
        if let Some(cancel) = self.lyrics.cancel.take() {
            cancel.store(true, Ordering::Release);
        }
    }

    pub(crate) fn load_lyrics_async(&mut self, track: &PlayableTrack) {
        self.cancel_lyrics_load();
        let id = track.runtime_key().to_owned();
        let tx = self.lyrics.sender();
        match track {
            PlayableTrack::Local(local) => {
                let path = PathBuf::from(&local.file_path);
                tokio::task::spawn_blocking(move || {
                    // A picker-applied cache entry (GAP-B2 `Cache` target) wins over the
                    // sidecar/tag load below — the same precedence Android's `lyrics()` uses —
                    // so ReloadCurrent, a replay and a restart all keep showing it.
                    let doc = LyricsLoader::load_cached(&id).or_else(|| LyricsLoader::load(&path));
                    let _ = tx.send(LyricsMsg::Loaded { track_id: id, doc });
                });
            }
            PlayableTrack::YouTubeMusic(ytm) => {
                #[cfg(feature = "ytm")]
                {
                    let cancel = Arc::new(AtomicBool::new(false));
                    self.lyrics.cancel = Some(Arc::clone(&cancel));
                    let title = ytm.title.clone();
                    let artist = ytm.artist.clone();
                    let album = ytm.album.clone();
                    let duration_s =
                        (ytm.duration > 0.0 && ytm.duration.is_finite()).then_some(ytm.duration);
                    let video_id = ytm.video_id.clone();
                    let providers = OnlineLyricProviders::from_settings(&self.settings);
                    let auth = self.ytm_lyrics_auth();
                    tokio::task::spawn_blocking(move || {
                        // A cache-applied entry wins over the network lookups below (see the
                        // local branch): picker-saved lyrics for a stream survive reloads.
                        if let Some(doc) = LyricsLoader::load_cached(&id) {
                            let _ = tx.send(LyricsMsg::Loaded {
                                track_id: id,
                                doc: Some(doc),
                            });
                            return;
                        }
                        let (mut doc, plain) =
                            crate::handlers::ytm::fetch_ytm_timed_lyrics(&video_id, &auth, &cancel);
                        if doc.is_none()
                            && !cancel.load(Ordering::Acquire)
                            && providers.any_enabled()
                        {
                            let query = LyricQuery::normalized(&title, &artist, &album, duration_s);
                            if let Ok(cand) = OnlineLyricsResolver::shared_resolver()
                                .fetch_best(&query, providers, &cancel)
                                && let Some(text) = cand.best_text()
                            {
                                doc = LyricsLoader::parse(text, cand.source);
                            }
                        }
                        if doc.is_none()
                            && !cancel.load(Ordering::Acquire)
                            && let Some(plain) = plain
                        {
                            doc = crate::handlers::ytm::ytm_plain_lyrics_doc(&plain);
                        }
                        if !cancel.load(Ordering::Acquire) {
                            let _ = tx.send(LyricsMsg::Loaded { track_id: id, doc });
                        }
                    });
                }
                #[cfg(not(feature = "ytm"))]
                {
                    let _ = ytm;
                    tokio::task::spawn_blocking(move || {
                        let _ = tx.send(LyricsMsg::Loaded {
                            track_id: id,
                            doc: None,
                        });
                    });
                }
            }
        }
    }

    pub(crate) fn load_accent_async(&mut self, track: Option<&PlayableTrack>) {
        if !self.settings.accent_from_cover {
            self.emit(EventKind::Transport(
                event::transport::Event::AccentPaletteChanged {
                    palette: None,
                    track_id: None,
                },
            ));
            return;
        }
        let Some(track) = track else {
            self.emit(EventKind::Transport(
                event::transport::Event::AccentPaletteChanged {
                    palette: None,
                    track_id: None,
                },
            ));
            return;
        };
        let id = track.runtime_key().to_owned();
        let cover_path = match track {
            PlayableTrack::Local(t) => t
                .cover_thumb_path
                .as_ref()
                .or(t.cover_full_path.as_ref())
                .cloned(),
            PlayableTrack::YouTubeMusic(y) => {
                let p = CoverPaths::ytm_art_path(&y.video_id);
                p.exists().then_some(p)
            }
        };
        let Some(path) = cover_path else {
            self.emit(EventKind::Transport(
                event::transport::Event::AccentPaletteChanged {
                    palette: None,
                    track_id: Some(id),
                },
            ));
            return;
        };
        let tx = self.lyrics.sender();
        tokio::task::spawn_blocking(move || {
            let palette = extract_cover_palette(&path);
            let _ = tx.send(LyricsMsg::Accent {
                track_id: id,
                palette,
            });
        });
    }

    pub(crate) fn handle_lyrics_msg(&mut self, msg: Option<LyricsMsg>) {
        match msg {
            Some(LyricsMsg::Loaded { track_id, doc }) => {
                if self
                    .queue
                    .current()
                    .is_some_and(|t| t.runtime_key() == track_id)
                {
                    self.emit(EventKind::Lyrics(event::lyrics::Event::Updated {
                        track_id: Some(track_id),
                        lyrics: doc,
                    }));
                }
            }
            Some(LyricsMsg::Accent { track_id, palette }) => {
                if self
                    .queue
                    .current()
                    .is_some_and(|t| t.runtime_key() == track_id)
                {
                    self.emit(EventKind::Transport(
                        event::transport::Event::AccentPaletteChanged {
                            palette,
                            track_id: Some(track_id),
                        },
                    ));
                }
            }
            Some(LyricsMsg::BatchProgress(progress)) => {
                self.emit(EventKind::Lyrics(event::lyrics::Event::BatchProgress(
                    progress,
                )));
            }
            Some(LyricsMsg::BatchDone(done)) => self.handle_lyrics_batch_done(done),
            Some(LyricsMsg::Applied {
                track_id,
                doc,
                error,
            }) => {
                match error {
                    Some(err) => self.notice_coded(
                        NoticeKind::Error,
                        format!("Lyrics not saved · {err}"),
                        Some(NoticeCode::LyricsNotSaved),
                        vec![NoticeParam::new("error", err)],
                    ),
                    None => {
                        if self
                            .queue
                            .current()
                            .is_some_and(|t| t.runtime_key() == track_id)
                        {
                            self.emit(EventKind::Lyrics(event::lyrics::Event::Updated {
                                track_id: Some(track_id),
                                lyrics: doc.clone(),
                            }));
                        }
                        let (lyrics_text, lyrics_params) = match &doc {
                            Some(doc) => (
                                format!("Lyrics saved · {}", doc.source),
                                vec![NoticeParam::new("source", doc.source.to_owned())],
                            ),
                            None => ("Lyrics saved".to_owned(), Vec::new()),
                        };
                        self.notice_coded(
                            NoticeKind::Success,
                            lyrics_text,
                            Some(NoticeCode::LyricsSaved),
                            lyrics_params,
                        );
                    }
                }
            }
            None => self.lyrics.msg_rx = None,
        }
    }

    pub(crate) fn emit_batch_finished(&mut self, summary: LyricsBatchSummary) {
        self.emit(EventKind::Lyrics(event::lyrics::Event::BatchFinished(
            summary,
        )));
    }
}

/// Whether `path` may receive a sidecar `.lrc`: a real, existing local audio file. SAF
/// documents (`/saf/…`), iOS bookmark ids (`root:…`), `content:` URIs, relative paths and
/// missing files are rejected — `write_lrc` would otherwise create stray directories beside a
/// path that is not a file on this host.
pub(crate) fn is_sidecar_target_path(path: &std::path::Path) -> bool {
    let raw = path.to_string_lossy();
    !azurose_core::is_saf_path(&raw)
        && !raw.starts_with("root:")
        && !raw.starts_with("content:")
        && path.is_absolute()
        && path.is_file()
}

/// Saves one chosen online candidate (GAP-B2): beside the file for `Sidecar`, into the
/// app-private `lyrics_cache/` for `Cache`. Blocking; returns the parsed doc the UI shows.
/// `audio_path` is required only for the sidecar target, and must pass
/// [`is_sidecar_target_path`].
pub(crate) fn apply_fetched_lyrics(
    track_id: &str,
    text: &str,
    target: LyricsSaveTarget,
    audio_path: Option<&std::path::Path>,
) -> Result<Option<LyricsDoc>, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("the chosen lyrics are empty".to_owned());
    }
    match target {
        LyricsSaveTarget::Sidecar => {
            let path = audio_path.ok_or_else(|| "no audio file for the sidecar target".to_owned())?;
            if !is_sidecar_target_path(path) {
                return Err(
                    "the sidecar target needs an existing local audio file".to_owned(),
                );
            }
            LyricsLoader::write_lrc(path, trimmed).map_err(|e| e.to_string())?;
            Ok(LyricsLoader::parse(trimmed, "LRC"))
        }
        LyricsSaveTarget::Cache => {
            LyricsLoader::save_cached(track_id, trimmed).map_err(|e| e.to_string())
        }
    }
}

/// Writes fetched lyrics as a sidecar `.lrc` and/or an embedded tag.
pub(crate) fn save_batch_lyrics(
    path: &std::path::Path,
    text: &str,
    mode: LyricSaveMode,
    playing_path: Option<&std::path::Path>,
    spare_path: Option<&std::path::Path>,
) -> Result<bool, String> {
    let mut did_embed = false;
    if matches!(mode, LyricSaveMode::EmbedTag | LyricSaveMode::Both) {
        if playing_path.is_some_and(|p| p == path) || spare_path.is_some_and(|p| p == path) {
            return Err("Track currently playing (pause to embed)".to_owned());
        }
        azurose_core::TagWriter::write(
            path,
            &azurose_core::TagEdit {
                lyrics: Some(text.to_owned()),
                ..Default::default()
            },
        )
        .map_err(|e| e.to_string())?;
        did_embed = true;
    }
    if matches!(mode, LyricSaveMode::SidecarLrc | LyricSaveMode::Both) {
        LyricsLoader::write_lrc(path, text).map_err(|e| e.to_string())?;
    }
    Ok(did_embed)
}

#[cfg(test)]
mod tests;
