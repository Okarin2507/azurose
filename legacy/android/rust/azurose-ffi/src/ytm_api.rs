//! YouTube Music: records shared with Kotlin and the pure parsers behind its Innertube client.
//!
//! Kotlin sends every HTTP request (and runs the signature solver in a JavaScript sandbox);
//! Rust parses the JSON answers and picks streams, so the desktop and Android builds share one
//! implementation of the fragile parts.

use azurose_core::LyricsLoader;
use azurose_core::ytm::auth::{self, ParsedCookies};
use azurose_core::ytm::decipher::{self, SignatureCipher};
use azurose_core::ytm::music_video;
use azurose_core::ytm::parse;
use azurose_core::ytm::player::{self, AudioChoice, Playability, VideoChoice};
use azurose_core::ytm::{
    YtmAlbumCard, YtmArtistCard, YtmParsedUrl, YtmPlaylistCard, YtmQuality, YtmSearchFilter,
    YtmShelfItem, YtmTrack, is_valid_video_id,
};
use serde_json::Value;

use crate::lyrics_api::LyricsInfo;

/// `music.youtube.com`, the origin every signed-in request (and its SAPISIDHASH) is bound to.
const MUSIC_ORIGIN: &str = "https://music.youtube.com";

/// Failures of the YouTube Music helpers. Flat: Kotlin sees the message only, and messages never
/// carry cookie names or values.
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum YtmFfiError {
    #[error("malformed YouTube Music response")]
    Malformed,
    #[error("{0}")]
    Cookies(String),
    #[error("{0}")]
    Solver(String),
}

fn json(raw: &str) -> Result<Value, YtmFfiError> {
    serde_json::from_str(raw).map_err(|_| YtmFfiError::Malformed)
}

/// Settings key (`low` / `normal` / `high`) to quality; anything else is High.
pub(crate) fn quality_from_key(key: &str) -> YtmQuality {
    match key {
        "low" => YtmQuality::Low,
        "normal" => YtmQuality::Normal,
        _ => YtmQuality::High,
    }
}

/// A YouTube Music track as shown in lists and queued for playback.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YtmTrackInfo {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: f64,
    pub artwork_url: Option<String>,
    pub artist_browse_id: Option<String>,
    pub album_browse_id: Option<String>,
    pub playlist_id: Option<String>,
}

impl From<&YtmTrack> for YtmTrackInfo {
    fn from(t: &YtmTrack) -> Self {
        Self {
            video_id: t.video_id.clone(),
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            duration_secs: t.duration,
            artwork_url: t.artwork_url.clone(),
            artist_browse_id: t.artist_browse_id.clone(),
            album_browse_id: t.album_browse_id.clone(),
            playlist_id: t.playlist_id.clone(),
        }
    }
}

impl YtmTrackInfo {
    /// The core track, or `None` for an invalid video id (never trust ids coming back over FFI).
    pub(crate) fn to_core(&self) -> Option<YtmTrack> {
        is_valid_video_id(&self.video_id).then(|| {
            YtmTrack::new(
                self.video_id.clone(),
                self.title.clone(),
                self.artist.clone(),
                self.album.clone(),
                self.duration_secs,
                self.artwork_url.clone(),
                self.artist_browse_id.clone(),
                self.album_browse_id.clone(),
                self.playlist_id.clone(),
            )
        })
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YtmAlbumCardInfo {
    pub browse_id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<String>,
    pub artwork_url: Option<String>,
}

impl From<&YtmAlbumCard> for YtmAlbumCardInfo {
    fn from(c: &YtmAlbumCard) -> Self {
        Self {
            browse_id: c.browse_id.clone(),
            title: c.title.clone(),
            artist: c.artist.clone(),
            year: c.year.clone(),
            artwork_url: c.artwork_url.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YtmArtistCardInfo {
    pub browse_id: String,
    pub name: String,
    pub subtitle: String,
    pub artwork_url: Option<String>,
}

impl From<&YtmArtistCard> for YtmArtistCardInfo {
    fn from(c: &YtmArtistCard) -> Self {
        Self {
            browse_id: c.browse_id.clone(),
            name: c.name.clone(),
            subtitle: c.subtitle.clone(),
            artwork_url: c.artwork_url.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YtmPlaylistCardInfo {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub artwork_url: Option<String>,
}

impl From<&YtmPlaylistCard> for YtmPlaylistCardInfo {
    fn from(c: &YtmPlaylistCard) -> Self {
        Self {
            browse_id: c.browse_id.clone(),
            title: c.title.clone(),
            subtitle: c.subtitle.clone(),
            artwork_url: c.artwork_url.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum YtmShelfItemInfo {
    Track { track: YtmTrackInfo },
    Album { album: YtmAlbumCardInfo },
    Artist { artist: YtmArtistCardInfo },
    Playlist { playlist: YtmPlaylistCardInfo },
}

impl From<&YtmShelfItem> for YtmShelfItemInfo {
    fn from(i: &YtmShelfItem) -> Self {
        match i {
            YtmShelfItem::Track(t) => Self::Track { track: t.into() },
            YtmShelfItem::Album(a) => Self::Album { album: a.into() },
            YtmShelfItem::Artist(a) => Self::Artist { artist: a.into() },
            YtmShelfItem::Playlist(p) => Self::Playlist { playlist: p.into() },
        }
    }
}

fn tracks(list: &[YtmTrack]) -> Vec<YtmTrackInfo> {
    list.iter().map(Into::into).collect()
}

// ---------------------------------------------------------------------------------------------
// Browse / search / lists
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YtmShelfInfo {
    pub title: String,
    pub items: Vec<YtmShelfItemInfo>,
}

/// Home or Explore feed page.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YtmFeedInfo {
    pub shelves: Vec<YtmShelfInfo>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum YtmSearchFilterInfo {
    Songs,
    Albums,
    Artists,
    Playlists,
}

impl From<YtmSearchFilterInfo> for YtmSearchFilter {
    fn from(f: YtmSearchFilterInfo) -> Self {
        match f {
            YtmSearchFilterInfo::Songs => Self::Songs,
            YtmSearchFilterInfo::Albums => Self::Albums,
            YtmSearchFilterInfo::Artists => Self::Artists,
            YtmSearchFilterInfo::Playlists => Self::Playlists,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YtmSearchResultsInfo {
    pub tracks: Vec<YtmTrackInfo>,
    pub albums: Vec<YtmAlbumCardInfo>,
    pub artists: Vec<YtmArtistCardInfo>,
    pub playlists: Vec<YtmPlaylistCardInfo>,
    pub continuation: Option<String>,
}

/// An album or playlist page (or one continuation page of it: then only `tracks` and
/// `continuation` are meaningful).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YtmCollectionInfo {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub description: String,
    pub artwork_url: Option<String>,
    pub is_album: bool,
    pub artist_browse_id: Option<String>,
    pub tracks: Vec<YtmTrackInfo>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YtmArtistInfo {
    pub browse_id: String,
    pub name: String,
    pub description: String,
    pub subscribers: Option<String>,
    pub artwork_url: Option<String>,
    pub top_songs: Vec<YtmTrackInfo>,
    pub albums: Vec<YtmAlbumCardInfo>,
    pub singles: Vec<YtmAlbumCardInfo>,
}

/// `next` answer: the radio / up-next tracks and the lyrics tab's browse id.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YtmRadioInfo {
    pub tracks: Vec<YtmTrackInfo>,
    pub lyrics_browse_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YtmTrackPageInfo {
    pub tracks: Vec<YtmTrackInfo>,
    pub continuation: Option<String>,
}

/// A pasted YouTube / YouTube Music link.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum YtmUrlInfo {
    Video {
        video_id: String,
        list_id: Option<String>,
    },
    Playlist {
        list_id: String,
    },
}

#[uniffi::export]
pub fn ytm_parse_feed(json_text: String) -> Result<YtmFeedInfo, YtmFfiError> {
    let feed = parse::parse_home_or_explore_feed(&json(&json_text)?);
    Ok(YtmFeedInfo {
        shelves: feed
            .shelves
            .iter()
            .map(|s| YtmShelfInfo {
                title: s.title.clone(),
                items: s.items.iter().map(Into::into).collect(),
            })
            .collect(),
        continuation: feed.continuation,
    })
}

#[uniffi::export]
pub fn ytm_parse_search(
    json_text: String,
    filter: YtmSearchFilterInfo,
) -> Result<YtmSearchResultsInfo, YtmFfiError> {
    let r = parse::parse_search_response(&json(&json_text)?, filter.into());
    Ok(YtmSearchResultsInfo {
        tracks: tracks(&r.tracks),
        albums: r.albums.iter().map(Into::into).collect(),
        artists: r.artists.iter().map(Into::into).collect(),
        playlists: r.playlists.iter().map(Into::into).collect(),
        continuation: r.continuation,
    })
}

/// The `search` request's `params` for a filter.
#[uniffi::export]
pub fn ytm_search_params(filter: YtmSearchFilterInfo) -> String {
    YtmSearchFilter::from(filter).innertube_params().to_owned()
}

#[uniffi::export]
pub fn ytm_parse_collection(
    browse_id: String,
    json_text: String,
) -> Result<YtmCollectionInfo, YtmFfiError> {
    let (d, continuation) = parse::parse_collection_detail(&browse_id, &json(&json_text)?);
    Ok(YtmCollectionInfo {
        browse_id: d.browse_id,
        title: d.title,
        subtitle: d.subtitle,
        description: d.description,
        artwork_url: d.artwork_url,
        is_album: d.is_album,
        artist_browse_id: d.artist_browse_id,
        tracks: tracks(&d.tracks),
        continuation,
    })
}

/// `browse` id for an album / playlist id (`PL…` gains its `VL` prefix).
#[uniffi::export]
pub fn ytm_collection_browse_id(raw: String) -> String {
    parse::normalize_collection_browse_id(&raw)
}

#[uniffi::export]
pub fn ytm_parse_artist(
    browse_id: String,
    json_text: String,
) -> Result<YtmArtistInfo, YtmFfiError> {
    let a = parse::parse_artist_detail(&browse_id, &json(&json_text)?);
    Ok(YtmArtistInfo {
        browse_id: a.browse_id,
        name: a.name,
        description: a.description,
        subscribers: a.subscribers,
        artwork_url: a.artwork_url,
        top_songs: tracks(&a.top_songs),
        albums: a.albums.iter().map(Into::into).collect(),
        singles: a.singles.iter().map(Into::into).collect(),
    })
}

#[uniffi::export]
pub fn ytm_parse_next(json_text: String) -> Result<YtmRadioInfo, YtmFfiError> {
    let page = parse::parse_next_response(&json(&json_text)?);
    Ok(YtmRadioInfo {
        tracks: tracks(&page.tracks),
        lyrics_browse_id: page.lyrics_browse_id,
    })
}

#[uniffi::export]
pub fn ytm_parse_library_playlists(
    json_text: String,
) -> Result<Vec<YtmPlaylistCardInfo>, YtmFfiError> {
    Ok(parse::parse_library_playlists(&json(&json_text)?)
        .iter()
        .map(Into::into)
        .collect())
}

#[uniffi::export]
pub fn ytm_parse_liked_songs(json_text: String) -> Result<YtmTrackPageInfo, YtmFfiError> {
    let (list, continuation) = parse::parse_liked_songs_page(&json(&json_text)?);
    Ok(YtmTrackPageInfo {
        tracks: tracks(&list),
        continuation,
    })
}

/// Timed lyrics from an ANDROID_MUSIC `MPLYt…` browse answer, labelled as on desktop.
#[uniffi::export]
pub fn ytm_timed_lyrics_doc(json_text: String) -> Option<LyricsInfo> {
    let v = serde_json::from_str::<Value>(&json_text).ok()?;
    let t = parse::parse_timed_lyrics_response(&v)?;
    let label = match t.source.as_deref() {
        Some(s) if s.eq_ignore_ascii_case("musixmatch") => "YouTube Music \u{b7} Musixmatch",
        _ => "YouTube Music",
    };
    LyricsLoader::parse(&t.lrc, label).map(Into::into)
}

/// Plain lyrics from a WEB_REMIX `MPLYt…` browse answer.
#[uniffi::export]
pub fn ytm_plain_lyrics_doc(json_text: String) -> Option<LyricsInfo> {
    let v = serde_json::from_str::<Value>(&json_text).ok()?;
    let plain = parse::parse_lyrics_response(&v)?;
    LyricsLoader::parse(&plain, "YTM").map(Into::into)
}

/// Visitor id from a response (header first, then `responseContext.visitorData`).
#[uniffi::export]
pub fn ytm_visitor_id(json_text: String, header_visitor: Option<String>) -> Option<String> {
    let v = serde_json::from_str::<Value>(&json_text).unwrap_or(Value::Null);
    parse::extract_visitor_id(&v, header_visitor.as_deref())
}

/// Whether a signed-in request's HTTP 403 body means the cookies expired.
#[uniffi::export]
pub fn ytm_is_auth_expired(body: String) -> bool {
    parse::is_auth_expired_response(body.as_bytes())
}

#[uniffi::export]
pub fn ytm_is_valid_video_id(video_id: String) -> bool {
    is_valid_video_id(&video_id)
}

#[uniffi::export]
pub fn ytm_parse_url(raw: String) -> Option<YtmUrlInfo> {
    azurose_core::ytm::parse_ytm_url(&raw).map(|u| match u {
        YtmParsedUrl::Video { video_id, list_id } => YtmUrlInfo::Video { video_id, list_id },
        YtmParsedUrl::Playlist { list_id } => YtmUrlInfo::Playlist { list_id },
    })
}

// ---------------------------------------------------------------------------------------------
// Cookies
// ---------------------------------------------------------------------------------------------

/// Imported sign-in cookies. Kept opaque across UniFFI (no generated Kotlin `toString()` with
/// secret fields) and stored only in the app's no-backup directory.
#[derive(uniffi::Object)]
pub struct YtmCookiesInfo {
    /// Normalized `name=value; …` header for `music.youtube.com`.
    cookie_header: String,
    sapisid: String,
    cookie_count: u32,
    /// Earliest cookie expiry (unix seconds); `None` for session cookies / a pasted header.
    expires_at: Option<u64>,
}

impl std::fmt::Debug for YtmCookiesInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("YtmCookiesInfo")
            .field("cookie_count", &self.cookie_count)
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

impl From<ParsedCookies> for YtmCookiesInfo {
    fn from(p: ParsedCookies) -> Self {
        Self {
            cookie_count: u32::try_from(p.cookie_count).unwrap_or(u32::MAX),
            cookie_header: p.cookie_header,
            sapisid: p.sapisid,
            expires_at: p.expires_at,
        }
    }
}

#[uniffi::export]
impl YtmCookiesInfo {
    /// Parses a `cookies.txt` export or a pasted `Cookie:` header.
    #[uniffi::constructor]
    pub fn parse(raw: String) -> Result<Self, YtmFfiError> {
        auth::parse_cookies_auto(&raw)
            .map(Into::into)
            .map_err(|e| YtmFfiError::Cookies(e.to_string()))
    }

    pub fn cookie_header(&self) -> String {
        self.cookie_header.clone()
    }

    pub fn sapisid(&self) -> String {
        self.sapisid.clone()
    }

    pub fn cookie_count(&self) -> u32 {
        self.cookie_count
    }

    pub fn expires_at(&self) -> Option<u64> {
        self.expires_at
    }
}

/// `Authorization` header value (`SAPISIDHASH …`) for a signed-in `music.youtube.com` request.
#[uniffi::export]
pub fn ytm_authorization(sapisid: String, unix_secs: u64) -> String {
    auth::sapisidhash_authorization(&sapisid, MUSIC_ORIGIN, unix_secs)
}

// ---------------------------------------------------------------------------------------------
// Streams
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum YtmPlayabilityInfo {
    Ok,
    LoginRequired { reason: String },
    Unplayable { reason: String },
    BotCheck { reason: String },
    Live,
    Error { reason: String },
}

impl From<Playability> for YtmPlayabilityInfo {
    fn from(p: Playability) -> Self {
        match p {
            Playability::Ok => Self::Ok,
            Playability::LoginRequired(reason) => Self::LoginRequired { reason },
            Playability::Unplayable(reason) => Self::Unplayable { reason },
            Playability::BotCheck(reason) => Self::BotCheck { reason },
            Playability::Live => Self::Live,
            Playability::Error(reason) => Self::Error { reason },
        }
    }
}

/// A `signatureCipher` to solve: `s` empty when only the `n` param needs solving.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct YtmCipherInfo {
    pub url: String,
    pub s: String,
    pub sp: String,
}

impl From<SignatureCipher> for YtmCipherInfo {
    fn from(c: SignatureCipher) -> Self {
        Self {
            url: c.url,
            s: c.s,
            sp: c.sp,
        }
    }
}

impl From<YtmCipherInfo> for SignatureCipher {
    fn from(c: YtmCipherInfo) -> Self {
        Self {
            url: c.url,
            s: c.s,
            sp: c.sp,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YtmAudioChoiceInfo {
    pub itag: u32,
    pub mime: String,
    pub codec: String,
    pub abr_kbps: u32,
    pub sample_rate: u32,
    pub content_length: Option<u64>,
    /// Plain URL; `None` when `cipher` must be solved first.
    pub url: Option<String>,
    pub cipher: Option<YtmCipherInfo>,
    /// The effective URL carries an `n` throttle param (solve it, or expect throttling).
    pub needs_n: bool,
    pub expires_at_unix: Option<u64>,
    pub is_premium: bool,
}

impl From<AudioChoice> for YtmAudioChoiceInfo {
    fn from(a: AudioChoice) -> Self {
        Self {
            itag: a.itag,
            mime: a.mime,
            codec: a.codec,
            abr_kbps: a.abr_kbps,
            sample_rate: a.sample_rate,
            content_length: a.content_length,
            url: a.url,
            cipher: a.cipher.map(Into::into),
            needs_n: a.needs_n,
            expires_at_unix: a.expires_at_unix,
            is_premium: a.is_premium,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YtmPlayerInfo {
    pub playability: YtmPlayabilityInfo,
    pub duration_secs: Option<f64>,
    pub loudness_db: Option<f32>,
    pub offers_premium: bool,
    pub audio: Option<YtmAudioChoiceInfo>,
}

/// Picks the audio stream from a `/player` answer for the quality setting key.
#[uniffi::export]
pub fn ytm_analyze_player(
    json_text: String,
    video_id: String,
    quality: String,
    allow_cipher: bool,
) -> YtmPlayerInfo {
    let a = player::analyze_player_response(
        &json_text,
        &video_id,
        quality_from_key(&quality),
        allow_cipher,
    );
    YtmPlayerInfo {
        playability: a.playability.into(),
        duration_secs: a.duration_s,
        loudness_db: a.loudness_db,
        offers_premium: a.offers_premium,
        audio: a.audio.map(Into::into),
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YtmVideoChoiceInfo {
    pub itag: u32,
    pub mime: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub url: Option<String>,
    pub cipher: Option<YtmCipherInfo>,
    pub needs_n: bool,
    pub expires_at_unix: Option<u64>,
}

impl From<VideoChoice> for YtmVideoChoiceInfo {
    fn from(v: VideoChoice) -> Self {
        Self {
            itag: v.itag,
            mime: v.mime,
            width: v.width,
            height: v.height,
            fps: v.fps,
            url: v.url,
            cipher: v.cipher.map(Into::into),
            needs_n: v.needs_n,
            expires_at_unix: v.expires_at_unix,
        }
    }
}

/// The picture-only stream of a music video, at most `max_height` tall (H.264 first).
#[uniffi::export]
pub fn ytm_pick_video(
    json_text: String,
    max_height: u32,
    allow_cipher: bool,
) -> Option<YtmVideoChoiceInfo> {
    player::pick_video_stream(&json_text, max_height, allow_cipher).map(Into::into)
}

/// Unix time until which a resolved stream URL may be reused (expiry minus a safety margin).
#[uniffi::export]
pub fn ytm_stream_cache_until(url: String, now_unix: u64) -> u64 {
    player::parse_stream_expiry(&url, now_unix)
}

// ---------------------------------------------------------------------------------------------
// Signature solver (run by Kotlin in a JavaScript sandbox)
// ---------------------------------------------------------------------------------------------

/// Defines the solver library in a fresh isolate (evaluate once per isolate).
#[uniffi::export]
pub fn ytm_solver_bootstrap() -> String {
    decipher::solver_bootstrap()
}

/// Identity of a `base.js` revision.
#[uniffi::export]
pub fn ytm_solver_player_id(base_js: String) -> String {
    decipher::player_id(&base_js)
}

/// Installs `base.js`'s n/sig functions in the isolate; evaluates to `"ok"`.
#[uniffi::export]
pub fn ytm_solver_install_program(
    base_js: String,
    player_id: String,
) -> Result<String, YtmFfiError> {
    decipher::install_program(&base_js, &player_id).map_err(YtmFfiError::Solver)
}

/// Solves `cipher` with the installed player; evaluates to JSON, or [`ytm_solver_cache_miss`].
#[uniffi::export]
pub fn ytm_solver_program(player_id: String, cipher: YtmCipherInfo) -> Result<String, YtmFfiError> {
    let requests = SignatureCipher::from(cipher).solver_requests();
    decipher::fast_program(&player_id, &requests).map_err(YtmFfiError::Solver)
}

/// What [`ytm_solver_program`] evaluates to when the isolate lacks that player.
#[uniffi::export]
pub fn ytm_solver_cache_miss() -> String {
    decipher::CACHE_MISS.to_owned()
}

/// Whether a cipher has anything to solve (an `n` param or a signature).
#[uniffi::export]
pub fn ytm_cipher_needs_solving(cipher: YtmCipherInfo) -> bool {
    let c = SignatureCipher::from(cipher);
    c.has_signature() || c.needs_n()
}

/// The playable URL from the solver's output.
#[uniffi::export]
pub fn ytm_solver_apply(cipher: YtmCipherInfo, output: String) -> Result<String, YtmFfiError> {
    let responses = decipher::parse_responses(&output).map_err(YtmFfiError::Solver)?;
    let url = decipher::deciphered_url(&SignatureCipher::from(cipher), &responses)
        .map_err(YtmFfiError::Solver)?;
    player::validate_googlevideo_https_url(&url).map_err(YtmFfiError::Solver)
}

/// `base.js` URL (pinned to the `player_ias` build) from a watch page.
#[uniffi::export]
pub fn ytm_player_js_url(watch_html: String) -> Option<String> {
    decipher::extract_player_js_url(&watch_html)
}

/// `signatureTimestamp` to send with a deciphering `/player` request.
#[uniffi::export]
pub fn ytm_signature_timestamp(base_js: String) -> Option<u64> {
    decipher::extract_signature_timestamp(&base_js)
}

// ---------------------------------------------------------------------------------------------
// Music video
// ---------------------------------------------------------------------------------------------

/// `params` for a videos-only search (the official-music-video lookup).
#[uniffi::export]
pub fn ytm_video_search_params() -> String {
    music_video::VIDEO_SEARCH_PARAMS.to_owned()
}

/// The music-video counterpart of `video_id` named in its `next` answer.
#[uniffi::export]
pub fn ytm_video_counterpart(next_json: String, video_id: String) -> Option<String> {
    let v = serde_json::from_str::<Value>(&next_json).ok()?;
    music_video::find_counterpart_in_next(&v, &video_id).map(|m| m.video_id)
}

/// The official music video for `track` in a videos-only search answer.
#[uniffi::export]
pub fn ytm_pick_music_video(search_json: String, track: YtmTrackInfo) -> Option<String> {
    let v = serde_json::from_str::<Value>(&search_json).ok()?;
    let core = track.to_core()?;
    music_video::pick_omv_from_search(&v, &core).map(|m| m.video_id)
}
