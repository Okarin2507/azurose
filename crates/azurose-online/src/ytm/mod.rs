//! YouTube Music discovery (`InnertubeClient`), URL parser, `yt-dlp` stream resolution,
//! and cookie / `SAPISIDHASH` authentication.

pub mod auth;
pub mod browser;
pub mod innertube;
pub mod models;
pub mod music_video;
mod shared;
pub mod stream;
pub mod video_stream;

pub use auth::{LoadedYtmAuth, YtmAuthStore, sapisidhash_header, sapisidhash_header_now, sha1_hex};
pub use browser::{
    BrowserDetection, BrowserInstall, YtmBrowser, YtmBrowserSource, cookies_from_browser_arg,
    detect_browsers,
};
pub use innertube::{
    InnertubeClient, YtmLyricsResult, YtmTimedLyrics, download_ytm_artwork_bytes, fetch_playlist_tracks, fetch_watch_track,
    open_ytm_watch_in_browser, search_tracks, ytm_watch_url,
};
pub use models::*;
pub use music_video::YtmMusicVideo;
pub use shared::{
    PlayableTrack, YTM_ART_EDGE, YTM_ART_MAX_CACHE_BYTES, YtmTrack, prune_ytm_art_lru,
    resolve_ytm_art_path, save_ytm_art, ytm_art_dest_path, ytm_card_art_path,
};
pub use video_stream::{ResolvedVideoStream, resolve_music_video};
pub use stream::{
    StreamResolver, StreamUrlCache, YtDlpResolver, check_ytdlp_tools, classify_ytdlp_stderr,
    format_selector_for_quality, parse_ytdlp_json, validate_googlevideo_https_url,
};
