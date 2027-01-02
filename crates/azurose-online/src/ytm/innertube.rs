use std::collections::HashSet;
use std::sync::OnceLock;

use azurose_core::is_valid_video_id;
use serde_json::{Value, json};

use crate::artwork_lookup::normalize::{resolve_redirect_url, validate_ytm_download_url};
use crate::innertube_http::{
    InnertubeAuthHeaders, InnertubeHttpError, current_client_version, post_innertube_request,
    shared_ytm_api_agent,
};

use super::models::{
    YtmAlbumCard, YtmArtistCard, YtmArtistDetail, YtmAuthContext, YtmCollectionDetail, YtmError,
    YtmHomeFeed, YtmPlaylistCard, YtmRadioPage, YtmSearchFilter, YtmSearchResults, YtmTimedLyrics,
};
use super::parse::{
    normalize_collection_browse_id, parse_artist_detail, parse_collection_detail,
    parse_home_or_explore_feed, parse_library_albums, parse_library_artists,
    parse_library_playlists, parse_lyrics_response, parse_next_response, parse_search_response,
    parse_timed_lyrics_response,
};
use super::shared::YtmTrack;

const YTM_HOST: &str = "music.youtube.com";
const MAX_PLAYLIST_PAGES: usize = 6;
const MAX_PLAYLIST_TRACKS: usize = 300;
const MAX_TIMED_LYRICS_BYTES: u64 = 4 * 1024 * 1024;
const ANDROID_MUSIC_VERSION: &str = "7.27.52";
const ANDROID_MUSIC_UA: &str = "com.google.android.apps.youtube.music/7.27.52 (Linux; U; Android 11) gzip";
const MAX_ART_DOWNLOAD_BYTES: u64 = 4 * 1024 * 1024;

static SHARED_CLIENT: OnceLock<InnertubeClient> = OnceLock::new();
static YTM_ART_AGENT: OnceLock<ureq::Agent> = OnceLock::new();

/// Result of a per-track lyrics lookup; `plain` is only filled when `timed` is absent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct YtmLyricsResult {
    pub timed: Option<YtmTimedLyrics>,
    pub plain: Option<String>,
}

pub struct InnertubeClient {
    agent: ureq::Agent,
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
            agent: shared_ytm_api_agent().clone(),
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
        Ok(parse_library_playlists(&body))
    }

    pub fn fetch_library_albums(
        &self,
        auth: &YtmAuthContext,
    ) -> Result<Vec<YtmAlbumCard>, YtmError> {
        let body = self.post_remix(
            "browse",
            json!({ "browseId": "FEmusic_liked_albums" }),
            Some(auth),
        )?;
        Ok(parse_library_albums(&body))
    }

    pub fn fetch_library_artists(
        &self,
        auth: &YtmAuthContext,
    ) -> Result<Vec<YtmArtistCard>, YtmError> {
        let body = self.post_remix(
            "browse",
            json!({ "browseId": "FEmusic_library_corpus_track_artists" }),
            Some(auth),
        )?;
        Ok(parse_library_artists(&body))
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

    /// Fetches `POST /youtubei/v1/next` with `isAudioOnly: false` through the singleflight
    /// cache so concurrent Lyrics, Music Video counterpart, and Autoplay Radio callers share one
    /// network round-trip and response payload per `(video_id, playlist_id, auth)`.
    pub(crate) fn fetch_next_shared(
        &self,
        video_id: &str,
        playlist_id: Option<&str>,
        auth: Option<&YtmAuthContext>,
    ) -> Result<std::sync::Arc<Value>, YtmError> {
        if !is_valid_video_id(video_id) {
            return Err(YtmError::InvalidVideoId);
        }
        let pid = playlist_id
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("RDAMVM{video_id}"));
        super::next_cache::NextCache::shared().get_or_fetch(video_id, &pid, auth, || {
            self.post_remix(
                "next",
                json!({
                    "videoId": video_id,
                    "playlistId": pid,
                    "isAudioOnly": false,
                }),
                auth,
            )
        })
    }

    pub fn fetch_radio_next(
        &self,
        video_id: &str,
        playlist_id: Option<&str>,
        auth: Option<&YtmAuthContext>,
    ) -> Result<YtmRadioPage, YtmError> {
        let body = self.fetch_next_shared(video_id, playlist_id, auth)?;
        Ok(parse_next_response(&body))
    }

    pub(crate) fn post_remix(
        &self,
        endpoint: &str,
        extra: Value,
        auth: Option<&YtmAuthContext>,
    ) -> Result<Value, YtmError> {
        if matches!(endpoint, "browse" | "search") {
            super::stream::prewarm_player_connection(auth.is_some());
        }
        let visitor = super::visitor::get_for_auth(auth);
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
        if let Some(v) = resp.visitor_id {
            super::visitor::set_for_auth(v, auth);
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
    let validated = validate_ytm_download_url(raw_url).ok_or(YtmError::InvalidUrl)?;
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
    for attempt in 0..=1 {
        let mut current = validated.clone();
        let outcome = (|| -> Result<Vec<u8>, (bool, YtmError)> {
            for _ in 0..=2 {
                let mut resp = agent
                    .get(&current)
                    .call()
                    .map_err(|_| (true, YtmError::Offline("Artwork CDN unreachable".to_owned())))?;
                let status = resp.status().as_u16();
                if matches!(status, 301 | 302 | 303 | 307 | 308) {
                    let loc = resp
                        .headers()
                        .get("location")
                        .and_then(|v| v.to_str().ok())
                        .ok_or((false, YtmError::InvalidUrl))?;
                    current = resolve_redirect_url(&current, loc)
                        .and_then(|u| validate_ytm_download_url(&u))
                        .ok_or((false, YtmError::InvalidUrl))?;
                    continue;
                }
                if status != 200 {
                    return Err((
                        status >= 500 || status == 429,
                        YtmError::Transient(format!("Artwork HTTP {status}")),
                    ));
                }
                return resp
                    .body_mut()
                    .with_config()
                    .limit(MAX_ART_DOWNLOAD_BYTES)
                    .read_to_vec()
                    .map_err(|err| {
                        let retryable = !matches!(err, ureq::Error::BodyExceedsLimit(_));
                        (
                            retryable,
                            YtmError::Transient("Failed reading artwork body".to_owned()),
                        )
                    });
            }
            Err((false, YtmError::Transient("Too many artwork redirects".to_owned())))
        })();
        match outcome {
            Ok(bytes) => return Ok(bytes),
            Err((true, _)) if attempt == 0 => {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            Err((_, err)) => return Err(err),
        }
    }
    Err(YtmError::Offline("Artwork CDN unreachable".to_owned()))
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

/// Launches the validated YouTube Music watch URL in the user's desktop browser.
pub fn open_ytm_watch_in_browser(video_id: &str) -> Result<(), YtmError> {
    let url = ytm_watch_url(video_id)?;
    #[cfg(target_os = "windows")]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let exe = std::env::var_os("SystemRoot")
            .map(|root| std::path::PathBuf::from(root).join(r"System32\rundll32.exe"))
            .filter(|p| p.is_file())
            .unwrap_or_else(|| std::path::PathBuf::from("rundll32.exe"));
        let mut c = std::process::Command::new(exe);
        c.args(["url.dll,FileProtocolHandler", &url])
            .creation_flags(CREATE_NO_WINDOW);
        c
    };
    #[cfg(not(target_os = "windows"))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(&url);
        c
    };
    let mut child = cmd
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| YtmError::Permanent(format!("Failed to launch browser: {e}")))?;
    let _ = std::thread::Builder::new()
        .name("browser-open-reap".to_owned())
        .spawn(move || {
            let _ = child.wait();
        });
    Ok(())
}

#[cfg(test)]
#[path = "innertube_tests.rs"]
mod tests;
