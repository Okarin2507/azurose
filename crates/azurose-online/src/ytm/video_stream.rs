//! Music-video streams: a video-only adaptive format plus the best audio format, played
//! together by mpv (`audio-files-append`). H.264 (`avc1`) is preferred over VP9; AV1 is never
//! picked (software decoding is too heavy for the software render path).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use azurose_core::{YtmQuality, is_valid_video_id};
use serde_json::Value;
use tracing::debug;

use super::models::{YtmAuthContext, YtmError};
use super::player::{self, AudioChoice, VideoChoice};
use super::stream::{
    PlayerSession, PlayerTransport, PureRustResolver, parse_stream_expiry, plain_cipher,
    playability_error, shared_resolver, solve_n_best_effort, validate_googlevideo_https_url,
};

/// A resolved music video: separate video and audio stream URLs.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedVideoStream {
    pub video_id: String,
    pub video_url: String,
    pub audio_url: String,
    pub height: u32,
    /// Picture width when the source reports it (0 = unknown), for the display aspect.
    pub width: u32,
    pub vcodec: String,
    pub acodec: String,
    pub abr_kbps: i32,
    pub asr_hz: i32,
    pub duration_s: Option<f64>,
    pub auth_epoch: u64,
    /// The earlier expiry of the two URLs.
    pub expires_at: SystemTime,
}

/// Picks the video and audio formats from a `/player` response.
#[allow(dead_code)]
pub(crate) fn parse_direct_video_json(
    raw_json: &str,
    video_id: &str,
    max_height: u32,
    auth_epoch: u64,
    now: SystemTime,
) -> Option<ResolvedVideoStream> {
    let pair = player::parse_direct_video_json(raw_json, video_id, max_height, false)?;
    let video_url = pair.video.url.as_deref()?;
    let audio_url = pair.audio.url.as_deref()?;
    let video_url = validate_googlevideo_https_url(video_url).ok()?;
    let audio_url = validate_googlevideo_https_url(audio_url).ok()?;
    let expires_at = parse_stream_expiry(&video_url, now).min(parse_stream_expiry(&audio_url, now));
    Some(ResolvedVideoStream {
        video_id: video_id.to_owned(),
        video_url,
        audio_url,
        height: pair.video.height,
        width: pair.video.width,
        vcodec: pair.video.codec,
        acodec: pair.audio.codec,
        abr_kbps: i32::try_from(pair.audio.abr_kbps).unwrap_or(i32::MAX),
        asr_hz: i32::try_from(pair.audio.sample_rate).unwrap_or(i32::MAX),
        duration_s: pair.duration_s.or(pair.audio.duration_s),
        auth_epoch,
        expires_at,
    })
}

/// `yt-dlp -f` selector for a separate video + audio pair (H.264, then VP9; never AV1).
pub fn video_format_selector(max_height: u32) -> String {
    let audio = "ba[protocol=https][format_id!*=drc]";
    format!(
        "bv*[height<={max_height}][protocol=https][vcodec^=avc1]+{audio}/\
         bv*[height<={max_height}][protocol=https][vcodec^=vp]+{audio}"
    )
}

/// Reads `requested_formats` (video, then audio) from `yt-dlp -J` output.
#[allow(dead_code)]
pub(crate) fn parse_ytdlp_video_json(
    raw_json: &str,
    video_id: &str,
    auth_epoch: u64,
    now: SystemTime,
) -> Result<ResolvedVideoStream, YtmError> {
    let root: Value =
        serde_json::from_str(raw_json).map_err(|e| YtmError::Parse(format!("yt-dlp JSON: {e}")))?;
    let formats = root
        .get("requested_formats")
        .and_then(Value::as_array)
        .ok_or_else(|| YtmError::Parse("yt-dlp JSON has no requested_formats".to_owned()))?;
    let codec = |f: &Value, key: &str| {
        f.get(key)
            .and_then(Value::as_str)
            .filter(|c| *c != "none" && !c.is_empty())
            .map(str::to_owned)
    };
    let video = formats
        .iter()
        .find(|f| codec(f, "vcodec").is_some())
        .ok_or_else(|| YtmError::Parse("yt-dlp picked no video format".to_owned()))?;
    let audio = formats
        .iter()
        .find(|f| codec(f, "vcodec").is_none() && codec(f, "acodec").is_some())
        .ok_or_else(|| YtmError::Parse("yt-dlp picked no audio format".to_owned()))?;
    let vcodec = codec(video, "vcodec").unwrap_or_default();
    if player::codec_rank(&vcodec).is_none() {
        return Err(YtmError::Permanent(format!(
            "unsupported video codec {vcodec}"
        )));
    }
    let url_of = |f: &Value| {
        f.get("url")
            .and_then(Value::as_str)
            .ok_or_else(|| YtmError::Parse("yt-dlp format has no url".to_owned()))
            .and_then(validate_googlevideo_https_url)
    };
    let video_url = url_of(video)?;
    let audio_url = url_of(audio)?;
    let expires_at = parse_stream_expiry(&video_url, now).min(parse_stream_expiry(&audio_url, now));
    Ok(ResolvedVideoStream {
        video_id: video_id.to_owned(),
        video_url,
        audio_url,
        height: parse_num_u32(video.get("height")),
        width: parse_num_u32(video.get("width")),
        vcodec,
        acodec: codec(audio, "acodec").unwrap_or_else(|| "audio".to_owned()),
        abr_kbps: player::parse_num_f64(audio.get("abr")).map_or(0, |v| v.round() as i32),
        asr_hz: player::parse_num_i32(audio.get("asr")),
        duration_s: player::parse_num_f64(root.get("duration")),
        auth_epoch,
        expires_at,
    })
}

#[allow(dead_code)]
fn parse_num_u32(val: Option<&Value>) -> u32 {
    u32::try_from(player::parse_num_i32(val).max(0)).unwrap_or(0)
}

#[allow(clippy::too_many_arguments)]
fn build_video_stream(
    video_id: &str,
    video_url: String,
    audio_url: String,
    video: &VideoChoice,
    audio: &AudioChoice,
    duration_s: Option<f64>,
    auth_epoch: u64,
    now: SystemTime,
) -> ResolvedVideoStream {
    let expires_at = parse_stream_expiry(&video_url, now).min(parse_stream_expiry(&audio_url, now));
    ResolvedVideoStream {
        video_id: video_id.to_owned(),
        video_url,
        audio_url,
        height: video.height,
        width: video.width,
        vcodec: video.codec.clone(),
        acodec: audio.codec.clone(),
        abr_kbps: i32::try_from(audio.abr_kbps).unwrap_or(i32::MAX),
        asr_hz: i32::try_from(audio.sample_rate).unwrap_or(i32::MAX),
        duration_s: duration_s.or(audio.duration_s),
        auth_epoch,
        expires_at,
    }
}

fn solve_plain_choice_url(
    session: &PlayerSession,
    transport: &dyn PlayerTransport,
    video_id: &str,
    url: &str,
    needs_n: bool,
    cancel: &AtomicBool,
) -> Result<String, YtmError> {
    let url = validate_googlevideo_https_url(url)?;
    if needs_n {
        solve_n_best_effort(session, transport, video_id, &url, cancel)
    } else {
        Ok(url)
    }
}

fn solve_choice_urls(
    session: &PlayerSession,
    transport: &dyn PlayerTransport,
    video_id: &str,
    video: &VideoChoice,
    audio: &AudioChoice,
    allow_cipher: bool,
    cancel: &AtomicBool,
) -> Result<Option<(String, String)>, YtmError> {
    if !allow_cipher {
        let Some(video_url) = video.url.as_deref() else {
            return Ok(None);
        };
        let Some(audio_url) = audio.url.as_deref() else {
            return Ok(None);
        };
        let video_url = solve_plain_choice_url(
            session,
            transport,
            video_id,
            video_url,
            video.needs_n,
            cancel,
        )?;
        let audio_url = solve_plain_choice_url(
            session,
            transport,
            video_id,
            audio_url,
            audio.needs_n,
            cancel,
        )?;
        return Ok(Some((video_url, audio_url)));
    }

    let player = session.player(transport, video_id, cancel)?;
    let solve = |cipher: &super::decipher::SignatureCipher, cancel: &AtomicBool| {
        if cipher.has_signature() || cipher.needs_n() {
            session.solve_with_player(&player, cipher, cancel)
        } else {
            validate_googlevideo_https_url(&cipher.url)
        }
    };
    let video_url = if let Some(cipher) = video.cipher.as_ref() {
        solve(cipher, cancel)?
    } else if let Some(url) = video.url.as_deref() {
        let url = validate_googlevideo_https_url(url)?;
        if video.needs_n {
            session.solve_with_player(&player, &plain_cipher(&url), cancel)?
        } else {
            url
        }
    } else {
        return Ok(None);
    };
    let audio_url = if let Some(cipher) = audio.cipher.as_ref() {
        solve(cipher, cancel)?
    } else if let Some(url) = audio.url.as_deref() {
        let url = validate_googlevideo_https_url(url)?;
        if audio.needs_n {
            session.solve_with_player(&player, &plain_cipher(&url), cancel)?
        } else {
            url
        }
    } else {
        return Ok(None);
    };
    Ok(Some((video_url, audio_url)))
}

fn resolve_video_remix(
    resolver: &PureRustResolver,
    video_id: &str,
    max_height: u32,
    auth: &YtmAuthContext,
    cancel: &AtomicBool,
) -> Result<Option<ResolvedVideoStream>, YtmError> {
    let transport = resolver.transport();
    let session = resolver.session();
    let raw = {
        let player = session.player(transport, video_id, cancel)?;
        transport.web_remix_player(video_id, auth, player.sts, cancel)?
    };
    let analysis = player::analyze_player_response(&raw, video_id, YtmQuality::High, true);
    if let Some(err) = playability_error(&analysis.playability) {
        return Err(err);
    }
    let Some(pair) = player::parse_direct_video_json(&raw, video_id, max_height, true) else {
        return Ok(None);
    };
    let Some((video_url, audio_url)) = solve_choice_urls(
        session,
        transport,
        video_id,
        &pair.video,
        &pair.audio,
        true,
        cancel,
    )? else {
        return Ok(None);
    };
    Ok(Some(build_video_stream(
        video_id,
        video_url,
        audio_url,
        &pair.video,
        &pair.audio,
        pair.duration_s,
        auth.auth_epoch,
        SystemTime::now(),
    )))
}

fn resolve_video_visionos(
    resolver: &PureRustResolver,
    video_id: &str,
    max_height: u32,
    auth_epoch: u64,
    cancel: &AtomicBool,
) -> Result<Option<ResolvedVideoStream>, YtmError> {
    let transport = resolver.transport();
    let session = resolver.session();
    let raw = transport.visionos_player(video_id, cancel)?;
    let analysis = player::analyze_player_response(&raw, video_id, YtmQuality::High, false);
    resolver.note_visionos_playability(&analysis.playability);
    if let Some(err) = playability_error(&analysis.playability) {
        return Err(err);
    }
    let Some(pair) = player::parse_direct_video_json(&raw, video_id, max_height, false) else {
        return Ok(None);
    };
    let Some((video_url, audio_url)) = solve_choice_urls(
        session,
        transport,
        video_id,
        &pair.video,
        &pair.audio,
        false,
        cancel,
    )? else {
        return Ok(None);
    };
    Ok(Some(build_video_stream(
        video_id,
        video_url,
        audio_url,
        &pair.video,
        &pair.audio,
        pair.duration_s,
        auth_epoch,
        SystemTime::now(),
    )))
}

impl PureRustResolver {
    pub(crate) fn resolve_video(
        &self,
        video_id: &str,
        max_height: u32,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<ResolvedVideoStream, YtmError> {
        self.resolve_video_with(video_id, max_height, auth, cancel, false)
    }

    pub(crate) fn resolve_video_fallback(
        &self,
        video_id: &str,
        max_height: u32,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
    ) -> Result<ResolvedVideoStream, YtmError> {
        self.resolve_video_with(video_id, max_height, auth, cancel, true)
    }

    fn resolve_video_with(
        &self,
        video_id: &str,
        max_height: u32,
        auth: Option<&YtmAuthContext>,
        cancel: &AtomicBool,
        prefer_signed_in: bool,
    ) -> Result<ResolvedVideoStream, YtmError> {
        if !is_valid_video_id(video_id) {
            return Err(YtmError::InvalidVideoId);
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(YtmError::Cancelled);
        }
        let auth_epoch = auth.map_or(0, |a| a.auth_epoch);
        let prefer_signed_in =
            prefer_signed_in || (auth.is_some() && self.visionos_recently_bot_blocked());
        let mut failure: Option<YtmError> = None;

        if prefer_signed_in && let Some(auth) = auth {
            match resolve_video_remix(self, video_id, max_height, auth, cancel) {
                Ok(Some(stream)) => {
                    debug!(
                        video_id,
                        height = stream.height,
                        vcodec = %stream.vcodec,
                        "Resolved YTM music video via signed-in WEB_REMIX fallback"
                    );
                    return Ok(stream);
                }
                Ok(None) => {}
                Err(YtmError::Cancelled) => return Err(YtmError::Cancelled),
                Err(YtmError::AuthExpired) => return Err(YtmError::AuthExpired),
                Err(err) => failure = Some(err),
            }
        }

        match resolve_video_visionos(self, video_id, max_height, auth_epoch, cancel) {
            Ok(Some(stream)) => {
                debug!(
                    video_id,
                    height = stream.height,
                    vcodec = %stream.vcodec,
                    "Resolved YTM music video via VISIONOS player"
                );
                return Ok(stream);
            }
            Ok(None) => {}
            Err(YtmError::Cancelled) => return Err(YtmError::Cancelled),
            Err(err) => {
                if failure.is_none()
                    || failure.as_ref().is_some_and(YtmError::is_offline) && !err.is_offline()
                {
                    failure = Some(err);
                }
            }
        }

        if !prefer_signed_in && let Some(auth) = auth {
            match resolve_video_remix(self, video_id, max_height, auth, cancel) {
                Ok(Some(stream)) => {
                    debug!(
                        video_id,
                        height = stream.height,
                        vcodec = %stream.vcodec,
                        "Resolved YTM music video via WEB_REMIX player"
                    );
                    return Ok(stream);
                }
                Ok(None) => {}
                Err(YtmError::Cancelled) => return Err(YtmError::Cancelled),
                Err(YtmError::AuthExpired) => return Err(YtmError::AuthExpired),
                Err(err) => {
                    if failure.is_none()
                        || failure.as_ref().is_some_and(YtmError::is_offline) && !err.is_offline()
                    {
                        failure = Some(err);
                    }
                }
            }
        }

        Err(failure.unwrap_or_else(|| {
            YtmError::Permanent("No music video stream is available".to_owned())
        }))
    }
}

/// Resolves the streams of a music video at most `max_height` tall: anonymous VISIONOS first,
/// signed-in WEB_REMIX with cipher solving as fallback. Blocking; call off the UI thread.
pub fn resolve_music_video(
    video_id: &str,
    max_height: u32,
    auth: Option<&YtmAuthContext>,
    cancel: &AtomicBool,
) -> Result<ResolvedVideoStream, YtmError> {
    shared_resolver().resolve_video(video_id, max_height, auth, cancel)
}

/// Retry path after a music-video stream fails playback or truncates early: tries signed-in
/// WEB_REMIX ahead of anonymous VISIONOS so a rejected anonymous URL is not re-issued.
pub fn resolve_music_video_fallback(
    video_id: &str,
    max_height: u32,
    auth: Option<&YtmAuthContext>,
    cancel: &AtomicBool,
) -> Result<ResolvedVideoStream, YtmError> {
    shared_resolver().resolve_video_fallback(video_id, max_height, auth, cancel)
}

#[path = "video_stream_tests.rs"]
#[cfg(test)]
mod tests;
