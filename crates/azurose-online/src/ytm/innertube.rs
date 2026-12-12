use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use azurose_core::{is_valid_video_id, split_artists};
use serde_json::{Value, json};

use crate::artwork_lookup::normalize::{
    collapse_spaces, resolve_redirect_url, validate_ytm_download_url,
};
use crate::innertube_http::{
    InnertubeAuthHeaders, InnertubeHttpError, build_innertube_agent, current_client_version,
    post_innertube_request,
};

use super::models::{
    YtmAlbumCard, YtmArtistCard, YtmArtistDetail, YtmAuthContext, YtmCollectionDetail, YtmError,
    YtmHomeFeed, YtmPlaylistCard, YtmRadioPage, YtmSearchFilter, YtmSearchResults, YtmShelf,
    YtmShelfItem,
};
use super::shared::YtmTrack;

const YTM_HOST: &str = "music.youtube.com";
const MAX_PLAYLIST_PAGES: usize = 6;
const MAX_PLAYLIST_TRACKS: usize = 300;
const MAX_SEARCH_ITEMS: usize = 50;
const MAX_TIMED_LYRICS_BYTES: u64 = 4 * 1024 * 1024;
const ANDROID_MUSIC_VERSION: &str = "7.27.52";
const ANDROID_MUSIC_UA: &str = "com.google.android.apps.youtube.music/7.27.52 (Linux; U; Android 11) gzip";
const MAX_ART_DOWNLOAD_BYTES: u64 = 4 * 1024 * 1024;

static SHARED_CLIENT: OnceLock<InnertubeClient> = OnceLock::new();
static YTM_ART_AGENT: OnceLock<ureq::Agent> = OnceLock::new();

/// Timed lyrics as LRC text plus the provider label (e.g. "Musixmatch").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmTimedLyrics {
    pub lrc: String,
    pub source: Option<String>,
}

/// Result of a per-track lyrics lookup; `plain` is only filled when `timed` is absent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct YtmLyricsResult {
    pub timed: Option<YtmTimedLyrics>,
    pub plain: Option<String>,
}

pub struct InnertubeClient {
    agent: ureq::Agent,
    visitor_id: Mutex<Option<String>>,
}

impl Default for InnertubeClient {
    fn default() -> Self {
        Self::new()
    }
}

impl InnertubeClient {
    pub fn shared() -> &'static InnertubeClient {
        SHARED_CLIENT.get_or_init(Self::new)
    }

    pub fn new() -> Self {
        Self {
            agent: build_innertube_agent(),
            visitor_id: Mutex::new(None),
        }
    }

    pub fn search(
        &self,
        query: &str,
        filter: YtmSearchFilter,
        auth: Option<&YtmAuthContext>,
    ) -> Result<YtmSearchResults, YtmError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(YtmSearchResults::default());
        }
        let body = self.post_remix(
            "search",
            json!({
                "query": trimmed,
                "params": filter.innertube_params(),
            }),
            auth,
        )?;
        Ok(parse_search_response(&body, filter))
    }

    pub fn search_continuation(
        &self,
        continuation: &str,
        filter: YtmSearchFilter,
        auth: Option<&YtmAuthContext>,
    ) -> Result<YtmSearchResults, YtmError> {
        let token = continuation.trim();
        if token.is_empty() {
            return Ok(YtmSearchResults::default());
        }
        let body = self.post_remix("search", json!({ "continuation": token }), auth)?;
        Ok(parse_search_response(&body, filter))
    }

    pub fn fetch_watch_track(
        &self,
        video_id: &str,
        auth: Option<&YtmAuthContext>,
    ) -> Result<YtmTrack, YtmError> {
        if !is_valid_video_id(video_id) {
            return Err(YtmError::InvalidVideoId);
        }
        let page = self.fetch_radio_next(video_id, None, auth)?;
        page.tracks
            .into_iter()
            .find(|t| t.video_id == video_id)
            .ok_or_else(|| {
                YtmError::Permanent("Track is unavailable or not playable as audio".to_owned())
            })
    }


    pub fn fetch_collection_page(
        &self,
        browse_id: &str,
        continuation: Option<&str>,
        auth: Option<&YtmAuthContext>,
    ) -> Result<YtmCollectionDetail, YtmError> {
        let bid = normalize_collection_browse_id(browse_id);
        if let Some(token) = continuation.map(str::trim).filter(|s| !s.is_empty()) {
            let body = self.post_remix("browse", json!({ "continuation": token }), auth)?;
            let (mut detail, cont) = parse_collection_detail(&bid, &body);
            detail.continuation = cont;
            return Ok(detail);
        }
        let body = self.post_remix("browse", json!({ "browseId": bid }), auth)?;
        let (mut detail, cont) = parse_collection_detail(&bid, &body);
        if detail.tracks.is_empty() {
            return Err(YtmError::Permanent(
                "Playlist is empty, private, or has no playable songs".to_owned(),
            ));
        }
        detail.continuation = cont;
        Ok(detail)
    }

    pub fn fetch_liked_songs_page(
        &self,
        continuation: Option<&str>,
        auth: &YtmAuthContext,
    ) -> Result<(Vec<YtmTrack>, Option<String>), YtmError> {
        let extra = match continuation.map(str::trim).filter(|s| !s.is_empty()) {
            Some(token) => json!({ "continuation": token }),
            None => json!({ "browseId": "FEmusic_liked_videos" }),
        };
        let body = self.post_remix("browse", extra, Some(auth))?;
        let (detail, cont) = parse_collection_detail("FEmusic_liked_videos", &body);
        Ok((detail.tracks, cont))
    }


    pub fn fetch_library_playlists(
        &self,
        auth: &YtmAuthContext,
    ) -> Result<Vec<YtmPlaylistCard>, YtmError> {
        let body = self.post_remix(
            "browse",
            json!({ "browseId": "FEmusic_library_landing" }),
            Some(auth),
        )?;
        let mut items = Vec::new();
        parse_shelf_items(&body, &mut items);
        let mut seen = HashSet::new();
        let mut playlists = Vec::new();
        for item in items {
            if let YtmShelfItem::Playlist(pl) = item
                && seen.insert(pl.browse_id.clone())
            {
                playlists.push(pl);
            }
        }
        Ok(playlists)
    }

    pub fn set_like_status(
        &self,
        video_id: &str,
        liked: bool,
        auth: &YtmAuthContext,
    ) -> Result<(), YtmError> {
        if !is_valid_video_id(video_id) {
            return Err(YtmError::InvalidVideoId);
        }
        let endpoint = if liked { "like/like" } else { "like/removelike" };
        self.post_remix(
            endpoint,
            json!({
                "target": { "videoId": video_id }
            }),
            Some(auth),
        )?;
        Ok(())
    }

    pub fn fetch_home(
        &self,
        continuation: Option<&str>,
        auth: Option<&YtmAuthContext>,
    ) -> Result<YtmHomeFeed, YtmError> {
        let extra = match continuation.filter(|c| !c.trim().is_empty()) {
            Some(token) => json!({ "continuation": token }),
            None => json!({ "browseId": "FEmusic_home" }),
        };
        let body = self.post_remix("browse", extra, auth)?;
        Ok(parse_home_or_explore_feed(&body))
    }

    pub fn fetch_explore(
        &self,
        continuation: Option<&str>,
        auth: Option<&YtmAuthContext>,
    ) -> Result<YtmHomeFeed, YtmError> {
        let extra = match continuation.filter(|c| !c.trim().is_empty()) {
            Some(token) => json!({ "continuation": token }),
            None => json!({ "browseId": "FEmusic_explore" }),
        };
        let body = self.post_remix("browse", extra, auth)?;
        Ok(parse_home_or_explore_feed(&body))
    }

    pub fn fetch_artist(
        &self,
        browse_id: &str,
        auth: Option<&YtmAuthContext>,
    ) -> Result<YtmArtistDetail, YtmError> {
        let trimmed = browse_id.trim();
        if !trimmed.starts_with("UC") {
            return Err(YtmError::Permanent("Invalid YouTube artist browse id".to_owned()));
        }
        let body = self.post_remix("browse", json!({ "browseId": trimmed }), auth)?;
        Ok(parse_artist_detail(trimmed, &body))
    }

    pub fn fetch_lyrics(
        &self,
        lyrics_browse_id: &str,
        auth: Option<&YtmAuthContext>,
    ) -> Result<Option<String>, YtmError> {
        let trimmed = lyrics_browse_id.trim();
        if !trimmed.starts_with("MPLYt") {
            return Ok(None);
        }
        let body = self.post_remix("browse", json!({ "browseId": trimmed }), auth)?;
        Ok(parse_lyrics_response(&body))
    }


    /// Timed lyrics (ANDROID_MUSIC client, no cookies) for a `MPLYt…` browse id.
    pub fn fetch_timed_lyrics(
        &self,
        lyrics_browse_id: &str,
    ) -> Result<Option<YtmTimedLyrics>, YtmError> {
        let trimmed = lyrics_browse_id.trim();
        if !trimmed.starts_with("MPLYt") {
            return Ok(None);
        }
        let payload = serde_json::to_vec(&json!({
            "browseId": trimmed,
            "context": {"client": {
                "clientName": "ANDROID_MUSIC",
                "clientVersion": ANDROID_MUSIC_VERSION,
                "androidSdkVersion": 30,
                "hl": "en"
            }}
        }))
        .map_err(|_| YtmError::Transient("timed lyrics request failed".into()))?;
        let url = format!("https://{YTM_HOST}/youtubei/v1/browse?prettyPrint=false");
        let mut resp = self
            .agent
            .post(&url)
            .header("Content-Type", "application/json")
            .header("User-Agent", ANDROID_MUSIC_UA)
            .send(&payload)
            .map_err(|_| YtmError::Transient("timed lyrics request failed".into()))?;
        if resp.status().as_u16() != 200 {
            return Err(YtmError::Transient("timed lyrics request failed".into()));
        }
        let bytes = resp
            .body_mut()
            .with_config()
            .limit(MAX_TIMED_LYRICS_BYTES)
            .read_to_vec()
            .map_err(|_| YtmError::Transient("timed lyrics request failed".into()))?;
        let body: Value = serde_json::from_slice(&bytes).map_err(|_| YtmError::Transient("timed lyrics request failed".into()))?;
        Ok(parse_timed_lyrics_response(&body))
    }

    /// One `/next` lookup per track: timed lyrics first; plain WEB_REMIX lyrics only when no
    /// timed data exists.
    pub fn fetch_lyrics_bundle_for_video(
        &self,
        video_id: &str,
        auth: Option<&YtmAuthContext>,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> YtmLyricsResult {
        use std::sync::atomic::Ordering;
        let mut out = YtmLyricsResult::default();
        let Some(lyrics_id) = self
            .fetch_radio_next(video_id, None, auth)
            .ok()
            .and_then(|p| p.lyrics_browse_id)
        else {
            return out;
        };
        if cancel.load(Ordering::Acquire) {
            return out;
        }
        out.timed = self.fetch_timed_lyrics(&lyrics_id).ok().flatten();
        if out.timed.is_none() && !cancel.load(Ordering::Acquire) {
            out.plain = self.fetch_lyrics(&lyrics_id, auth).ok().flatten();
        }
        out
    }

    pub fn fetch_playlist_tracks(
        &self,
        list_id: &str,
        auth: Option<&YtmAuthContext>,
    ) -> Result<YtmCollectionDetail, YtmError> {
        let browse_id = normalize_collection_browse_id(list_id);
        let first = self.post_remix("browse", json!({ "browseId": browse_id }), auth)?;
        let (mut detail, mut next_cont) = parse_collection_detail(&browse_id, &first);

        let mut pages = 0usize;
        let mut seen_conts = HashSet::new();
        while let Some(token) = next_cont
            && pages < MAX_PLAYLIST_PAGES
            && detail.tracks.len() < MAX_PLAYLIST_TRACKS
            && seen_conts.insert(token.clone())
        {
            pages += 1;
            let Ok(page) = self.post_remix(
                "browse",
                json!({ "continuation": token }),
                auth,
            ) else {
                break;
            };
            let (more, cont) = parse_collection_detail(&browse_id, &page);
            for t in more.tracks {
                if detail.tracks.len() >= MAX_PLAYLIST_TRACKS {
                    break;
                }
                detail.tracks.push(t);
            }
            next_cont = cont;
        }
        detail.continuation = None;

        if detail.tracks.is_empty() {
            return Err(YtmError::Permanent(
                "Playlist is empty, private, or has no playable songs".to_owned(),
            ));
        }
        Ok(detail)
    }

    pub fn fetch_radio_next(
        &self,
        video_id: &str,
        playlist_id: Option<&str>,
        auth: Option<&YtmAuthContext>,
    ) -> Result<YtmRadioPage, YtmError> {
        if !is_valid_video_id(video_id) {
            return Err(YtmError::InvalidVideoId);
        }
        let pid = playlist_id
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("RDAMVM{video_id}"));
        let body = self.post_remix(
            "next",
            json!({
                "videoId": video_id,
                "playlistId": pid,
                "isAudioOnly": true,
            }),
            auth,
        )?;
        Ok(parse_next_response(&body))
    }

    pub(crate) fn post_remix(
        &self,
        endpoint: &str,
        extra: Value,
        auth: Option<&YtmAuthContext>,
    ) -> Result<Value, YtmError> {
        let visitor = self.visitor_id.lock().ok().and_then(|g| g.clone());
        let ver = current_client_version(1);
        let origin_str = format!("https://{YTM_HOST}");
        let auth_header = auth.and_then(|a| {
            a.sapisid
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(|sap| super::auth::sapisidhash_header_now(sap, &origin_str))
        });
        let headers = auth
            .filter(|a| a.cookie_header.is_some() || auth_header.is_some())
            .map(|a| InnertubeAuthHeaders {
                cookie: a.cookie_header.as_deref(),
                authorization: auth_header.as_deref(),
                origin: Some(origin_str.as_str()),
                auth_user: a.auth_user.as_deref().or(Some("0")),
            });
        let resp = post_innertube_request(
            &self.agent,
            YTM_HOST,
            endpoint,
            "WEB_REMIX",
            &ver,
            visitor.as_deref(),
            headers.as_ref(),
            extra,
        )
        .map_err(map_http_error)?;
        if let Some(v) = resp.visitor_id
            && let Ok(mut guard) = self.visitor_id.lock()
        {
            *guard = Some(v);
        }
        Ok(resp.body)
    }
}

fn map_http_error(err: InnertubeHttpError) -> YtmError {
    match err {
        InnertubeHttpError::AuthExpired => YtmError::AuthExpired,
        InnertubeHttpError::NotFoundOrPrivate => {
            YtmError::Permanent("Content not found or private".to_owned())
        }
        InnertubeHttpError::RateLimited => {
            YtmError::Transient("YouTube Music rate limit exceeded (HTTP 429)".to_owned())
        }
        InnertubeHttpError::Network => YtmError::Offline("YouTube Music unreachable".to_owned()),
        InnertubeHttpError::Parse => YtmError::Parse("Malformed Innertube JSON".to_owned()),
    }
}

pub fn download_ytm_artwork_bytes(raw_url: &str) -> Result<Vec<u8>, YtmError> {
    let mut current = validate_ytm_download_url(raw_url).ok_or(YtmError::InvalidUrl)?;
    let agent = YTM_ART_AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(10)))
            .https_only(true)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .build()
            .new_agent()
    });
    for _ in 0..=2 {
        let mut resp = agent
            .get(&current)
            .call()
            .map_err(|_| YtmError::Offline("Artwork CDN unreachable".to_owned()))?;
        let status = resp.status().as_u16();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            let loc = resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or(YtmError::InvalidUrl)?;
            current = resolve_redirect_url(&current, loc)
                .and_then(|u| validate_ytm_download_url(&u))
                .ok_or(YtmError::InvalidUrl)?;
            continue;
        }
        if status != 200 {
            return Err(YtmError::Transient(format!("Artwork HTTP {status}")));
        }
        return resp
            .body_mut()
            .with_config()
            .limit(MAX_ART_DOWNLOAD_BYTES)
            .read_to_vec()
            .map_err(|_| YtmError::Transient("Failed reading artwork body".to_owned()));
    }
    Err(YtmError::Transient("Too many artwork redirects".to_owned()))
}

pub fn search_tracks(query: &str) -> Result<Vec<YtmTrack>, YtmError> {
    Ok(InnertubeClient::shared()
        .search(query, YtmSearchFilter::Songs, None)?
        .tracks)
}

pub fn fetch_watch_track(video_id: &str) -> Result<YtmTrack, YtmError> {
    InnertubeClient::shared().fetch_watch_track(video_id, None)
}

pub fn fetch_playlist_tracks(list_id: &str) -> Result<Vec<YtmTrack>, YtmError> {
    Ok(InnertubeClient::shared()
        .fetch_playlist_tracks(list_id, None)?
        .tracks)
}

/// Validates `video_id` and returns the canonical YouTube Music watch URL.
pub fn ytm_watch_url(video_id: &str) -> Result<String, YtmError> {
    if !is_valid_video_id(video_id) {
        return Err(YtmError::InvalidVideoId);
    }
    Ok(format!("https://music.youtube.com/watch?v={video_id}"))
}

/// Launches the validated YouTube Music watch URL in the user's desktop browser via `xdg-open`.
pub fn open_ytm_watch_in_browser(video_id: &str) -> Result<(), YtmError> {
    let url = ytm_watch_url(video_id)?;
    let mut child = std::process::Command::new("xdg-open")
        .arg(&url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| YtmError::Permanent(format!("Failed to launch browser: {e}")))?;
    let _ = std::thread::Builder::new()
        .name("xdg-open-reap".to_owned())
        .spawn(move || {
            let _ = child.wait();
        });
    Ok(())
}

fn clean_text(s: &str) -> String {
    collapse_spaces(&s.replace('\u{00a0}', " "))
}

pub(crate) fn runs_text(val: &Value) -> String {
    if let Some(simple) = val.get("simpleText").and_then(Value::as_str) {
        return clean_text(simple);
    }
    let Some(runs) = val.get("runs").and_then(Value::as_array) else {
        return String::new();
    };
    let mut out = String::new();
    for r in runs {
        if let Some(t) = r.get("text").and_then(Value::as_str) {
            out.push_str(t);
        }
    }
    clean_text(&out)
}

fn clean_artist(raw: &str) -> String {
    let trimmed = collapse_spaces(raw);
    let stripped = trimmed
        .strip_suffix(" - Topic")
        .or_else(|| trimmed.strip_suffix("-Topic"))
        .unwrap_or(&trimmed);
    let parts = split_artists(stripped);
    if parts.is_empty() {
        stripped.trim().to_owned()
    } else {
        parts.join(", ")
    }
}

pub(crate) fn parse_mm_ss(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit() || b == b':') {
        return None;
    }
    let mut parts = trimmed.rsplit(':');
    let secs = parts.next()?.parse::<u64>().ok()?;
    let mins = parts.next()?.parse::<u64>().ok()?;
    let hours = match parts.next() {
        Some(h) => h.parse::<u64>().ok()?,
        None => 0,
    };
    if parts.next().is_some() || secs >= 60 || (hours > 0 && mins >= 60) {
        return None;
    }
    let total = hours * 3600 + mins * 60 + secs;
    (total > 0).then_some(total as f64)
}

pub(crate) fn extract_thumbnail_url(val: &Value) -> Option<String> {
    let thumbs = val
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .or_else(|| val.pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails"))
        .or_else(|| val.pointer("/thumbnail/musicThumbnailRenderer/thumbnails"))
        .or_else(|| val.pointer("/thumbnail/thumbnails"))
        .or_else(|| val.pointer("/croppedSquareThumbnailRenderer/thumbnail/thumbnails"))
        .and_then(Value::as_array)?;
    thumbs
        .iter()
        .filter_map(|t| {
            let url = t.get("url").and_then(Value::as_str)?;
            let valid = validate_ytm_download_url(url)?;
            let w = t.get("width").and_then(Value::as_u64).unwrap_or(0);
            Some((w, valid))
        })
        .max_by_key(|(w, _)| *w)
        .map(|(_, url)| url)
}

fn is_non_song_badge(item: &Value) -> bool {
    let badges = item
        .get("badges")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    for b in badges {
        let txt = b
            .pointer("/musicInlineBadgeRenderer/accessibilityData/accessibilityData/label")
            .or_else(|| b.pointer("/liveBadgeRenderer/label/runs/0/text"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        if txt.contains("live") || txt.contains("podcast") || txt.contains("episode") {
            return true;
        }
    }
    false
}

fn find_navigation_browse_id(val: &Value, prefix: &str) -> Option<String> {
    let mut found = None;
    fn walk(v: &Value, prefix: &str, out: &mut Option<String>) {
        if out.is_some() {
            return;
        }
        match v {
            Value::Object(map) => {
                if let Some(id) = v
                    .pointer("/browseEndpoint/browseId")
                    .and_then(Value::as_str)
                    && id.starts_with(prefix)
                {
                    *out = Some(id.to_owned());
                    return;
                }
                for child in map.values() {
                    walk(child, prefix, out);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, prefix, out);
                }
            }
            _ => {}
        }
    }
    walk(val, prefix, &mut found);
    found
}

fn extract_video_and_playlist_id(item: &Value) -> Option<(String, Option<String>)> {
    let watch_paths = [
        item.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint"),
        item.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint"),
        item.pointer("/navigationEndpoint/watchEndpoint"),
    ];
    for ep in watch_paths.into_iter().flatten() {
        if let Some(vid) = ep.get("videoId").and_then(Value::as_str).map(str::trim)
            && is_valid_video_id(vid)
        {
            let pid = ep
                .get("playlistId")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            return Some((vid.to_owned(), pid));
        }
    }
    if let Some(vid) = item
        .pointer("/playlistItemData/videoId")
        .and_then(Value::as_str)
        .map(str::trim)
        && is_valid_video_id(vid)
    {
        return Some((vid.to_owned(), None));
    }
    None
}

fn has_live_or_podcast_run(raw_col: &str) -> bool {
    let lc = raw_col.to_ascii_lowercase();
    lc.contains("watching") || lc == "podcast" || lc.contains("episode") || lc == "live"
}

pub(crate) fn parse_responsive_track(item: &Value, allow_zero_dur: bool) -> Option<YtmTrack> {
    if is_non_song_badge(item) {
        return None;
    }
    // Podcast items use a non-music pageType or MPED browseId; skip cleanly.
    if find_navigation_browse_id(item, "MPED").is_some()
        || find_navigation_browse_id(item, "MPSP").is_some()
    {
        return None;
    }
    let (video_id, playlist_id) = extract_video_and_playlist_id(item)?;
    let cols = item.get("flexColumns").and_then(Value::as_array)?;
    let col_text = |idx: usize| -> String {
        cols.get(idx)
            .and_then(|c| c.get("musicResponsiveListItemFlexColumnRenderer"))
            .and_then(|r| r.get("text"))
            .map(runs_text)
            .unwrap_or_default()
    };
    let title = col_text(0);
    if title.is_empty() {
        return None;
    }

    let mut artist = String::new();
    let mut album = String::new();
    let mut duration_s = None;
    for col in cols.iter().skip(1) {
        let Some(txt_val) = col
            .pointer("/musicResponsiveListItemFlexColumnRenderer/text")
        else {
            continue;
        };
        let raw = runs_text(txt_val);
        if raw.is_empty() {
            continue;
        }
        for seg in raw.split('•') {
            let s = seg.trim();
            if s.is_empty() {
                continue;
            }
            if has_live_or_podcast_run(s) {
                return None;
            }
            if let Some(d) = parse_mm_ss(s) {
                duration_s = Some(d);
                continue;
            }
            let lc = s.to_ascii_lowercase();
            if lc == "song"
                || lc == "video"
                || lc.ends_with("views")
                || lc.ends_with("plays")
            {
                continue;
            }
            if artist.is_empty() {
                artist = clean_artist(s);
            } else if album.is_empty() {
                album = s.to_owned();
            }
        }
        // Fallback: if col(2) had runs not containing bullet and album is still empty.
        if !raw.contains('•') && album.is_empty() && find_navigation_browse_id(txt_val, "MPREb_").is_some() {
            album = raw;
        }
    }

    if duration_s.is_none()
        && let Some(fixed) = item.get("fixedColumns").and_then(Value::as_array)
    {
        for fc in fixed {
            if let Some(t) = fc
                .pointer("/musicResponsiveListItemFixedColumnRenderer/text")
                && let Some(d) = parse_mm_ss(&runs_text(t))
            {
                duration_s = Some(d);
                break;
            }
        }
    }

    let dur = duration_s.unwrap_or(0.0);
    if !allow_zero_dur && dur <= 0.0 {
        return None;
    }

    let artwork_url = extract_thumbnail_url(item);
    let artist_browse_id = find_navigation_browse_id(item, "UC");
    let album_browse_id = find_navigation_browse_id(item, "MPREb_");
    Some(YtmTrack::new(
        video_id,
        title,
        artist,
        album,
        dur,
        artwork_url,
        artist_browse_id,
        album_browse_id,
        playlist_id,
    ))
}

pub(crate) fn parse_panel_track(item: &Value) -> Option<YtmTrack> {
    let ep = item
        .pointer("/navigationEndpoint/watchEndpoint")
        .unwrap_or(item);
    let video_id = ep
        .get("videoId")
        .or_else(|| item.get("videoId"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| is_valid_video_id(id))?
        .to_owned();
    let title = item.get("title").map(runs_text).unwrap_or_default();
    if title.is_empty() {
        return None;
    }
    let long_byline = item
        .get("longBylineText")
        .or_else(|| item.get("shortBylineText"))
        .map(runs_text)
        .unwrap_or_default();
    let mut artist = String::new();
    let mut album = String::new();
    for seg in long_byline.split('•') {
        let s = seg.trim();
        if s.is_empty() || parse_mm_ss(s).is_some() {
            continue;
        }
        if has_live_or_podcast_run(s) {
            return None;
        }
        if artist.is_empty() {
            artist = clean_artist(s);
        } else if album.is_empty() {
            album = s.to_owned();
        }
    }
    let dur = item
        .get("lengthText")
        .and_then(|l| parse_mm_ss(&runs_text(l)))
        .unwrap_or(0.0);
    if dur <= 0.0 {
        return None;
    }
    let playlist_id = ep
        .get("playlistId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let artist_browse_id = find_navigation_browse_id(item, "UC");
    let album_browse_id = find_navigation_browse_id(item, "MPREb_");
    let artwork_url = extract_thumbnail_url(item);
    Some(YtmTrack::new(
        video_id,
        title,
        artist,
        album,
        dur,
        artwork_url,
        artist_browse_id,
        album_browse_id,
        playlist_id,
    ))
}

fn parse_album_card_from_responsive(item: &Value) -> Option<YtmAlbumCard> {
    let browse_id = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .filter(|id| id.starts_with("MPREb_"))
        .map(str::to_owned)
        .or_else(|| find_navigation_browse_id(item, "MPREb_"))?;
    let cols = item.get("flexColumns").and_then(Value::as_array)?;
    let title = cols
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(runs_text)
        .unwrap_or_default();
    if title.is_empty() {
        return None;
    }
    let sub = cols
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(runs_text)
        .unwrap_or_default();
    let mut artist = String::new();
    let mut year = None;
    for seg in sub.split('•').map(str::trim).filter(|s| !s.is_empty()) {
        let lc = seg.to_ascii_lowercase();
        if matches!(lc.as_str(), "album" | "single" | "ep") {
            continue;
        }
        if seg.len() == 4 && seg.bytes().all(|b| b.is_ascii_digit()) {
            year = Some(seg.to_owned());
            continue;
        }
        if artist.is_empty() {
            artist = clean_artist(seg);
        }
    }
    Some(YtmAlbumCard {
        browse_id,
        title,
        artist,
        year,
        artwork_url: extract_thumbnail_url(item),
    })
}

fn parse_artist_card_from_responsive(item: &Value) -> Option<YtmArtistCard> {
    let browse_id = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .filter(|id| id.starts_with("UC"))
        .map(str::to_owned)
        .or_else(|| find_navigation_browse_id(item, "UC"))?;
    let cols = item.get("flexColumns").and_then(Value::as_array)?;
    let name = cols
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(runs_text)
        .unwrap_or_default();
    if name.is_empty() {
        return None;
    }
    let subtitle = cols
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(runs_text)
        .unwrap_or_default();
    Some(YtmArtistCard {
        browse_id,
        name,
        subtitle,
        artwork_url: extract_thumbnail_url(item),
    })
}

fn parse_playlist_card_from_responsive(item: &Value) -> Option<YtmPlaylistCard> {
    let browse_id = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .filter(|id| id.starts_with("VL"))
        .map(str::to_owned)
        .or_else(|| find_navigation_browse_id(item, "VL"))?;
    let cols = item.get("flexColumns").and_then(Value::as_array)?;
    let title = cols
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(runs_text)
        .unwrap_or_default();
    if title.is_empty() {
        return None;
    }
    let subtitle = cols
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(runs_text)
        .unwrap_or_default();
    Some(YtmPlaylistCard {
        browse_id,
        title,
        subtitle,
        artwork_url: extract_thumbnail_url(item),
    })
}

fn normalize_collection_browse_id(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with("VL") || trimmed.starts_with("MPREb_") || trimmed.starts_with("FE") {
        trimmed.to_owned()
    } else {
        format!("VL{trimmed}")
    }
}

fn extract_continuation_token(val: &Value) -> Option<String> {
    val.pointer("/nextContinuationData/continuation")
        .or_else(|| val.pointer("/continuationCommand/token"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

pub(crate) fn parse_search_response(root: &Value, filter: YtmSearchFilter) -> YtmSearchResults {
    fn walk(val: &Value, filter: YtmSearchFilter, out: &mut YtmSearchResults) {
        match val {
            Value::Object(map) => {
                if out.continuation.is_none()
                    && let Some(token) = extract_continuation_token(val)
                {
                    out.continuation = Some(token);
                }
                if let Some(item) = map.get("musicResponsiveListItemRenderer") {
                    match filter {
                        YtmSearchFilter::Songs => {
                            if out.tracks.len() < MAX_SEARCH_ITEMS
                                && let Some(t) = parse_responsive_track(item, false)
                            {
                                out.tracks.push(t);
                            }
                        }
                        YtmSearchFilter::Albums => {
                            if out.albums.len() < MAX_SEARCH_ITEMS
                                && let Some(a) = parse_album_card_from_responsive(item)
                            {
                                out.albums.push(a);
                            }
                        }
                        YtmSearchFilter::Artists => {
                            if out.artists.len() < MAX_SEARCH_ITEMS
                                && let Some(a) = parse_artist_card_from_responsive(item)
                            {
                                out.artists.push(a);
                            }
                        }
                        YtmSearchFilter::Playlists => {
                            if out.playlists.len() < MAX_SEARCH_ITEMS
                                && let Some(p) = parse_playlist_card_from_responsive(item)
                            {
                                out.playlists.push(p);
                            }
                        }
                    }
                    return;
                }
                for child in map.values() {
                    walk(child, filter, out);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, filter, out);
                }
            }
            _ => {}
        }
    }

    let mut out = YtmSearchResults::default();
    walk(root, filter, &mut out);
    out
}

pub(crate) fn parse_collection_detail(
    browse_id: &str,
    root: &Value,
) -> (YtmCollectionDetail, Option<String>) {
    fn walk(
        val: &Value,
        detail: &mut YtmCollectionDetail,
        cont: &mut Option<String>,
        fallback_album: &str,
        fallback_art: &Option<String>,
    ) {
        match val {
            Value::Object(map) => {
                for hdr_key in [
                    "musicResponsiveHeaderRenderer",
                    "musicDetailHeaderRenderer",
                    "musicEditablePlaylistDetailHeaderRenderer",
                ] {
                    if let Some(hdr) = map.get(hdr_key) {
                        if detail.title.is_empty()
                            && let Some(t) = hdr.get("title")
                        {
                            detail.title = runs_text(t);
                        }
                        if detail.subtitle.is_empty()
                            && let Some(s) = hdr.get("subtitle")
                        {
                            detail.subtitle = runs_text(s);
                        }
                        if detail.description.is_empty()
                            && let Some(d) = hdr.get("description")
                        {
                            detail.description = runs_text(d);
                        }
                        if detail.artwork_url.is_none() {
                            detail.artwork_url = extract_thumbnail_url(hdr);
                        }
                        if detail.artist_browse_id.is_none() {
                            detail.artist_browse_id = find_navigation_browse_id(hdr, "UC");
                        }
                    }
                }
                if let Some(item) = map.get("musicResponsiveListItemRenderer")
                    && let Some(mut t) = parse_responsive_track(item, false)
                {
                    if t.album.is_empty() && detail.is_album && !fallback_album.is_empty() {
                        t.album = fallback_album.to_owned();
                    }
                    if t.artwork_url.is_none() {
                        t.artwork_url = fallback_art.clone();
                    }
                    if t.artist_browse_id.is_none() {
                        t.artist_browse_id = detail.artist_browse_id.clone();
                    }
                    if t.album_browse_id.is_none() && detail.is_album {
                        t.album_browse_id = Some(detail.browse_id.clone());
                    }
                    detail.tracks.push(t);
                }
                if cont.is_none()
                    && let Some(token) = extract_continuation_token(val)
                {
                    *cont = Some(token);
                }
                for child in map.values() {
                    walk(child, detail, cont, fallback_album, fallback_art);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, detail, cont, fallback_album, fallback_art);
                }
            }
            _ => {}
        }
    }

    let mut detail = YtmCollectionDetail {
        browse_id: browse_id.to_owned(),
        title: String::new(),
        subtitle: String::new(),
        description: String::new(),
        artwork_url: None,
        is_album: browse_id.starts_with("MPREb_"),
        artist_browse_id: None,
        tracks: Vec::new(),
        continuation: None,
    };
    let mut cont = None;
    walk(root, &mut detail, &mut cont, "", &None);
    detail.continuation = cont.clone();
    // Second pass fills album title / cover from header when header appeared after/beside items.
    if detail.is_album || detail.artwork_url.is_some() || detail.artist_browse_id.is_some() {
        for t in &mut detail.tracks {
            if t.album.is_empty() && detail.is_album && !detail.title.is_empty() {
                t.album = detail.title.clone();
            }
            if t.artwork_url.is_none() {
                t.artwork_url = detail.artwork_url.clone();
            }
            if t.artist_browse_id.is_none() {
                t.artist_browse_id = detail.artist_browse_id.clone();
            }
            if t.album_browse_id.is_none() && detail.is_album {
                t.album_browse_id = Some(detail.browse_id.clone());
            }
        }
    }
    (detail, cont)
}

pub(crate) fn parse_next_response(root: &Value) -> YtmRadioPage {
    fn walk(
        val: &Value,
        tracks: &mut Vec<YtmTrack>,
        seen: &mut HashSet<String>,
        lyrics_id: &mut Option<String>,
    ) {
        match val {
            Value::Object(map) => {
                if lyrics_id.is_none()
                    && let Some(id) = val
                        .pointer("/endpoint/browseEndpoint/browseId")
                        .and_then(Value::as_str)
                        .filter(|id| id.starts_with("MPLYt"))
                {
                    *lyrics_id = Some(id.to_owned());
                }
                // A song / video pair: only the primary entry is a queue item; its
                // counterpart (the other version) must not become a second track.
                if let Some(wrapper) = map.get("playlistPanelVideoWrapperRenderer") {
                    if let Some(panel) =
                        wrapper.pointer("/primaryRenderer/playlistPanelVideoRenderer")
                        && let Some(t) = parse_panel_track(panel)
                        && seen.insert(t.video_id.clone())
                    {
                        tracks.push(t);
                    }
                    return;
                }
                if let Some(panel) = map.get("playlistPanelVideoRenderer")
                    && let Some(t) = parse_panel_track(panel)
                    && seen.insert(t.video_id.clone())
                {
                    tracks.push(t);
                }
                for child in map.values() {
                    walk(child, tracks, seen, lyrics_id);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, tracks, seen, lyrics_id);
                }
            }
            _ => {}
        }
    }

    let mut tracks = Vec::new();
    let mut seen = HashSet::new();
    let mut lyrics_browse_id = None;
    walk(root, &mut tracks, &mut seen, &mut lyrics_browse_id);
    YtmRadioPage {
        tracks,
        lyrics_browse_id,
    }
}

fn parse_two_row_track(item: &Value) -> Option<YtmTrack> {
    if is_non_song_badge(item)
        || find_navigation_browse_id(item, "MPED").is_some()
        || find_navigation_browse_id(item, "MPSP").is_some()
    {
        return None;
    }
    let ep = item
        .pointer("/navigationEndpoint/watchEndpoint")
        .or_else(|| item.pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint"))?;
    let video_id = ep
        .get("videoId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| is_valid_video_id(id))?
        .to_owned();
    let title = item.get("title").map(runs_text).unwrap_or_default();
    if title.is_empty() {
        return None;
    }
    let subtitle = item.get("subtitle").map(runs_text).unwrap_or_default();
    let mut artist = String::new();
    let mut album = String::new();
    let mut duration = 0.0;
    for seg in subtitle.split('•').map(str::trim).filter(|s| !s.is_empty()) {
        if has_live_or_podcast_run(seg) {
            return None;
        }
        if let Some(d) = parse_mm_ss(seg) {
            duration = d;
            continue;
        }
        let lc = seg.to_ascii_lowercase();
        if matches!(lc.as_str(), "song" | "video") || lc.ends_with("views") || lc.ends_with("plays") {
            continue;
        }
        if artist.is_empty() {
            artist = clean_artist(seg);
        } else if album.is_empty() {
            album = seg.to_owned();
        }
    }
    let playlist_id = ep
        .get("playlistId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    Some(YtmTrack::new(
        video_id,
        title,
        artist,
        album,
        duration,
        extract_thumbnail_url(item),
        find_navigation_browse_id(item, "UC"),
        find_navigation_browse_id(item, "MPREb_"),
        playlist_id,
    ))
}

fn parse_two_row_item(item: &Value) -> Option<YtmShelfItem> {
    if let Some(track) = parse_two_row_track(item) {
        return Some(YtmShelfItem::Track(track));
    }
    let bid = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .map(str::trim)?;
    let title = item.get("title").map(runs_text).unwrap_or_default();
    if title.is_empty() {
        return None;
    }
    let sub = item.get("subtitle").map(runs_text).unwrap_or_default();
    let art = extract_thumbnail_url(item);

    if bid.starts_with("MPREb_") {
        let mut artist = String::new();
        let mut year = None;
        for seg in sub.split('•').map(str::trim).filter(|s| !s.is_empty()) {
            let lc = seg.to_ascii_lowercase();
            if matches!(lc.as_str(), "album" | "single" | "ep") {
                continue;
            }
            if seg.len() == 4 && seg.bytes().all(|b| b.is_ascii_digit()) {
                year = Some(seg.to_owned());
                continue;
            }
            if artist.is_empty() {
                artist = clean_artist(seg);
            }
        }
        return Some(YtmShelfItem::Album(YtmAlbumCard {
            browse_id: bid.to_owned(),
            title,
            artist,
            year,
            artwork_url: art,
        }));
    }

    if bid.starts_with("UC") {
        return Some(YtmShelfItem::Artist(YtmArtistCard {
            browse_id: bid.to_owned(),
            name: title,
            subtitle: sub,
            artwork_url: art,
        }));
    }

    if bid.starts_with("VL")
        || bid.starts_with("PL")
        || bid.starts_with("RDCLAK")
        || bid.starts_with("OLAK")
    {
        return Some(YtmShelfItem::Playlist(YtmPlaylistCard {
            browse_id: if bid.starts_with("VL") {
                bid.to_owned()
            } else {
                format!("VL{bid}")
            },
            title,
            subtitle: sub,
            artwork_url: art,
        }));
    }

    None
}

fn parse_shelf_items(val: &Value, out: &mut Vec<YtmShelfItem>) {
    match val {
        Value::Object(map) => {
            if let Some(two) = map.get("musicTwoRowItemRenderer") {
                if let Some(item) = parse_two_row_item(two) {
                    out.push(item);
                }
                return;
            }
            if let Some(resp) = map.get("musicResponsiveListItemRenderer") {
                if let Some(t) = parse_responsive_track(resp, true) {
                    out.push(YtmShelfItem::Track(t));
                } else if let Some(a) = parse_album_card_from_responsive(resp) {
                    out.push(YtmShelfItem::Album(a));
                } else if let Some(a) = parse_artist_card_from_responsive(resp) {
                    out.push(YtmShelfItem::Artist(a));
                } else if let Some(p) = parse_playlist_card_from_responsive(resp) {
                    out.push(YtmShelfItem::Playlist(p));
                }
                return;
            }
            for child in map.values() {
                parse_shelf_items(child, out);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                parse_shelf_items(child, out);
            }
        }
        _ => {}
    }
}

pub(crate) fn parse_home_or_explore_feed(root: &Value) -> YtmHomeFeed {
    fn walk(val: &Value, shelves: &mut Vec<YtmShelf>, cont: &mut Option<String>) {
        match val {
            Value::Object(map) => {
                if cont.is_none()
                    && let Some(token) = extract_continuation_token(val)
                {
                    *cont = Some(token);
                }
                if let Some(carousel) = map.get("musicCarouselShelfRenderer") {
                    let title = carousel
                        .pointer("/header/musicCarouselShelfBasicHeaderRenderer/title")
                        .or_else(|| carousel.get("header"))
                        .map(runs_text)
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "Recommended".to_owned());
                    let mut items = Vec::new();
                    if let Some(contents) = carousel.get("contents") {
                        parse_shelf_items(contents, &mut items);
                    }
                    if !items.is_empty() {
                        shelves.push(YtmShelf { title, items });
                    }
                    return;
                }
                if let Some(shelf) = map.get("musicShelfRenderer") {
                    let title = shelf
                        .get("title")
                        .map(runs_text)
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "Tracks".to_owned());
                    let mut items = Vec::new();
                    if let Some(contents) = shelf.get("contents") {
                        parse_shelf_items(contents, &mut items);
                    }
                    if !items.is_empty() {
                        shelves.push(YtmShelf { title, items });
                    }
                    return;
                }
                for child in map.values() {
                    walk(child, shelves, cont);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, shelves, cont);
                }
            }
            _ => {}
        }
    }

    let mut shelves = Vec::new();
    let mut continuation = None;
    walk(root, &mut shelves, &mut continuation);
    YtmHomeFeed {
        shelves,
        continuation,
    }
}

pub(crate) fn parse_artist_detail(browse_id: &str, root: &Value) -> YtmArtistDetail {
    fn walk_header(val: &Value, detail: &mut YtmArtistDetail) {
        match val {
            Value::Object(map) => {
                for key in [
                    "musicImmersiveHeaderRenderer",
                    "musicVisualHeaderRenderer",
                    "musicDetailHeaderRenderer",
                ] {
                    if let Some(hdr) = map.get(key) {
                        if detail.name.is_empty()
                            && let Some(t) = hdr.get("title")
                        {
                            detail.name = runs_text(t);
                        }
                        if detail.description.is_empty()
                            && let Some(d) = hdr.get("description")
                        {
                            detail.description = runs_text(d);
                        }
                        if detail.subscribers.is_none()
                            && let Some(s) = hdr
                                .pointer("/subscriptionButton/subscribeButtonRenderer/subscriberCountText")
                                .map(runs_text)
                                .filter(|s| !s.is_empty())
                        {
                            detail.subscribers = Some(s);
                        }
                        if detail.artwork_url.is_none() {
                            detail.artwork_url = extract_thumbnail_url(hdr);
                        }
                    }
                }
                for child in map.values() {
                    walk_header(child, detail);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk_header(child, detail);
                }
            }
            _ => {}
        }
    }

    let mut detail = YtmArtistDetail {
        browse_id: browse_id.to_owned(),
        name: String::new(),
        description: String::new(),
        subscribers: None,
        artwork_url: None,
        top_songs: Vec::new(),
        albums: Vec::new(),
        singles: Vec::new(),
    };
    walk_header(root, &mut detail);

    let feed = parse_home_or_explore_feed(root);
    for shelf in feed.shelves {
        let title_lc = shelf.title.to_ascii_lowercase();
        let is_singles = title_lc.contains("single") || title_lc.contains("ep");
        for item in shelf.items {
            match item {
                YtmShelfItem::Track(mut t) => {
                    if t.artist.is_empty() && !detail.name.is_empty() {
                        t.artist = detail.name.clone();
                    }
                    if t.artist_browse_id.is_none() {
                        t.artist_browse_id = Some(detail.browse_id.clone());
                    }
                    detail.top_songs.push(t);
                }
                YtmShelfItem::Album(mut a) => {
                    if a.artist.is_empty() && !detail.name.is_empty() {
                        a.artist = detail.name.clone();
                    }
                    if is_singles {
                        detail.singles.push(a);
                    } else {
                        detail.albums.push(a);
                    }
                }
                _ => {}
            }
        }
    }
    detail
}

pub(crate) fn parse_lyrics_response(root: &Value) -> Option<String> {
    fn raw_runs_preserving_newlines(val: &Value) -> Option<String> {
        if let Some(s) = val.get("simpleText").and_then(Value::as_str) {
            let trimmed = s.trim();
            return (!trimmed.is_empty()).then(|| trimmed.to_owned());
        }
        let runs = val.get("runs").and_then(Value::as_array)?;
        let mut out = String::new();
        for r in runs {
            if let Some(t) = r.get("text").and_then(Value::as_str) {
                out.push_str(t);
            }
        }
        let trimmed = out.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    }

    fn walk(val: &Value, out: &mut Option<String>) {
        if out.is_some() {
            return;
        }
        match val {
            Value::Object(map) => {
                if let Some(desc) = map
                    .get("musicDescriptionShelfRenderer")
                    .and_then(|s| s.get("description"))
                    .and_then(raw_runs_preserving_newlines)
                {
                    *out = Some(desc);
                    return;
                }
                for child in map.values() {
                    walk(child, out);
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, out);
                }
            }
            _ => {}
        }
    }

    let mut out = None;
    walk(root, &mut out);
    out
}

pub(crate) fn parse_timed_lyrics_response(root: &Value) -> Option<YtmTimedLyrics> {
    fn find<'a>(val: &'a Value, key: &str) -> Option<&'a Value> {
        match val {
            Value::Object(map) => map
                .get(key)
                .or_else(|| map.values().find_map(|c| find(c, key))),
            Value::Array(arr) => arr.iter().find_map(|c| find(c, key)),
            _ => None,
        }
    }
    let cues = find(root, "timedLyricsData")?.as_array()?;
    let mut lrc = String::new();
    let mut any_text = false;
    for cue in cues {
        let Some(ms) = cue
            .pointer("/cueRange/startTimeMilliseconds")
            .and_then(|v| {
                v.as_str()
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .or_else(|| v.as_u64())
            })
        else {
            continue;
        };
        // One LRC line per cue: an embedded line break would leave the rest untimed.
        let text = cue
            .get("lyricLine")
            .and_then(Value::as_str)
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let text = if text == "\u{266a}" { "" } else { text.as_str() };
        any_text |= !text.is_empty();
        let cs = ms / 10;
        lrc.push_str(&format!(
            "[{:02}:{:02}.{:02}]{}\n",
            cs / 6000,
            (cs / 100) % 60,
            cs % 100,
            text
        ));
    }
    if !any_text {
        return None;
    }
    let source = find(root, "sourceMessage")
        .and_then(Value::as_str)
        .map(|s| s.trim().trim_start_matches("Source:").trim().to_owned())
        .filter(|s| !s.is_empty());
    Some(YtmTimedLyrics { lrc, source })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_parser_extracts_songs_and_skips_live_podcast_and_zero_duration() {
        let json = json!({
            "contents": [{
                "musicResponsiveListItemRenderer": {
                    "flexColumns": [
                        {
                            "musicResponsiveListItemFlexColumnRenderer": {
                                "text": {
                                    "runs": [{
                                        "text": "Usseewa",
                                        "navigationEndpoint": {
                                            "watchEndpoint": {
                                                "videoId": "Qp3b-RXtz4w",
                                                "playlistId": "RDAMVMQp3b-RXtz4w"
                                            }
                                        }
                                    }]
                                }
                            }
                        },
                        {
                            "musicResponsiveListItemFlexColumnRenderer": {
                                "text": {
                                    "runs": [
                                        {
                                            "text": "Ado",
                                            "navigationEndpoint": { "browseEndpoint": { "browseId": "UCArtist12345" } }
                                        },
                                        { "text": " • " },
                                        {
                                            "text": "Kyougen",
                                            "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_123456" } }
                                        },
                                        { "text": " • " },
                                        { "text": "3:26" }
                                    ]
                                }
                            }
                        }
                    ],
                    "thumbnail": {
                        "musicThumbnailRenderer": {
                            "thumbnail": {
                                "thumbnails": [
                                    { "url": "https://lh3.googleusercontent.com/art=w60-h60-l90-rj", "width": 60 },
                                    { "url": "https://lh3.googleusercontent.com/art=w226-h226-l90-rj", "width": 226 }
                                ]
                            }
                        }
                    }
                }
            }, {
                "musicResponsiveListItemRenderer": {
                    "flexColumns": [
                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Live Radio", "navigationEndpoint": { "watchEndpoint": { "videoId": "dQw4w9WgXcQ" } } }] } } },
                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Channel • 1.2K watching" }] } } }
                    ]
                }
            }, {
                "musicResponsiveListItemRenderer": {
                    "flexColumns": [
                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Podcast", "navigationEndpoint": { "watchEndpoint": { "videoId": "abcDEF_1234", "playlistId": "PL1" } } }] } } },
                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Show", "navigationEndpoint": { "browseEndpoint": { "browseId": "MPED123" } } }, { "text": " • 45:00" }] } } }
                    ]
                }
            }]
        });

        let res = parse_search_response(&json, YtmSearchFilter::Songs);
        assert_eq!(res.tracks.len(), 1);
        assert_eq!(res.continuation, None);
        let t = &res.tracks[0];
        assert_eq!(t.video_id, "Qp3b-RXtz4w");
        assert_eq!(&*t.key, "ytm:Qp3b-RXtz4w");
        assert_eq!(t.title, "Usseewa");
        assert_eq!(t.artist, "Ado");
        assert_eq!(t.album, "Kyougen");
        assert_eq!(t.duration, 206.0);
        assert_eq!(
            t.artwork_url.as_deref(),
            Some("https://lh3.googleusercontent.com/art=w512-h512-l90-rj")
        );
        assert_eq!(t.artist_browse_id.as_deref(), Some("UCArtist12345"));
        assert_eq!(t.album_browse_id.as_deref(), Some("MPREb_123456"));
    }

    #[test]
    fn next_parser_extracts_panel_tracks_and_lyrics_browse_id() {
        let json = json!({
            "contents": {
                "singleColumnMusicWatchNextResultsRenderer": {
                    "tabbedRenderer": {
                        "watchNextTabbedResultsRenderer": {
                            "tabs": [
                                {
                                    "tabRenderer": {
                                        "content": {
                                            "musicQueueRenderer": {
                                                "content": {
                                                    "playlistPanelRenderer": {
                                                        "contents": [{
                                                            "playlistPanelVideoRenderer": {
                                                                "videoId": "dQw4w9WgXcQ",
                                                                "title": { "runs": [{ "text": "Never Gonna Give You Up" }] },
                                                                "longBylineText": {
                                                                    "runs": [
                                                                        { "text": "Rick Astley", "navigationEndpoint": { "browseEndpoint": { "browseId": "UC123" } } },
                                                                        { "text": " • " },
                                                                        { "text": "Whenever You Need Somebody", "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_999" } } }
                                                                    ]
                                                                },
                                                                "lengthText": { "runs": [{ "text": "3:33" }] },
                                                                "navigationEndpoint": { "watchEndpoint": { "videoId": "dQw4w9WgXcQ", "playlistId": "RDAMVMdQw4w9WgXcQ" } },
                                                                "thumbnail": { "thumbnails": [{ "url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/sddefault.jpg", "width": 640 }] }
                                                            }
                                                        }]
                                                    }
                                                }
                                            }
                                        }
                                    }
                                },
                                {
                                    "tabRenderer": {
                                        "title": "Lyrics",
                                        "endpoint": { "browseEndpoint": { "browseId": "MPLYt123456" } }
                                    }
                                }
                            ]
                        }
                    }
                }
            }
        });
        let page = parse_next_response(&json);
        assert_eq!(page.tracks.len(), 1);
        assert_eq!(page.tracks[0].title, "Never Gonna Give You Up");
        assert_eq!(page.tracks[0].artist, "Rick Astley");
        assert_eq!(page.tracks[0].album, "Whenever You Need Somebody");
        assert_eq!(page.tracks[0].duration, 213.0);
        assert_eq!(page.lyrics_browse_id.as_deref(), Some("MPLYt123456"));
    }

    #[test]
    fn next_parser_keeps_only_the_primary_of_a_song_video_pair() {
        let item = |id: &str, title: &str| {
            json!({
                "videoId": id,
                "title": { "runs": [{ "text": title }] },
                "longBylineText": { "runs": [{ "text": "Rick Astley" }] },
                "lengthText": { "runs": [{ "text": "3:33" }] },
                "navigationEndpoint": { "watchEndpoint": { "videoId": id } }
            })
        };
        let json = json!({ "contents": [
            { "playlistPanelVideoWrapperRenderer": {
                "primaryRenderer": { "playlistPanelVideoRenderer": item("lYBUbBu4W08", "Song") },
                "counterpart": [{ "counterpartRenderer": {
                    "playlistPanelVideoRenderer": item("dQw4w9WgXcQ", "Video")
                } }]
            } },
            { "playlistPanelVideoRenderer": item("aaaaaaaaaaa", "Next") }
        ] });
        let page = parse_next_response(&json);
        let ids: Vec<&str> = page.tracks.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, ["lYBUbBu4W08", "aaaaaaaaaaa"]);
    }

    #[test]
    fn home_explore_artist_and_lyrics_parsers_extract_expected_items() {
        let home = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicCarouselShelfRenderer": {
                                            "header": { "musicCarouselShelfBasicHeaderRenderer": { "title": { "runs": [{ "text": "Quick picks" }] } } },
                                            "contents": [
                                                {
                                                    "musicTwoRowItemRenderer": {
                                                        "title": { "runs": [{ "text": "Kyougen" }] },
                                                        "subtitle": { "runs": [{ "text": "Album • Ado • 2022" }] },
                                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_123456" } },
                                                        "thumbnailRenderer": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [{ "url": "https://lh3.googleusercontent.com/cov=w226-h226-l90-rj", "width": 226 }] } } }
                                                    }
                                                },
                                                {
                                                    "musicResponsiveListItemRenderer": {
                                                        "flexColumns": [
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Odo", "navigationEndpoint": { "watchEndpoint": { "videoId": "YnSW8ian29w" } } }] } } },
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Ado • 3:30" }] } } }
                                                        ]
                                                    }
                                                }
                                            ]
                                        }
                                    }],
                                    "continuations": [{ "nextContinuationData": { "continuation": "CONT_TOKEN_1" } }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let feed = parse_home_or_explore_feed(&home);
        assert_eq!(feed.continuation.as_deref(), Some("CONT_TOKEN_1"));
        assert_eq!(feed.shelves.len(), 1);
        assert_eq!(feed.shelves[0].title, "Quick picks");
        assert_eq!(feed.shelves[0].items.len(), 2);

        let artist_json = json!({
            "header": {
                "musicImmersiveHeaderRenderer": {
                    "title": { "runs": [{ "text": "Ado" }] },
                    "description": { "runs": [{ "text": "Japanese singer" }] },
                    "subscriptionButton": { "subscribeButtonRenderer": { "subscriberCountText": { "runs": [{ "text": "7.5M subscribers" }] } } }
                }
            },
            "contents": {
                "sectionListRenderer": {
                    "contents": [
                        {
                            "musicShelfRenderer": {
                                "title": { "runs": [{ "text": "Songs" }] },
                                "contents": [{
                                    "musicResponsiveListItemRenderer": {
                                        "flexColumns": [
                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Show", "navigationEndpoint": { "watchEndpoint": { "videoId": "pgXpIfWbFX8" } } }] } } },
                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Ado • 3:06" }] } } }
                                        ]
                                    }
                                }]
                            }
                        },
                        {
                            "musicCarouselShelfRenderer": {
                                "header": { "musicCarouselShelfBasicHeaderRenderer": { "title": { "runs": [{ "text": "Singles" }] } } },
                                "contents": [{
                                    "musicTwoRowItemRenderer": {
                                        "title": { "runs": [{ "text": "Mirror" }] },
                                        "subtitle": { "runs": [{ "text": "Single • 2024" }] },
                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_single1" } }
                                    }
                                }]
                            }
                        }
                    ]
                }
            }
        });
        let artist = parse_artist_detail("UC12345", &artist_json);
        assert_eq!(artist.name, "Ado");
        assert_eq!(artist.subscribers.as_deref(), Some("7.5M subscribers"));
        assert_eq!(artist.top_songs.len(), 1);
        assert_eq!(artist.singles.len(), 1);
        assert_eq!(artist.singles[0].title, "Mirror");

        let lyrics_json = json!({
            "contents": {
                "sectionListRenderer": {
                    "contents": [{
                        "musicDescriptionShelfRenderer": {
                            "description": { "runs": [{ "text": "Line 1\nLine 2\n\nVerse 2" }] }
                        }
                    }]
                }
            }
        });
        assert_eq!(
            parse_lyrics_response(&lyrics_json).as_deref(),
            Some("Line 1\nLine 2\n\nVerse 2")
        );
        assert_eq!(
            ytm_watch_url("dQw4w9WgXcQ"),
            Ok("https://music.youtube.com/watch?v=dQw4w9WgXcQ".to_owned())
        );
        assert_eq!(ytm_watch_url("../bad"), Err(YtmError::InvalidVideoId));

        let lib_json = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "gridRenderer": {
                                            "items": [{
                                                "musicTwoRowItemRenderer": {
                                                    "title": { "runs": [{ "text": "Favorites Mix" }] },
                                                    "subtitle": { "runs": [{ "text": "Playlist • 20 tracks" }] },
                                                    "navigationEndpoint": { "browseEndpoint": { "browseId": "VLPLlib12345" } }
                                                }
                                            }]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let mut items = Vec::new();
        parse_shelf_items(&lib_json, &mut items);
        assert!(matches!(
            items.as_slice(),
            [YtmShelfItem::Playlist(p)] if p.browse_id == "VLPLlib12345" && p.title == "Favorites Mix"
        ));
    }

    #[test]
    fn extract_thumbnail_url_accepts_yt3_and_skips_unallowed_wider_hosts() {
        let val = json!({
            "thumbnail": {
                "musicThumbnailRenderer": {
                    "thumbnail": {
                        "thumbnails": [
                            { "url": "https://yt3.googleusercontent.com/small=w60-h60-l90-rj", "width": 60 },
                            { "url": "https://yt3.googleusercontent.com/large=w120-h120-l90-rj", "width": 120 },
                            { "url": "https://www.youtube.com/img/wider.jpg", "width": 1080 }
                        ]
                    }
                }
            }
        });
        assert_eq!(
            extract_thumbnail_url(&val).as_deref(),
            Some("https://yt3.googleusercontent.com/large=w512-h512-l90-rj")
        );
    }

    #[test]
    fn search_and_collection_parsers_extract_continuation_tokens() {
        let search_json = json!({
            "contents": {
                "tabbedSearchResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicShelfRenderer": {
                                            "contents": [],
                                            "continuations": [{
                                                "nextContinuationData": { "continuation": "SEARCH_CONT_1" }
                                            }]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let sr = parse_search_response(&search_json, YtmSearchFilter::Songs);
        assert_eq!(sr.continuation.as_deref(), Some("SEARCH_CONT_1"));

        let col_json = json!({
            "continuationContents": {
                "musicPlaylistShelfContinuation": {
                    "contents": [],
                    "continuations": [{
                        "continuationCommand": { "token": "PL_CONT_2" }
                    }]
                }
            }
        });
        let (detail, cont) = parse_collection_detail("VLPL123", &col_json);
        assert_eq!(cont.as_deref(), Some("PL_CONT_2"));
        assert_eq!(detail.continuation.as_deref(), Some("PL_CONT_2"));
    }

    #[test]
    fn timed_lyrics_parser_builds_lrc_and_source() {
        let root = json!({"contents": {"elementRenderer": {"newElement": {"type": {"componentType": {"model": {"timedLyricsModel": {"lyricsData": {
            "timedLyricsData": [
                {"lyricLine": "\u{266a}", "cueRange": {"startTimeMilliseconds": "0", "endTimeMilliseconds": "18870"}},
                {"lyricLine": "We're no strangers", "cueRange": {"startTimeMilliseconds": "18870", "endTimeMilliseconds": "21000"}},
                {"lyricLine": "Late line", "cueRange": {"startTimeMilliseconds": "754321", "endTimeMilliseconds": "760000"}}
            ],
            "sourceMessage": "Source: Musixmatch"
        }}}}}}}}});
        let got = parse_timed_lyrics_response(&root).unwrap();
        assert_eq!(
            got.lrc,
            "[00:00.00]\n[00:18.87]We're no strangers\n[12:34.32]Late line\n"
        );
        assert_eq!(got.source.as_deref(), Some("Musixmatch"));
        let mid = json!({"timedLyricsData": [{"lyricLine": "x", "cueRange": {"startTimeMilliseconds": "75000"}}]});
        assert_eq!(parse_timed_lyrics_response(&mid).unwrap().lrc, "[01:15.00]x\n");
        let multi = json!({"timedLyricsData": [{"lyricLine": " one\r\ntwo ", "cueRange": {"startTimeMilliseconds": "1000"}}]});
        assert_eq!(parse_timed_lyrics_response(&multi).unwrap().lrc, "[00:01.00]one two\n");
    }

    #[test]
    fn timed_lyrics_parser_returns_none_without_data() {
        assert!(parse_timed_lyrics_response(&json!({"contents": {}})).is_none());
        assert!(parse_timed_lyrics_response(&json!({"timedLyricsData": []})).is_none());
        let only_note = json!({"timedLyricsData": [{"lyricLine": "\u{266a}", "cueRange": {"startTimeMilliseconds": "0"}}]});
        assert!(parse_timed_lyrics_response(&only_note).is_none());
    }

    #[test]
    #[ignore = "network"]
    fn live_timed_lyrics() {
        let c = InnertubeClient::new();
        let r = c.fetch_lyrics_bundle_for_video(
            "lYBUbBu4W08",
            None,
            &std::sync::atomic::AtomicBool::new(false),
        );
        assert!(r.timed.is_some());
    }
}
