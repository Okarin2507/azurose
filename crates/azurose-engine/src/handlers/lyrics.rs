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
use crate::protocol::types::{LyricSaveMode, LyricsBatchProgress, LyricsBatchSummary};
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
        }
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
                    let doc = LyricsLoader::load(&path);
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
            None => self.lyrics.msg_rx = None,
        }
    }

    pub(crate) fn emit_batch_finished(&mut self, summary: LyricsBatchSummary) {
        self.emit(EventKind::Lyrics(event::lyrics::Event::BatchFinished(
            summary,
        )));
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
