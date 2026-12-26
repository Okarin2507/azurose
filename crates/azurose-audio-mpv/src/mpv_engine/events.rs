use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};

use tokio::sync::mpsc;

use azurose_core::backend::AudioFormatInfo;
use crate::libmpv::{LibMpvClient, MpvEventMsg, MpvValue};

use super::{
    AudioPath, EOF_SETTLE, EngineEvent, PrefetchedNext, SharedState, TIME_POS_REQUEST_ID,
    send_loadfile_replace,
};

pub(super) fn handle_raw_message(
    msg: MpvEventMsg,
    shared: &Arc<SharedState>,
    out_tx: &mpsc::UnboundedSender<EngineEvent>,
    lib: &Weak<LibMpvClient>,
) {
    match msg {
        MpvEventMsg::CommandReply {
            request_id,
            error,
            data,
        } => {
            if request_id == shared.load_request_id.load(Ordering::Acquire) {
                if let Some(reason) = error {
                    shared.current_entry_id.store(-1, Ordering::Release);
                    let path = shared
                        .current_path
                        .lock()
                        .ok()
                        .and_then(|g| g.clone())
                        .unwrap_or_default();
                    let _ = out_tx.send(EngineEvent::PlaybackFailed { path, reason });
                } else if let Some(entry) = data
                    .as_map()
                    .and_then(|m| m.get("playlist_entry_id"))
                    .and_then(MpvValue::as_i64)
                {
                    shared.current_entry_id.store(entry, Ordering::Release);
                }
                return;
            }
            if let Some(promote) = shared
                .pending_promote
                .lock()
                .ok()
                .and_then(|mut pp| {
                    pp.as_ref()
                        .is_some_and(|p| p.request_id == request_id)
                        .then(|| pp.take())
                        .flatten()
                })
            {
                if error.is_some() {
                    // Explicit `playlist-next` failed (for example, the appended entry was
                    // already gone): fall back transparently to `loadfile replace`.
                    if let Ok(validated) = promote.target.validate()
                        && let Some(client) = lib.upgrade()
                    {
                        shared.current_entry_id.store(-1, Ordering::Release);
                        let fallback_id = shared.next_request_id.fetch_add(1, Ordering::Relaxed);
                        shared.load_request_id.store(fallback_id, Ordering::Release);
                        send_loadfile_replace(&client, fallback_id, validated, &promote.target, 0.0);
                        client.set_property("pause", if promote.paused { "yes" } else { "no" });
                    } else {
                        shared.current_entry_id.store(-1, Ordering::Release);
                        let _ = out_tx.send(EngineEvent::PlaybackFailed {
                            path: promote.runtime_key,
                            reason: error.unwrap_or_else(|| "playlist-next failed".to_owned()),
                        });
                    }
                }
                return;
            }
            if let Ok(mut ar) = shared.append_requests.lock()
                && let Some(appended) = ar.remove(&request_id)
            {
                let is_http = shared
                    .append_is_http
                    .lock()
                    .ok()
                    .and_then(|mut ai| ai.remove(&request_id))
                    .unwrap_or(false);
                let target = shared
                    .append_targets
                    .lock()
                    .ok()
                    .and_then(|mut at| at.remove(&request_id));
                if error.is_none()
                    && let Some(entry) = data
                        .as_map()
                        .and_then(|m| m.get("playlist_entry_id"))
                        .and_then(MpvValue::as_i64)
                {
                    if let Ok(mut q) = shared.queued.lock() {
                        q.insert(entry, appended.clone());
                    }
                    if let Ok(mut qi) = shared.queued_is_http.lock() {
                        qi.insert(entry, is_http);
                    }
                    if let Some(target) = target
                        && let Ok(mut pn) = shared.prefetched_next.lock()
                    {
                        *pn = Some(PrefetchedNext {
                            entry_id: entry,
                            runtime_key: appended,
                            target,
                        });
                    }
                }
            }
        }
        MpvEventMsg::GetPropertyReply {
            request_id,
            error,
            data,
        } => {
            if request_id == TIME_POS_REQUEST_ID {
                if error.is_none()
                    && let Some(pos) = data.as_f64()
                    && pos.is_finite()
                {
                    let _ = out_tx.send(EngineEvent::TimePos(pos));
                }
                return;
            }
            if let Ok(mut p) = shared.pending.lock()
                && let Some(tx) = p.remove(&request_id)
            {
                let reply = if error.is_some() {
                    MpvValue::None
                } else {
                    data
                };
                let _ = tx.send(reply);
            }
        }
        MpvEventMsg::FileLoaded => {
            shared.file_loaded.store(true, Ordering::Release);
            let paused = shared.paused.load(Ordering::Acquire);
            shared.playing.store(!paused, Ordering::Release);
            let _ = out_tx.send(EngineEvent::FileLoaded);
            // mpv reports `pause` only when it changes; a file starting under an unchanged
            // pause=no would otherwise never be announced as playing.
            let _ = out_tx.send(EngineEvent::Pause(paused));
            let seek = shared.pending_seek.lock().ok().and_then(|mut g| g.take());
            if let Some(sec) = seek
                && let Some(client) = lib.upgrade()
            {
                let s = sec.to_string();
                client.command(0, &["seek", &s, "absolute"]);
                client.get_property(TIME_POS_REQUEST_ID, "time-pos");
            }
        }
        MpvEventMsg::StartFile { playlist_entry_id } => {
            if let Ok(mut pn) = shared.prefetched_next.lock()
                && pn
                    .as_ref()
                    .is_some_and(|p| p.entry_id == playlist_entry_id)
            {
                *pn = None;
            }
            let next_path = shared
                .queued
                .lock()
                .ok()
                .and_then(|mut q| q.remove(&playlist_entry_id));
            let next_is_http = shared
                .queued_is_http
                .lock()
                .ok()
                .and_then(|mut qi| qi.remove(&playlist_entry_id));
            if let Some(path) = next_path {
                shared
                    .current_entry_id
                    .store(playlist_entry_id, Ordering::Release);
                if let Some(is_http) = next_is_http {
                    shared.current_is_http.store(is_http, Ordering::Release);
                }
                if let Ok(mut cp) = shared.current_path.lock() {
                    *cp = Some(path.clone());
                }
                let _ = out_tx.send(EngineEvent::AdvancedToNext(path));
            }
        }
        MpvEventMsg::EndFile {
            reason,
            playlist_entry_id,
            file_error,
        } => {
            shared.file_loaded.store(false, Ordering::Release);
            shared.playing.store(false, Ordering::Release);
            if reason == "error" {
                // The `eof-reached` just before this was the failure, not the end of the track.
                shared.eof_gen.fetch_add(1, Ordering::AcqRel);
            }
            if reason == "error"
                && playlist_entry_id == shared.current_entry_id.load(Ordering::Acquire)
            {
                shared.current_entry_id.store(-1, Ordering::Release);
                let path = shared
                    .current_path
                    .lock()
                    .ok()
                    .and_then(|g| g.clone())
                    .unwrap_or_default();
                let _ = out_tx.send(EngineEvent::PlaybackFailed {
                    path,
                    reason: file_error.unwrap_or_else(|| "error".to_owned()),
                });
            }
        }
        MpvEventMsg::PropertyChange { name, data } => match name.as_str() {
            "audio-params" => {
                let fmt = parse_audio_format(&data);
                let out = shared.path_out.lock().ok().and_then(|g| g.clone());
                if let Ok(mut g) = shared.path_in.lock() {
                    *g = fmt.clone();
                }
                let _ = out_tx.send(EngineEvent::AudioPathChanged(AudioPath {
                    input: fmt,
                    output: out,
                }));
            }
            "audio-out-params" => {
                let fmt = parse_audio_format(&data);
                let input = shared.path_in.lock().ok().and_then(|g| g.clone());
                if let Ok(mut g) = shared.path_out.lock() {
                    *g = fmt.clone();
                }
                let _ = out_tx.send(EngineEvent::AudioPathChanged(AudioPath {
                    input,
                    output: fmt,
                }));
            }
            // Unavailable (no video) arrives as a non-integer node: size 0.
            "dwidth" => {
                let w = data.as_i64().filter(|v| *v > 0).unwrap_or(0) as u64;
                shared.set_video_dim(Some(w), None);
            }
            "dheight" => {
                let h = data.as_i64().filter(|v| *v > 0).unwrap_or(0) as u64;
                shared.set_video_dim(None, Some(h));
            }
            "duration" => {
                if let Some(d) = data.as_f64()
                    && d.is_finite()
                {
                    let _ = out_tx.send(EngineEvent::Duration(d));
                }
            }
            "pause" => {
                if let Some(paused) = data.as_bool() {
                    shared.paused.store(paused, Ordering::Release);
                    let loaded = shared.file_loaded.load(Ordering::Acquire);
                    shared.playing.store(!paused && loaded, Ordering::Release);
                    let _ = out_tx.send(EngineEvent::Pause(paused));
                }
            }
            "paused-for-cache" => {
                if let Some(buffering) = data.as_bool() {
                    let _ = out_tx.send(EngineEvent::Buffering(buffering));
                }
            }
            "eof-reached" if data.as_bool() == Some(true) => {
                let generation = shared.eof_gen.fetch_add(1, Ordering::AcqRel) + 1;
                let shared = Arc::clone(shared);
                let tx = out_tx.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(EOF_SETTLE).await;
                    if shared.eof_gen.load(Ordering::Acquire) == generation {
                        let _ = tx.send(EngineEvent::EndOfFile);
                    }
                });
            }
            _ => {}
        },
        MpvEventMsg::Shutdown { unexpected } => {
            if unexpected {
                shared.reset_playback();
                let _ = out_tx.send(EngineEvent::Exited);
            }
        }
    }
}

fn parse_audio_format(val: &MpvValue) -> Option<AudioFormatInfo> {
    let map = val.as_map()?;
    let format = map.get("format").and_then(MpvValue::as_str)?.to_owned();
    let rate = map.get("samplerate").and_then(MpvValue::as_i64)? as i32;
    let channels = map
        .get("channel-count")
        .and_then(MpvValue::as_i64)
        .unwrap_or(0) as i32;
    (rate > 0).then_some(AudioFormatInfo {
        format,
        rate,
        channels,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::{Arc, Weak};

    use tokio::sync::mpsc;

    use crate::libmpv::{MpvEventMsg, MpvValue};
    use crate::mpv_engine::{EngineEvent, PendingPromote, PlayTarget, SharedState};

    use super::handle_raw_message;

    fn entry_reply(entry_id: i64) -> MpvValue {
        let mut map = BTreeMap::new();
        map.insert("playlist_entry_id".to_owned(), MpvValue::Int(entry_id));
        MpvValue::Map(map)
    }

    #[test]
    fn append_reply_records_prefetch_and_matching_load_suppresses_auto_advance() {
        let shared = Arc::new(SharedState::new());
        let (tx, mut rx) = mpsc::unbounded_channel();
        let target = PlayTarget::HttpStream {
            url: "https://rr1---sn-a.googlevideo.com/videoplayback?itag=251&c=WEB_REMIX".to_owned(),
        };
        let req_id = 2001;
        shared
            .append_requests
            .lock()
            .unwrap()
            .insert(req_id, "ytm:next1234567".to_owned());
        shared.append_is_http.lock().unwrap().insert(req_id, true);
        shared
            .append_targets
            .lock()
            .unwrap()
            .insert(req_id, target.clone());

        handle_raw_message(
            MpvEventMsg::CommandReply {
                request_id: req_id,
                error: None,
                data: entry_reply(42),
            },
            &shared,
            &tx,
            &Weak::new(),
        );

        assert!(shared.queued.lock().unwrap().contains_key(&42));
        assert!(shared.prefetched_next.lock().unwrap().is_some());

        // Non-zero start seek refuses the fast path without leaving stale prefetch behind.
        let non_zero = shared.take_matching_prefetch("ytm:next1234567", &target, 12.0);
        assert!(non_zero.is_none());
        assert!(shared.prefetched_next.lock().unwrap().is_none());

        // Re-record and match from start == 0: removes entry from `queued` so `StartFile`
        // emitted for `playlist-next` will NOT emit `AdvancedToNext`.
        shared
            .append_requests
            .lock()
            .unwrap()
            .insert(2002, "ytm:next1234567".to_owned());
        shared.append_is_http.lock().unwrap().insert(2002, true);
        shared
            .append_targets
            .lock()
            .unwrap()
            .insert(2002, target.clone());
        handle_raw_message(
            MpvEventMsg::CommandReply {
                request_id: 2002,
                error: None,
                data: entry_reply(43),
            },
            &shared,
            &tx,
            &Weak::new(),
        );

        let matched = shared
            .take_matching_prefetch("ytm:next1234567", &target, 0.0)
            .expect("matching prefetch consumed");
        assert_eq!(matched.entry_id, 43);
        assert!(!shared.queued.lock().unwrap().contains_key(&43));

        handle_raw_message(
            MpvEventMsg::StartFile {
                playlist_entry_id: 43,
            },
            &shared,
            &tx,
            &Weak::new(),
        );
        assert!(rx.try_recv().is_err(), "explicit promotion must not emit AdvancedToNext");
    }

    #[test]
    fn natural_start_file_emits_advanced_and_clears_prefetch() {
        let shared = Arc::new(SharedState::new());
        let (tx, mut rx) = mpsc::unbounded_channel();
        let target = PlayTarget::HttpStream {
            url: "https://rr1---sn-a.googlevideo.com/videoplayback?itag=251&c=WEB_REMIX".to_owned(),
        };
        shared
            .append_requests
            .lock()
            .unwrap()
            .insert(2010, "ytm:auto1234567".to_owned());
        shared.append_is_http.lock().unwrap().insert(2010, true);
        shared
            .append_targets
            .lock()
            .unwrap()
            .insert(2010, target);
        handle_raw_message(
            MpvEventMsg::CommandReply {
                request_id: 2010,
                error: None,
                data: entry_reply(77),
            },
            &shared,
            &tx,
            &Weak::new(),
        );

        handle_raw_message(
            MpvEventMsg::StartFile {
                playlist_entry_id: 77,
            },
            &shared,
            &tx,
            &Weak::new(),
        );

        match rx.try_recv().expect("AdvancedToNext emitted") {
            EngineEvent::AdvancedToNext(key) => assert_eq!(key, "ytm:auto1234567"),
            other => panic!("unexpected event: {other:?}"),
        }
        assert!(shared.prefetched_next.lock().unwrap().is_none());
    }

    #[test]
    fn promote_reply_error_without_live_client_reports_playback_failed() {
        let shared = Arc::new(SharedState::new());
        let (tx, mut rx) = mpsc::unbounded_channel();
        *shared.pending_promote.lock().unwrap() = Some(PendingPromote {
            request_id: 2020,
            runtime_key: "ytm:fail1234567".to_owned(),
            target: PlayTarget::HttpStream {
                url: "https://rr1---sn-a.googlevideo.com/videoplayback?itag=251".to_owned(),
            },
            paused: false,
        });

        handle_raw_message(
            MpvEventMsg::CommandReply {
                request_id: 2020,
                error: Some("command failed".to_owned()),
                data: MpvValue::None,
            },
            &shared,
            &tx,
            &Weak::new(),
        );

        match rx.try_recv().expect("PlaybackFailed emitted") {
            EngineEvent::PlaybackFailed { path, reason } => {
                assert_eq!(path, "ytm:fail1234567");
                assert_eq!(reason, "command failed");
            }
            other => panic!("unexpected event: {other:?}"),
        }
        assert!(shared.pending_promote.lock().unwrap().is_none());
    }
}
