//! YouTube Music queries and playback helpers on [`Engine`].
//!
//! Every network call runs on the engine runtime's blocking pool (`Handle::spawn_blocking`) with
//! the coordinator's current `YtmAuthContext` looked up through the actor, so a host never needs
//! a Tokio context of its own and never sees cookie material. When Innertube rejects the session
//! (`YtmError::AuthExpired`) the query reports `Command::Ytm(ReportAuthExpired)` with the epoch it
//! used so the coordinator can drop a stale session and announce the re-auth notice.
//!
//! The queue helpers only wrap tracks in `PlayableTrack::YouTubeMusic`: YouTube Music items stay
//! out of the local library, collections and backups by construction (D-30).

use azurose_core::{YtmBrowserSource, YtmTrack};

use crate::protocol::query_ytm::{
    YtmArtistDetail, YtmCollectionDetail, YtmFeed, YtmLibrary, YtmQueryError, YtmSearchFilter,
    YtmSearchResults,
};
use crate::runtime::Engine;

#[cfg(feature = "ytm")]
use super::requests::QueryRequest;
#[cfg(feature = "ytm")]
use super::ytm_convert::{
    artist_detail_from_online, classify_ytm_result, collection_from_online, feed_from_online,
    online_filter, search_from_online,
};
#[cfg(feature = "ytm")]
use azurose_core::PlayableTrack;
#[cfg(feature = "ytm")]
use crate::protocol::command::transport::Command as TransportCommand;
#[cfg(feature = "ytm")]
use crate::protocol::command::{Command, ytm as ytm_command};
#[cfg(feature = "ytm")]
use crate::protocol::types::{SourceDescriptor, SourceKind};
#[cfg(feature = "ytm")]
use azurose_online::ytm::{InnertubeClient, YtmAuthContext, YtmError};

/// Merges the liked-songs, playlists, saved-albums and saved-artists results of
/// [`Engine::ytm_library`].
///
/// An `AuthExpired` failure from any fetch takes precedence over every other error, so the
/// expired session is reported to the coordinator (`ReportAuthExpired`) instead of being
/// swallowed by another branch's failure. A non-auth failure of the albums or artists shelf
/// degrades to an empty list (logged at debug level) so a temporary endpoint hiccup never blanks
/// the whole library; liked-song and playlist errors still propagate. Public only so integration
/// tests can exercise this precedence without network access.
#[cfg(feature = "ytm")]
#[doc(hidden)]
pub fn merge_ytm_library_results(
    liked_result: Result<(Vec<YtmTrack>, Option<String>), YtmError>,
    playlists_result: Result<Vec<azurose_online::ytm::YtmPlaylistCard>, YtmError>,
    albums_result: Result<Vec<azurose_online::ytm::YtmAlbumCard>, YtmError>,
    artists_result: Result<Vec<azurose_online::ytm::YtmArtistCard>, YtmError>,
) -> Result<YtmLibrary, YtmError> {
    let auth_expired = |err: Option<&YtmError>| err.is_some_and(YtmError::is_auth_expired);
    if auth_expired(liked_result.as_ref().err())
        || auth_expired(playlists_result.as_ref().err())
        || auth_expired(albums_result.as_ref().err())
        || auth_expired(artists_result.as_ref().err())
    {
        return Err(YtmError::AuthExpired);
    }
    let (liked_songs, liked_continuation) = liked_result?;
    let playlists = playlists_result?;
    let albums = match albums_result {
        Ok(albums) => albums,
        Err(err) => {
            tracing::debug!(error = %err, "YouTube Music library albums unavailable; using an empty list");
            Vec::new()
        }
    };
    let artists = match artists_result {
        Ok(artists) => artists,
        Err(err) => {
            tracing::debug!(error = %err, "YouTube Music library artists unavailable; using an empty list");
            Vec::new()
        }
    };
    Ok(YtmLibrary {
        playlists: playlists
            .into_iter()
            .map(super::ytm_convert::playlist_card_from_online)
            .collect(),
        albums: albums
            .into_iter()
            .map(super::ytm_convert::album_card_from_online)
            .collect(),
        artists: artists
            .into_iter()
            .map(super::ytm_convert::artist_card_from_online)
            .collect(),
        liked_songs,
        liked_continuation,
    })
}

#[cfg(feature = "ytm")]
fn validate_video_id(video_id: &str) -> Result<(), YtmQueryError> {
    if azurose_core::is_valid_video_id(video_id) {
        Ok(())
    } else {
        Err(YtmQueryError::InvalidArgument(
            "invalid YouTube video id".to_owned(),
        ))
    }
}

impl Engine {
    /// Whether this build includes YouTube Music support.
    pub fn ytm_compiled(&self) -> bool {
        cfg!(feature = "ytm")
    }

    #[cfg(feature = "ytm")]
    async fn ytm_auth_context(&self) -> Result<(Option<YtmAuthContext>, u64), YtmQueryError> {
        let (reply, rx) = tokio::sync::oneshot::channel();
        self.queries
            .send(QueryRequest::YtmAuth { reply })
            .map_err(|_| YtmQueryError::Closed)?;
        rx.await.map_err(|_| YtmQueryError::Closed)
    }

    #[cfg(feature = "ytm")]
    fn finish_ytm_result<T>(
        &self,
        result: Result<T, YtmError>,
        auth_epoch: u64,
    ) -> Result<T, YtmQueryError> {
        let (report, outcome) = classify_ytm_result(result, auth_epoch);
        if let Some((auth_epoch, reason)) = report {
            let _ = self.send(Command::Ytm(ytm_command::Command::ReportAuthExpired {
                auth_epoch,
                reason,
            }));
        }
        outcome
    }

    #[cfg(feature = "ytm")]
    async fn run_ytm_query<T, F>(
        &self,
        require_sign_in: bool,
        work: F,
    ) -> Result<T, YtmQueryError>
    where
        T: Send + 'static,
        F: FnOnce(Option<&YtmAuthContext>) -> Result<T, YtmError> + Send + 'static,
    {
        let (auth, auth_epoch) = self.ytm_auth_context().await?;
        if require_sign_in && auth.is_none() {
            return Err(YtmQueryError::NotSignedIn);
        }
        let result = self
            .handle
            .spawn_blocking(move || work(auth.as_ref()))
            .await
            .map_err(|_| YtmQueryError::Failed)?;
        self.finish_ytm_result(result, auth_epoch)
    }

    /// One page of the YouTube Music Home feed.
    #[cfg(feature = "ytm")]
    pub async fn ytm_home(&self, continuation: Option<String>) -> Result<YtmFeed, YtmQueryError> {
        let feed = self
            .run_ytm_query(false, move |auth| {
                InnertubeClient::shared().fetch_home(continuation.as_deref(), auth)
            })
            .await?;
        Ok(feed_from_online(feed))
    }

    /// One page of the YouTube Music Explore feed.
    #[cfg(feature = "ytm")]
    pub async fn ytm_explore(
        &self,
        continuation: Option<String>,
    ) -> Result<YtmFeed, YtmQueryError> {
        let feed = self
            .run_ytm_query(false, move |auth| {
                InnertubeClient::shared().fetch_explore(continuation.as_deref(), auth)
            })
            .await?;
        Ok(feed_from_online(feed))
    }

    /// The signed-in YouTube Music library: playlists, saved albums/artists and liked songs.
    ///
    /// Liked songs, playlists, saved albums and saved artists are fetched in parallel. An
    /// `AuthExpired` from any branch reports the expired session; a non-auth failure of the
    /// albums or artists shelf degrades to an empty list so a temporary endpoint hiccup never
    /// blanks the whole library, while liked-song and playlist errors propagate.
    #[cfg(feature = "ytm")]
    pub async fn ytm_library(&self) -> Result<YtmLibrary, YtmQueryError> {
        self.run_ytm_query(true, move |auth| {
            let Some(auth) = auth else {
                return Err(YtmError::AuthExpired);
            };
            const YTM_LIBRARY_THREAD_STACK_BYTES: usize = 4 * 1024 * 1024;
            let client = InnertubeClient::shared();
            let (liked_result, playlists_result, albums_result, artists_result) =
                std::thread::scope(|scope| {
                    let playlists = std::thread::Builder::new()
                        .name("ytm-lib-playlists".to_owned())
                        .stack_size(YTM_LIBRARY_THREAD_STACK_BYTES)
                        .spawn_scoped(scope, || client.fetch_library_playlists(auth));
                    let albums = std::thread::Builder::new()
                        .name("ytm-lib-albums".to_owned())
                        .stack_size(YTM_LIBRARY_THREAD_STACK_BYTES)
                        .spawn_scoped(scope, || client.fetch_library_albums(auth));
                    let artists = std::thread::Builder::new()
                        .name("ytm-lib-artists".to_owned())
                        .stack_size(YTM_LIBRARY_THREAD_STACK_BYTES)
                        .spawn_scoped(scope, || client.fetch_library_artists(auth));
                    let liked = client.fetch_liked_songs_page(None, auth);
                    let playlists = match playlists {
                        Ok(handle) => handle.join().unwrap_or_else(|_| {
                            Err(YtmError::Transient(
                                "library playlists task failed".to_owned(),
                            ))
                        }),
                        Err(_) => client.fetch_library_playlists(auth),
                    };
                    let albums = match albums {
                        Ok(handle) => handle.join().unwrap_or_else(|_| {
                            Err(YtmError::Transient(
                                "library albums task failed".to_owned(),
                            ))
                        }),
                        Err(_) => client.fetch_library_albums(auth),
                    };
                    let artists = match artists {
                        Ok(handle) => handle.join().unwrap_or_else(|_| {
                            Err(YtmError::Transient(
                                "library artists task failed".to_owned(),
                            ))
                        }),
                        Err(_) => client.fetch_library_artists(auth),
                    };
                    (liked, playlists, albums, artists)
                });
            merge_ytm_library_results(
                liked_result,
                playlists_result,
                albums_result,
                artists_result,
            )
        })
        .await
    }

    /// Search YouTube Music (or continue a previous search page).
    #[cfg(feature = "ytm")]
    pub async fn ytm_search(
        &self,
        query: String,
        filter: YtmSearchFilter,
        continuation: Option<String>,
    ) -> Result<YtmSearchResults, YtmQueryError> {
        let filter = online_filter(filter);
        let results = self
            .run_ytm_query(false, move |auth| {
                let client = InnertubeClient::shared();
                match continuation
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    Some(token) => client.search_continuation(token, filter, auth),
                    None => client.search(&query, filter, auth),
                }
            })
            .await?;
        Ok(search_from_online(results))
    }

    /// One album's detail page (tracks, metadata, artwork URL).
    #[cfg(feature = "ytm")]
    pub async fn ytm_album_detail(
        &self,
        browse_id: String,
    ) -> Result<YtmCollectionDetail, YtmQueryError> {
        let trimmed = browse_id.trim().to_owned();
        if trimmed.is_empty() {
            return Err(YtmQueryError::InvalidArgument(
                "album browse id is required".to_owned(),
            ));
        }
        let detail = self
            .run_ytm_query(false, move |auth| {
                InnertubeClient::shared().fetch_collection_page(&trimmed, None, auth)
            })
            .await?;
        Ok(collection_from_online(detail))
    }

    /// One playlist detail page, or the next page of tracks with `continuation`.
    #[cfg(feature = "ytm")]
    pub async fn ytm_playlist_detail(
        &self,
        playlist_id: String,
        continuation: Option<String>,
    ) -> Result<YtmCollectionDetail, YtmQueryError> {
        let trimmed = playlist_id.trim().to_owned();
        if trimmed.is_empty() {
            return Err(YtmQueryError::InvalidArgument(
                "playlist id is required".to_owned(),
            ));
        }
        let detail = self
            .run_ytm_query(false, move |auth| {
                InnertubeClient::shared().fetch_collection_page(
                    &trimmed,
                    continuation.as_deref(),
                    auth,
                )
            })
            .await?;
        Ok(collection_from_online(detail))
    }

    /// One artist's detail page (songs, albums and singles).
    #[cfg(feature = "ytm")]
    pub async fn ytm_artist_detail(
        &self,
        browse_id: String,
    ) -> Result<YtmArtistDetail, YtmQueryError> {
        let trimmed = browse_id.trim().to_owned();
        if trimmed.is_empty() {
            return Err(YtmQueryError::InvalidArgument(
                "artist browse id is required".to_owned(),
            ));
        }
        let detail = self
            .run_ytm_query(false, move |auth| {
                InnertubeClient::shared().fetch_artist(&trimmed, auth)
            })
            .await?;
        Ok(artist_detail_from_online(detail))
    }

    /// Likes or unlikes one video in the signed-in YouTube Music account.
    #[cfg(feature = "ytm")]
    pub async fn ytm_set_like_status(
        &self,
        video_id: String,
        liked: bool,
    ) -> Result<(), YtmQueryError> {
        validate_video_id(&video_id)?;
        self.run_ytm_query(true, move |auth| {
            let Some(auth) = auth else {
                return Err(YtmError::AuthExpired);
            };
            InnertubeClient::shared().set_like_status(&video_id, liked, auth)
        })
        .await
    }

    /// Detects desktop browsers whose cookies can be imported (empty off Linux).
    #[cfg(feature = "ytm")]
    pub async fn ytm_detect_browsers(&self) -> Result<Vec<YtmBrowserSource>, YtmQueryError> {
        let detection = self
            .handle
            .spawn_blocking(azurose_online::ytm::detect_browsers)
            .await
            .map_err(|_| YtmQueryError::Failed)?;
        Ok(detection.sources)
    }

    /// Opens a validated YouTube Music watch URL in the desktop browser (Linux and Windows).
    #[cfg(feature = "ytm")]
    pub async fn ytm_open_in_browser(&self, video_id: String) -> Result<(), YtmQueryError> {
        validate_video_id(&video_id)?;
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        {
            let result = self
                .handle
                .spawn_blocking(move || {
                    azurose_online::ytm::open_ytm_watch_in_browser(&video_id)
                })
                .await
                .map_err(|_| YtmQueryError::Failed)?;
            self.finish_ytm_result(result, 0)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            Err(YtmQueryError::Unsupported)
        }
    }

    /// Plays a list of YouTube Music tracks as the queue source (never the local library).
    #[cfg(feature = "ytm")]
    pub async fn ytm_play_tracks(
        &self,
        tracks: Vec<YtmTrack>,
        start_index: usize,
        source_title: String,
    ) -> Result<(), YtmQueryError> {
        if tracks.is_empty() {
            return Err(YtmQueryError::InvalidArgument(
                "no YouTube Music tracks to play".to_owned(),
            ));
        }
        if start_index >= tracks.len() {
            return Err(YtmQueryError::InvalidArgument(
                "the start index is past the end of the tracks".to_owned(),
            ));
        }
        for track in &tracks {
            validate_video_id(&track.video_id)?;
        }
        let start = u32::try_from(start_index)
            .map_err(|_| YtmQueryError::InvalidArgument("the start index is too large".to_owned()))?;
        let title = source_title.trim();
        let source = SourceDescriptor {
            kind: SourceKind::Ytm,
            title: (!title.is_empty()).then(|| title.to_owned()),
            key: None,
        };
        let playable = tracks
            .into_iter()
            .map(PlayableTrack::YouTubeMusic)
            .collect();
        self.send_ytm_transport(TransportCommand::PlaySource {
            source,
            tracks: playable,
            start: Some(start),
            shuffle: None,
        })
    }

    /// Inserts one YouTube Music track at the front of the user "Play next" section.
    #[cfg(feature = "ytm")]
    pub async fn ytm_play_next(&self, track: YtmTrack) -> Result<(), YtmQueryError> {
        validate_video_id(&track.video_id)?;
        self.send_ytm_transport(TransportCommand::InsertPlayNext(vec![
            PlayableTrack::YouTubeMusic(track),
        ]))
    }

    /// Appends one YouTube Music track to the end of the user "Play next" section.
    #[cfg(feature = "ytm")]
    pub async fn ytm_add_to_queue(&self, track: YtmTrack) -> Result<(), YtmQueryError> {
        validate_video_id(&track.video_id)?;
        self.send_ytm_transport(TransportCommand::InsertIntoQueue(vec![
            PlayableTrack::YouTubeMusic(track),
        ]))
    }

    /// Resolves (and caches on demand into `ytm-art/`) the local cover path for a `ytm:<videoId>`
    /// track key. Returns `Ok(None)` if the key is invalid or artwork could not be fetched.
    #[cfg(feature = "ytm")]
    pub async fn ytm_track_cover_path(
        &self,
        track_key: &str,
    ) -> Result<Option<String>, YtmQueryError> {
        let Some(video_id) = track_key.strip_prefix("ytm:") else {
            return Ok(None);
        };
        if !azurose_core::is_valid_video_id(video_id) {
            return Ok(None);
        }
        let video_id = video_id.to_owned();
        let cached_vid = video_id.clone();
        let cached = self
            .handle
            .spawn_blocking(move || azurose_online::ytm::resolve_ytm_art_path(&cached_vid, true))
            .await
            .map_err(|_| YtmQueryError::Failed)?;
        if let Some(path) = cached {
            return Ok(Some(path.to_string_lossy().into_owned()));
        }
        let (reply, rx) = tokio::sync::oneshot::channel();
        let artwork_url = if self
            .queries
            .send(QueryRequest::YtmArtworkUrl {
                track_key: track_key.to_owned(),
                reply,
            })
            .is_ok()
        {
            rx.await.ok().flatten()
        } else {
            None
        };
        let path = self
            .handle
            .spawn_blocking(move || {
                crate::handlers::ytm::download_and_cache_ytm_art(&video_id, artwork_url.as_deref())
            })
            .await
            .map_err(|_| YtmQueryError::Failed)?;
        Ok(path.map(|p| p.to_string_lossy().into_owned()))
    }

    #[cfg(feature = "ytm")]
    fn send_ytm_transport(&self, command: TransportCommand) -> Result<(), YtmQueryError> {
        if self.send(Command::Transport(command)) {
            Ok(())
        } else {
            Err(YtmQueryError::Closed)
        }
    }
}

/// Disabled stubs: a build without the `ytm` feature keeps the query surface callable.
#[cfg(not(feature = "ytm"))]
impl Engine {
    pub async fn ytm_home(&self, _continuation: Option<String>) -> Result<YtmFeed, YtmQueryError> {
        Err(YtmQueryError::Disabled)
    }

    pub async fn ytm_explore(
        &self,
        _continuation: Option<String>,
    ) -> Result<YtmFeed, YtmQueryError> {
        Err(YtmQueryError::Disabled)
    }

    pub async fn ytm_library(&self) -> Result<YtmLibrary, YtmQueryError> {
        Err(YtmQueryError::Disabled)
    }

    pub async fn ytm_search(
        &self,
        _query: String,
        _filter: YtmSearchFilter,
        _continuation: Option<String>,
    ) -> Result<YtmSearchResults, YtmQueryError> {
        Err(YtmQueryError::Disabled)
    }

    pub async fn ytm_album_detail(
        &self,
        _browse_id: String,
    ) -> Result<YtmCollectionDetail, YtmQueryError> {
        Err(YtmQueryError::Disabled)
    }

    pub async fn ytm_playlist_detail(
        &self,
        _playlist_id: String,
        _continuation: Option<String>,
    ) -> Result<YtmCollectionDetail, YtmQueryError> {
        Err(YtmQueryError::Disabled)
    }

    pub async fn ytm_artist_detail(
        &self,
        _browse_id: String,
    ) -> Result<YtmArtistDetail, YtmQueryError> {
        Err(YtmQueryError::Disabled)
    }

    pub async fn ytm_set_like_status(
        &self,
        _video_id: String,
        _liked: bool,
    ) -> Result<(), YtmQueryError> {
        Err(YtmQueryError::Disabled)
    }

    pub async fn ytm_detect_browsers(&self) -> Result<Vec<YtmBrowserSource>, YtmQueryError> {
        Err(YtmQueryError::Disabled)
    }

    pub async fn ytm_open_in_browser(&self, _video_id: String) -> Result<(), YtmQueryError> {
        Err(YtmQueryError::Disabled)
    }

    pub async fn ytm_play_tracks(
        &self,
        _tracks: Vec<YtmTrack>,
        _start_index: usize,
        _source_title: String,
    ) -> Result<(), YtmQueryError> {
        Err(YtmQueryError::Disabled)
    }

    pub async fn ytm_play_next(&self, _track: YtmTrack) -> Result<(), YtmQueryError> {
        Err(YtmQueryError::Disabled)
    }

    pub async fn ytm_add_to_queue(&self, _track: YtmTrack) -> Result<(), YtmQueryError> {
        Err(YtmQueryError::Disabled)
    }

    pub async fn ytm_track_cover_path(
        &self,
        _track_key: &str,
    ) -> Result<Option<String>, YtmQueryError> {
        Ok(None)
    }
}
