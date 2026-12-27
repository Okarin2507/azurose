//! YTM radio/autoplay, tool probing and the YTM→library listen link.
//!
//! Port of `legacy/desktop-iced/src/controller/ytm.rs` (the radio/tools/listen half).

use std::sync::Arc;

use azurose_core::{PlayableTrack, YtmTrack};
use azurose_online::ytm::{InnertubeClient, YtmError, YtmToolStatus, check_ytdlp_tools};
use azurose_online::{LocalTrackRef, RemoteTrack, match_remote_tracks_many};
use tracing::debug;

use super::state::{YtmRadioDone, YtmRadioKind, dedup_radio_tracks, should_trigger_autoplay_radio};
use crate::coordinator::Coordinator;
use crate::handlers::playback::track_key_is_ytm;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeKind, SourceDescriptor, SourceKind, StreamInfo};

const MAX_RADIO_BATCH: usize = 25;

fn match_single_ytm_to_library(
    title: &str,
    artist: &str,
    album: &str,
    duration_s: f64,
    albums: &[azurose_core::Album],
) -> Option<String> {
    if albums.is_empty() {
        return None;
    }
    let local: Vec<LocalTrackRef> = albums
        .iter()
        .flat_map(|a| {
            a.tracks.iter().map(|t| LocalTrackRef {
                id: t.id.clone(),
                title: t.title.clone(),
                artist: t.artist.clone(),
                album: t.album.clone(),
                duration_s: t.duration,
            })
        })
        .collect();
    let remote = [RemoteTrack {
        title: title.to_owned(),
        artist: artist.to_owned(),
        album: album.to_owned(),
        duration_s: (duration_s.is_finite() && duration_s > 0.0).then_some(duration_s),
        video_id: None,
    }];
    match_remote_tracks_many(&remote, &local)
        .into_iter()
        .next()
        .flatten()
}

impl Coordinator {
    pub(crate) fn cancel_ytm_radio(&mut self) {
        self.ytm.radio_gen = self.ytm.radio_gen.wrapping_add(1);
        self.ytm.radio_in_flight = None;
    }

    pub(crate) async fn start_ytm_radio(&mut self, seed: YtmTrack) {
        if !self.settings.ytm_enabled {
            self.notice(NoticeKind::Warn, "YouTube Music is disabled in Settings");
            return;
        }
        let source = SourceDescriptor {
            kind: SourceKind::Radio,
            title: Some(seed.title.clone()),
            key: Some(seed.video_id.clone()),
        };
        self.play_track_list(
            source,
            vec![PlayableTrack::YouTubeMusic(seed.clone())],
            Some(0),
            Some(false),
        )
        .await;
        self.spawn_ytm_radio_fetch(seed, YtmRadioKind::StartRadio);
    }

    fn spawn_ytm_radio_fetch(&mut self, seed: YtmTrack, kind: YtmRadioKind) {
        self.ytm.radio_gen = self.ytm.radio_gen.wrapping_add(1);
        let generation = self.ytm.radio_gen;
        self.ytm.radio_in_flight = Some(seed.video_id.clone());
        let tx = self.ytm.sender();
        let auth = self.ytm.auth_context.clone();
        let auth_epoch = self.ytm.auth_epoch;
        tokio::task::spawn_blocking(move || {
            // Always seed radio via RDAMVM<vid> rather than the track's own OLAK/PL list.
            let result =
                InnertubeClient::shared().fetch_radio_next(&seed.video_id, None, auth.as_ref());
            let _ = tx.send(super::state::YtmMsg::Radio(YtmRadioDone {
                generation,
                kind,
                auth_epoch,
                result,
            }));
        });
    }

    pub(crate) fn maybe_trigger_ytm_autoplay_radio(&mut self) {
        let Some(seed) = should_trigger_autoplay_radio(
            self.settings.ytm_enabled,
            self.settings.ytm_autoplay_radio,
            self.queue.repeat(),
            self.ytm.radio_in_flight.is_some(),
            self.queue.pending_after_current(),
            self.queue.source_tracks().last().map(Arc::as_ref),
        ) else {
            return;
        };
        self.spawn_ytm_radio_fetch(seed, YtmRadioKind::Autoplay);
    }

    pub(crate) async fn handle_ytm_radio_done(&mut self, done: Option<YtmRadioDone>) {
        self.ytm.radio_in_flight = None;
        let Some(done) = done else {
            return;
        };
        if done.generation != self.ytm.radio_gen {
            return;
        }
        match done.result {
            Ok(page) => {
                let tracks = dedup_radio_tracks(
                    self.queue.source_tracks().iter().map(Arc::as_ref),
                    page.tracks,
                    MAX_RADIO_BATCH,
                );
                if !tracks.is_empty() {
                    let _ = self.queue.append_auto(tracks);
                    self.emit_queue();
                    self.sync_mpv_next();
                    self.sync_mpris();
                }
            }
            Err(YtmError::AuthExpired) => {
                self.expire_ytm_auth(
                    done.auth_epoch,
                    "YouTube authentication rejected".to_owned(),
                );
                if done.kind == YtmRadioKind::StartRadio {
                    self.notice(NoticeKind::Error, "Radio failed · authentication expired");
                }
            }
            Err(err) => match done.kind {
                YtmRadioKind::StartRadio => {
                    self.notice(NoticeKind::Error, format!("Radio failed · {err}"));
                }
                YtmRadioKind::Autoplay => {
                    debug!(error = %err, "YouTube Music autoplay radio failed");
                }
            },
        }
    }

    pub(crate) fn probe_ytm_tools_lazy(&mut self, force: bool) {
        if self.ytm.tool_probe_in_flight || (!force && self.ytm.tool_probe_started) {
            return;
        }
        self.ytm.tool_probe_started = true;
        self.ytm.tool_probe_in_flight = true;
        let tx = self.ytm.sender();
        tokio::task::spawn_blocking(move || {
            let _ = tx.send(super::state::YtmMsg::ToolProbe(Some(check_ytdlp_tools())));
        });
    }

    pub(crate) fn handle_ytm_tool_probe_done(&mut self, status: Option<YtmToolStatus>) {
        self.ytm.tool_probe_in_flight = false;
        if let Some(st) = status {
            self.ytm.last_js_runtime = st.js_runtime.clone();
            self.emit(EventKind::Ytm(event::ytm::Event::ToolStatus {
                ytdlp_version: st.ytdlp_version,
                js_runtime: st.js_runtime,
            }));
        }
    }

    pub(crate) fn spawn_ytm_listen_link(&mut self, track: &PlayableTrack, start_ms: i64) {
        if !track_key_is_ytm(track.runtime_key()) || self.albums.is_empty() {
            return;
        }
        let key = track.runtime_key().to_owned();
        let title = track.title().to_owned();
        let artist = track.artist().to_owned();
        let album = track.album().to_owned();
        let duration_s = track.duration();
        let albums = Arc::clone(&self.albums);
        let tx = self.ytm.sender();
        tokio::task::spawn_blocking(move || {
            let matched = match_single_ytm_to_library(&title, &artist, &album, duration_s, &albums);
            let _ = tx.send(super::state::YtmMsg::ListenLink(Some((
                key, start_ms, matched,
            ))));
        });
    }

    pub(crate) fn handle_ytm_listen_link_done(
        &mut self,
        msg: Option<(String, i64, Option<String>)>,
    ) {
        let Some((key, start_ms, matched_id)) = msg else {
            return;
        };
        if let Some((cur_track, cur_start, cur_linked)) = self.listens.current.as_mut()
            && cur_track.runtime_key() == key
            && *cur_start == start_ms
        {
            *cur_linked = matched_id;
        }
    }

    /// Keeps the stream-info event shape available to the video handler.
    pub(crate) fn emit_ytm_stream_info(
        &self,
        key: &str,
        codec: String,
        bitrate_kbps: i32,
        sample_rate: i32,
    ) {
        self.emit(EventKind::Audio(event::audio::Event::StreamInfoUpdated(
            StreamInfo {
                key: key.to_owned(),
                codec,
                bitrate_kbps,
                sample_rate,
                // A YTM stream is lossy by definition: direct at best, never bit-perfect.
                bit_perfect_reasons: vec![crate::protocol::types::BitPerfectReason::LossyCodec],
            },
        )));
    }
}
