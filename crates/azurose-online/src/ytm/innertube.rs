use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use azurose_core::is_valid_video_id;
use serde_json::{Value, json};

use crate::artwork_lookup::normalize::{resolve_redirect_url, validate_ytm_download_url};
use crate::innertube_http::{
    InnertubeAuthHeaders, InnertubeHttpError, build_innertube_agent, current_client_version,
    post_innertube_request,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ytm::models::YtmShelfItem;
    use crate::ytm::parse::*;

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
    fn library_album_parser_extracts_dedups_and_ignores_other_shelf_items() {
        let body = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "gridRenderer": {
                                            "items": [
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
                                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_123456" } },
                                                        "flexColumns": [
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Kyougen duplicate" }] } } },
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Album • Ado • 2022" }] } } }
                                                        ]
                                                    }
                                                },
                                                {
                                                    "musicTwoRowItemRenderer": {
                                                        "title": { "runs": [{ "text": "Blue" }] },
                                                        "subtitle": { "runs": [{ "text": "Album • Miles • 1959" }] },
                                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_654321" } }
                                                    }
                                                },
                                                {
                                                    "musicTwoRowItemRenderer": {
                                                        "title": { "runs": [{ "text": "Ado" }] },
                                                        "subtitle": { "runs": [{ "text": "Artist" }] },
                                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "UCArtist12345" } }
                                                    }
                                                },
                                                {
                                                    "musicTwoRowItemRenderer": {
                                                        "title": { "runs": [{ "text": "Favorites Mix" }] },
                                                        "subtitle": { "runs": [{ "text": "Playlist" }] },
                                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "VLPLlib12345" } }
                                                    }
                                                }
                                            ]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let albums = parse_library_albums(&body);
        let ids: Vec<&str> = albums.iter().map(|a| a.browse_id.as_str()).collect();
        assert_eq!(ids, ["MPREb_123456", "MPREb_654321"]);
        assert_eq!(albums[0].title, "Kyougen");
        assert_eq!(albums[0].artist, "Ado");
        assert_eq!(albums[0].year.as_deref(), Some("2022"));
        assert_eq!(
            albums[0].artwork_url.as_deref(),
            Some("https://lh3.googleusercontent.com/cov=w512-h512-l90-rj")
        );
        assert_eq!(albums[1].title, "Blue");
        assert_eq!(albums[1].year.as_deref(), Some("1959"));

        assert!(parse_library_albums(&json!({})).is_empty());
        assert!(parse_library_albums(&json!({ "contents": {} })).is_empty());
    }

    #[test]
    fn library_artist_parser_extracts_dedups_and_ignores_other_shelf_items() {
        let body = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "gridRenderer": {
                                            "items": [
                                                {
                                                    "musicTwoRowItemRenderer": {
                                                        "title": { "runs": [{ "text": "Ado" }] },
                                                        "subtitle": { "runs": [{ "text": "Artist" }] },
                                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "UCArtist12345" } }
                                                    }
                                                },
                                                {
                                                    "musicResponsiveListItemRenderer": {
                                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "UCArtist12345" } },
                                                        "flexColumns": [
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Ado duplicate" }] } } },
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Artist" }] } } }
                                                        ]
                                                    }
                                                },
                                                {
                                                    "musicTwoRowItemRenderer": {
                                                        "title": { "runs": [{ "text": "Miles" }] },
                                                        "subtitle": { "runs": [{ "text": "Artist" }] },
                                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "MPLAUCArtist54321" } }
                                                    }
                                                },
                                                {
                                                    "musicResponsiveListItemRenderer": {
                                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "MPLAUCArtist99999" } },
                                                        "flexColumns": [
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Nujabes" }] } } },
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "12 songs" }] } } }
                                                        ]
                                                    }
                                                },
                                                {
                                                    "musicTwoRowItemRenderer": {
                                                        "title": { "runs": [{ "text": "Kyougen" }] },
                                                        "subtitle": { "runs": [{ "text": "Album • Ado • 2022" }] },
                                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_123456" } }
                                                    }
                                                }
                                            ]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let artists = parse_library_artists(&body);
        let ids: Vec<&str> = artists.iter().map(|a| a.browse_id.as_str()).collect();
        assert_eq!(ids, ["UCArtist12345", "UCArtist54321", "UCArtist99999"]);
        assert_eq!(artists[0].name, "Ado");
        assert_eq!(artists[0].subtitle, "Artist");
        assert_eq!(artists[1].name, "Miles");
        assert_eq!(artists[2].name, "Nujabes");

        assert!(parse_library_artists(&json!({})).is_empty());
        assert!(parse_library_artists(&json!({ "contents": {} })).is_empty());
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
