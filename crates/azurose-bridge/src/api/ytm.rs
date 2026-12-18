//! YouTube Music queries, commands and auth actions (WP10.2).
//!
//! Every browse/search/detail call is an async engine query (`Engine::ytm_*`): network work runs on
//! the engine's blocking pool and artwork crosses as URLs or cached local paths, never raw bytes.
//! Queue calls wrap tracks in `PlayableTrack::YouTubeMusic`, so YouTube Music items stay out of the
//! local library, collections and backups (D-30). Auth commands are fire-and-forget; state arrives
//! through the snapshot and `Event::Ytm`.

pub mod dto;

pub use dto::*;

use std::path::PathBuf;

use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::ytm as ytm_command;
use azurose_engine::protocol::types::RedactedString;

use crate::api::engine::{BridgeError, engine, send_or_closed};

impl From<azurose_engine::protocol::query_ytm::YtmQueryError> for BridgeError {
    fn from(err: azurose_engine::protocol::query_ytm::YtmQueryError) -> Self {
        use azurose_engine::protocol::query_ytm::YtmQueryError;
        use crate::api::engine::BridgeErrorCode;
        let message = err.to_string();
        match err {
            YtmQueryError::Closed => Self::engine_closed(),
            YtmQueryError::Failed => Self::new(
                BridgeErrorCode::QueryFailed,
                "the query task failed (see native-error.log)",
            ),
            YtmQueryError::Cancelled => Self::new(
                BridgeErrorCode::QueryCancelled,
                "the query was superseded before it ran",
            ),
            YtmQueryError::InvalidArgument(_) => Self::invalid(message),
            YtmQueryError::Disabled => Self::new(BridgeErrorCode::YtmDisabled, message),
            YtmQueryError::NotSignedIn => Self::new(BridgeErrorCode::YtmNotSignedIn, message),
            YtmQueryError::AuthExpired => Self::new(BridgeErrorCode::YtmAuthExpired, message),
            YtmQueryError::Offline(_) => Self::new(BridgeErrorCode::YtmOffline, message),
            YtmQueryError::Transient(_)
            | YtmQueryError::Permanent(_)
            | YtmQueryError::Parse(_) => Self::new(BridgeErrorCode::OnlineFailed, message),
            YtmQueryError::Unsupported => Self::new(BridgeErrorCode::YtmUnsupported, message),
        }
    }
}

fn send_ytm_command(command: ytm_command::Command) -> Result<(), BridgeError> {
    send_or_closed(&engine()?, Command::Ytm(command))
}

// ---------------------------------------------------------------------------------------------
// Auth and settings commands
// ---------------------------------------------------------------------------------------------

/// Probes the YouTube Music tool status (`Ytm::ProbeTools`); the result arrives as `Event::Ytm`.
pub fn ytm_probe_tools() -> Result<(), BridgeError> {
    send_ytm_command(ytm_command::Command::ProbeTools)
}

/// Imports a Netscape cookies.txt file (`Ytm::ImportCookiesFile`).
pub fn ytm_import_cookies_file(path: String) -> Result<(), BridgeError> {
    send_ytm_command(ytm_command::Command::ImportCookiesFile(PathBuf::from(path)))
}

/// Imports a raw `Cookie:` header (`Ytm::ImportCookiesHeader`).
pub fn ytm_import_cookies_header(raw: String) -> Result<(), BridgeError> {
    send_ytm_command(ytm_command::Command::ImportCookiesHeader(
        RedactedString::new(raw),
    ))
}

/// Imports cookies from the first source with a signed-in YouTube session.
pub fn ytm_import_cookies_browser(
    sources: Vec<YtmBrowserSourceDto>,
) -> Result<(), BridgeError> {
    if sources.is_empty() {
        return Err(BridgeError::invalid("no browser source given"));
    }
    let sources = sources
        .into_iter()
        .map(YtmBrowserSourceDto::into_core)
        .collect::<Result<Vec<_>, _>>()?;
    send_ytm_command(ytm_command::Command::ImportCookiesBrowser(sources))
}

/// Signs out of YouTube Music (`Ytm::SignOut`).
pub fn ytm_sign_out() -> Result<(), BridgeError> {
    send_ytm_command(ytm_command::Command::SignOut)
}

/// Dismisses the re-auth notice (`Ytm::DismissReauthNotice`).
pub fn ytm_dismiss_reauth_notice() -> Result<(), BridgeError> {
    send_ytm_command(ytm_command::Command::DismissReauthNotice)
}

/// Starts radio / up-next from `track` (`Ytm::StartRadio`).
pub fn ytm_start_radio(track: YtmTrackDto) -> Result<(), BridgeError> {
    let track = track.into_core()?;
    send_ytm_command(ytm_command::Command::StartRadio(track))
}

/// Fullscreen Now Playing opened/closed: look up the current track's music video.
pub fn ytm_set_video_view(open: bool) -> Result<(), BridgeError> {
    send_ytm_command(ytm_command::Command::SetVideoView(open))
}

/// Cover / Video toggle: turning video off keeps the music video's audio playing.
pub fn ytm_set_video_active(on: bool) -> Result<(), BridgeError> {
    send_ytm_command(ytm_command::Command::SetVideoActive(on))
}

// ---------------------------------------------------------------------------------------------
// Queries and actions
// ---------------------------------------------------------------------------------------------

/// Whether the running engine was compiled with YouTube Music support.
pub fn ytm_compiled() -> bool {
    engine().map(|engine| engine.ytm_compiled()).unwrap_or(false)
}

/// One page of the YouTube Music Home feed.
pub async fn ytm_home(continuation: Option<String>) -> Result<YtmFeedDto, BridgeError> {
    Ok(engine()?.ytm_home(continuation).await?.into())
}

/// One page of the YouTube Music Explore feed.
pub async fn ytm_explore(continuation: Option<String>) -> Result<YtmFeedDto, BridgeError> {
    Ok(engine()?.ytm_explore(continuation).await?.into())
}

/// The signed-in YouTube Music library (playlists, saved albums/artists, liked songs).
///
/// `albums` and `artists` are always empty until WP10.2c adds the `InnertubeClient` parsers for
/// those library shelves.
pub async fn ytm_library() -> Result<YtmLibraryDto, BridgeError> {
    Ok(engine()?.ytm_library().await?.into())
}

/// Searches YouTube Music, or continues a previous search page.
pub async fn ytm_search(
    query: String,
    filter: YtmSearchFilter,
    continuation: Option<String>,
) -> Result<YtmSearchResultsDto, BridgeError> {
    Ok(engine()?
        .ytm_search(query, filter.into(), continuation)
        .await?
        .into())
}

/// One album detail page.
pub async fn ytm_album_detail(browse_id: String) -> Result<YtmCollectionDetailDto, BridgeError> {
    Ok(engine()?.ytm_album_detail(browse_id).await?.into())
}

/// One playlist detail page (or its next continuation page).
pub async fn ytm_playlist_detail(
    playlist_id: String,
    continuation: Option<String>,
) -> Result<YtmCollectionDetailDto, BridgeError> {
    Ok(engine()?
        .ytm_playlist_detail(playlist_id, continuation)
        .await?
        .into())
}

/// One artist detail page.
pub async fn ytm_artist_detail(browse_id: String) -> Result<YtmArtistDetailDto, BridgeError> {
    Ok(engine()?.ytm_artist_detail(browse_id).await?.into())
}

/// Likes or unlikes one video in the signed-in YouTube Music account.
pub async fn ytm_set_like_status(video_id: String, liked: bool) -> Result<(), BridgeError> {
    Ok(engine()?.ytm_set_like_status(video_id, liked).await?)
}

/// Detects desktop browsers whose cookies can be imported (empty off Linux).
pub async fn ytm_detect_browsers() -> Result<Vec<YtmBrowserSourceDto>, BridgeError> {
    let sources = engine()?.ytm_detect_browsers().await?;
    Ok(sources.iter().map(Into::into).collect())
}

/// Opens a validated YouTube Music watch URL in the desktop browser (Linux only).
pub async fn ytm_open_in_browser(video_id: String) -> Result<(), BridgeError> {
    Ok(engine()?.ytm_open_in_browser(video_id).await?)
}

/// Plays YouTube Music tracks as the queue source (never the local library).
pub async fn ytm_play_tracks(
    tracks: Vec<YtmTrackDto>,
    start_index: u32,
    source_title: String,
) -> Result<(), BridgeError> {
    let core_tracks = tracks
        .into_iter()
        .map(YtmTrackDto::into_core)
        .collect::<Result<Vec<_>, _>>()?;
    let start_index = usize::try_from(start_index)
        .map_err(|_| BridgeError::invalid("the start index is too large"))?;
    if core_tracks.is_empty() {
        return Err(BridgeError::invalid("no YouTube Music tracks to play"));
    }
    if start_index >= core_tracks.len() {
        return Err(BridgeError::invalid(
            "the start index is past the end of the tracks",
        ));
    }
    Ok(engine()?
        .ytm_play_tracks(core_tracks, start_index, source_title)
        .await?)
}

/// Inserts one YouTube Music track at the front of the user "Play next" section.
pub async fn ytm_play_next(track: YtmTrackDto) -> Result<(), BridgeError> {
    Ok(engine()?.ytm_play_next(track.into_core()?).await?)
}

/// Appends one YouTube Music track to the end of the user "Play next" section.
pub async fn ytm_add_to_queue(track: YtmTrackDto) -> Result<(), BridgeError> {
    Ok(engine()?.ytm_add_to_queue(track.into_core()?).await?)
}
