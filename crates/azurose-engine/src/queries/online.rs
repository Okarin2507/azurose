//! Online lookups answered as engine queries (GAP-B2, GAP-B3 path read, GAP-B4 preview).
//!
//! The searches are plain async reads, not commands: a picker awaits the candidate list it
//! opened for, exactly like the paged library queries. All network and blocking work runs on the
//! engine's blocking pool (`Handle::spawn_blocking`); dropping the returned future sets the
//! cancellation flag the providers poll. The merge/preview helpers are pure so tests never touch
//! the network: the live paths call the shared `azurose-online` resolvers, the tests call the
//! helpers with fixtures.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use azurose_core::Album;
use azurose_online::artwork_lookup::{
    ArtworkProviders, ArtworkQuery, CoverCandidate, FetchCoverError,
};
use azurose_online::lyrics_lookup::{
    FetchLyricsError, LyricCandidate, LyricQuery, OnlineLyricsResolver,
};
use azurose_online::playlist_import::{
    LocalTrackRef, RemotePlaylist, RemotePlaylistSource, fetch_remote_playlist, match_remote_tracks,
    parse_playlist_url,
};

use crate::protocol::query::{
    LinkImportSource, MatchedRemoteTrack, OnlineCoverCandidate, OnlineLookupError,
    OnlineLyricCandidate, OnlineLyricsQuery, PlaylistLinkImportError, QueryError,
    RemotePlaylistPreview, UnmatchedRemoteTrack,
};
use crate::protocol::types::ArtistPictureInfo;
use crate::runtime::Engine;

#[cfg(test)]
mod tests;

/// Most lyric candidates one search returns to a host. The providers already rank and trim their
/// lists; this only bounds the payload a picker has to hold.
const MAX_LYRIC_CANDIDATES: usize = 100;

/// Sets the shared cancellation flag when the query future is dropped (a picker that reopened or
/// closed supersedes its search, like a dropped library page).
struct CancelOnDrop(Arc<AtomicBool>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Engine {
    /// Searches every enabled lyrics provider for one track's metadata (GAP-B2, the lyric picker
    /// and the "Search online" button). Candidates come back best-first: synced before plain, a
    /// provider's best before the rest, then LRCLIB, NetEase, KuGou, Lyrics.ovh (the iced
    /// picker's order). A search where every provider answered with nothing is `Ok(vec![])`;
    /// errors surface only when nothing was found at all.
    pub async fn search_online_lyrics(
        &self,
        query: OnlineLyricsQuery,
    ) -> Result<Vec<OnlineLyricCandidate>, OnlineLookupError> {
        let online_query = LyricQuery::normalized(
            &query.title,
            &query.artist,
            &query.album,
            query.duration_s,
        );
        if !online_query.is_valid() {
            return Err(OnlineLookupError::InvalidQuery);
        }
        let settings = self
            .settings()
            .await
            .map_err(|_| OnlineLookupError::Cancelled)?;
        let providers = azurose_online::lyrics_lookup::LyricProviders::from_settings(&settings);
        if !providers.any_enabled() {
            return Err(OnlineLookupError::Disabled);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let _guard = CancelOnDrop(Arc::clone(&cancel));
        self.handle
            .spawn_blocking(move || {
                let resolver = OnlineLyricsResolver::shared_resolver();
                let mut slots: Vec<(usize, Result<Vec<LyricCandidate>, FetchLyricsError>)> =
                    Vec::new();
                std::thread::scope(|scope| {
                    let mut handles = Vec::new();
                    if providers.lrclib {
                        let (q, c, r) = (&online_query, &cancel, resolver);
                        handles.push(scope.spawn(move || (0, r.search_lrclib(q, c))));
                    }
                    if providers.netease {
                        let (q, c, r) = (&online_query, &cancel, resolver);
                        handles.push(scope.spawn(move || (1, r.search_netease(q, c))));
                    }
                    if providers.kugou {
                        let (q, c, r) = (&online_query, &cancel, resolver);
                        handles.push(scope.spawn(move || (2, r.search_kugou(q, c))));
                    }
                    if providers.lyrics_ovh {
                        let (q, c, r) = (&online_query, &cancel, resolver);
                        handles.push(scope.spawn(move || (3, r.search_lyrics_ovh(q, c))));
                    }
                    for handle in handles {
                        slots.push(
                            handle
                                .join()
                                .unwrap_or((usize::MAX, Err(FetchLyricsError::Network))),
                        );
                    }
                });
                slots.sort_by_key(|(index, _)| *index);
                merge_lyric_candidates(slots.into_iter().map(|(_, res)| res).collect())
            })
            .await
            .map_err(|_| OnlineLookupError::Network)?
    }

    /// Searches the enabled artwork providers for one album's covers (GAP-B2, the cover picker).
    /// Candidates stay in provider order (iTunes, Deezer, MusicBrainz, Discogs), best first
    /// within a provider. No match anywhere is `Ok(vec![])`; errors surface only when nothing
    /// was found at all.
    pub async fn search_online_album_covers(
        &self,
        artist: String,
        album: String,
    ) -> Result<Vec<OnlineCoverCandidate>, OnlineLookupError> {
        let Some(query) = ArtworkQuery::from_metadata(&artist, &album, "") else {
            return Err(OnlineLookupError::InvalidQuery);
        };
        let settings = self
            .settings()
            .await
            .map_err(|_| OnlineLookupError::Cancelled)?;
        let resolver = azurose_online::artwork_lookup::shared_resolver();
        let providers = ArtworkProviders::from_settings(&settings);
        resolver.set_providers(providers.clone());
        if !providers.any_enabled() {
            return Err(OnlineLookupError::Disabled);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let _guard = CancelOnDrop(Arc::clone(&cancel));
        self.handle
            .spawn_blocking(move || {
                let mut slots: Vec<(usize, Result<Vec<CoverCandidate>, FetchCoverError>)> =
                    Vec::new();
                std::thread::scope(|scope| {
                    let mut handles = Vec::new();
                    if providers.itunes {
                        let (q, c, r) = (&query, &cancel, &resolver);
                        handles.push(scope.spawn(move || (0, r.itunes_candidates(q, c))));
                    }
                    if providers.deezer {
                        let (q, c, r) = (&query, &cancel, &resolver);
                        handles.push(scope.spawn(move || (1, r.deezer_candidates(q, c))));
                    }
                    if providers.musicbrainz {
                        let (q, c, r) = (&query, &cancel, &resolver);
                        handles.push(scope.spawn(move || (2, r.musicbrainz_candidates(q, c))));
                    }
                    if providers.effective_discogs_token().is_some() {
                        let (q, c, r) = (&query, &cancel, &resolver);
                        handles.push(scope.spawn(move || (3, r.discogs_candidates(q, c))));
                    }
                    for handle in handles {
                        slots.push(
                            handle
                                .join()
                                .unwrap_or((usize::MAX, Err(FetchCoverError::Network))),
                        );
                    }
                });
                slots.sort_by_key(|(index, _)| *index);
                merge_cover_candidates(slots.into_iter().map(|(_, res)| res).collect())
            })
            .await
            .map_err(|_| OnlineLookupError::Network)?
    }

    /// The picture currently resolved for one artist (GAP-B3), custom before auto-fetched.
    ///
    /// The input is canonicalized with the 1.0 `artist_key` (trim + Unicode lowercase only), so
    /// the display name and the [`ArtistSummary::key`](crate::protocol::query::ArtistSummary::key)
    /// a host already holds address the same `artists/{a_,c_}<sha256(key)>.jpg` file — never a
    /// diacritic-folded name, which would orphan every 1.0.0 picture.
    pub async fn artist_picture(
        &self,
        artist_key: String,
    ) -> Result<Option<ArtistPictureInfo>, QueryError> {
        let key = azurose_core::library_view::artist_key(&artist_key);
        self.handle
            .spawn_blocking(move || {
                azurose_core::artist_images::resolve_artist_image_path(&key).map(|(path, custom)| {
                    ArtistPictureInfo {
                        artist_key: key.clone(),
                        path: path.to_string_lossy().into_owned(),
                        custom,
                    }
                })
            })
            .await
            .map_err(|_| QueryError::Failed)
    }

    /// Fetches one public Spotify / YouTube Music playlist link and matches its tracks against
    /// the published library (GAP-B4): the preview a dialog shows before creating the playlist.
    /// The URL is validated before any network work, so a malformed link fails fast.
    pub async fn preview_playlist_link_import(
        &self,
        url: String,
    ) -> Result<RemotePlaylistPreview, PlaylistLinkImportError> {
        parse_playlist_url(&url)?;
        let albums = Arc::clone(&self.feed.load().albums);
        self.handle
            .spawn_blocking(move || {
                let remote = fetch_remote_playlist(&url)?;
                let local = local_track_refs(&albums);
                Ok(preview_from_remote(&remote, &local))
            })
            .await
            .map_err(|_| PlaylistLinkImportError::Network)?
    }
}

/// Merges one search per lyrics provider into the picker's candidate list.
///
/// Input order is provider order (LRCLIB, NetEase, KuGou, Lyrics.ovh). Candidates are deduped by
/// id (first provider wins) and sorted synced-first, best-first, then provider order — the iced
/// picker's preselection order. With no candidate at all: a cancellation wins, then rate-limit,
/// then network; every other outcome (all providers answered, none matched) is an empty list.
pub(crate) fn merge_lyric_candidates(
    results: Vec<Result<Vec<LyricCandidate>, FetchLyricsError>>,
) -> Result<Vec<OnlineLyricCandidate>, OnlineLookupError> {
    let mut errors: Vec<FetchLyricsError> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<OnlineLyricCandidate> = Vec::new();
    for result in results {
        match result {
            Ok(candidates) => {
                for cand in candidates {
                    if seen.insert(cand.id.clone()) {
                        out.push(OnlineLyricCandidate::from(&cand));
                    }
                }
            }
            Err(err) => errors.push(err),
        }
    }
    if out.is_empty() {
        return match empty_lyrics_outcome(&errors) {
            // Every provider answered and none matched: an empty list, not an error.
            OnlineLookupError::NotFound => Ok(Vec::new()),
            err => Err(err),
        };
    }
    out.sort_by_key(|cand| {
        let synced_rank = usize::from(!cand.synced);
        let best_rank = usize::from(!cand.best);
        let provider_rank = match cand.source.as_str() {
            "LRCLIB" => 0,
            "NetEase" => 1,
            "KuGou" => 2,
            _ => 3,
        };
        (synced_rank, best_rank, provider_rank)
    });
    out.truncate(MAX_LYRIC_CANDIDATES);
    Ok(out)
}

/// The outcome of a lyric search that found nothing: an error only when a provider failure
/// explains the miss, otherwise the empty list the picker renders as "no lyrics found".
fn empty_lyrics_outcome(errors: &[FetchLyricsError]) -> OnlineLookupError {
    if errors
        .iter()
        .any(|e| matches!(e, FetchLyricsError::Cancelled))
    {
        OnlineLookupError::Cancelled
    } else if errors
        .iter()
        .any(|e| matches!(e, FetchLyricsError::RateLimited))
    {
        OnlineLookupError::RateLimited
    } else if errors
        .iter()
        .any(|e| matches!(e, FetchLyricsError::Network))
    {
        OnlineLookupError::Network
    } else {
        // Every provider answered (or was not asked) and none matched.
        OnlineLookupError::NotFound
    }
}

/// Merges one candidate list per artwork provider (iTunes, Deezer, MusicBrainz, Discogs, in that
/// order). Deduped by thumbnail URL, order preserved. With no candidate: cancellation, then
/// busy/rate-limit, then network, then a rejected Discogs token (its provider is not usable)
/// explains the miss; every other outcome is an empty list.
pub(crate) fn merge_cover_candidates(
    results: Vec<Result<Vec<CoverCandidate>, FetchCoverError>>,
) -> Result<Vec<OnlineCoverCandidate>, OnlineLookupError> {
    let mut errors: Vec<FetchCoverError> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<OnlineCoverCandidate> = Vec::new();
    for result in results {
        match result {
            Ok(candidates) => {
                for cand in candidates {
                    if seen.insert(cand.thumb_url.clone()) {
                        out.push(OnlineCoverCandidate {
                            title: cand.title,
                            artist: cand.artist,
                            year: cand.year,
                            thumb_url: cand.thumb_url,
                            full_urls: cand.full_urls,
                            source: cand.source.to_owned(),
                            best: cand.best,
                        });
                    }
                }
            }
            Err(err) => errors.push(err),
        }
    }
    if !out.is_empty() {
        return Ok(out);
    }
    let outcome = if errors
        .iter()
        .any(|e| matches!(e, FetchCoverError::Cancelled))
    {
        OnlineLookupError::Cancelled
    } else if errors
        .iter()
        .any(|e| matches!(e, FetchCoverError::Busy))
    {
        OnlineLookupError::RateLimited
    } else if errors
        .iter()
        .any(|e| matches!(e, FetchCoverError::Network))
    {
        OnlineLookupError::Network
    } else if errors
        .iter()
        .any(|e| matches!(e, FetchCoverError::Unauthorized))
    {
        OnlineLookupError::Disabled
    } else {
        OnlineLookupError::NotFound
    };
    match outcome {
        // Every provider answered and none matched: an empty list, not an error.
        OnlineLookupError::NotFound => Ok(Vec::new()),
        err => Err(err),
    }
}

impl From<&LyricCandidate> for OnlineLyricCandidate {
    fn from(cand: &LyricCandidate) -> Self {
        Self {
            id: cand.id.clone(),
            title: cand.title.clone(),
            artist: cand.artist.clone(),
            album: cand.album.clone(),
            duration_s: cand.duration_s,
            text: cand.best_text().map(str::to_owned),
            synced: cand.is_synced(),
            instrumental: cand.instrumental,
            source: cand.source.to_owned(),
            best: cand.best,
        }
    }
}

impl From<azurose_online::playlist_import::PlaylistImportError> for PlaylistLinkImportError {
    fn from(err: azurose_online::playlist_import::PlaylistImportError) -> Self {
        use azurose_online::playlist_import::PlaylistImportError as Online;
        match err {
            Online::InvalidUrl => Self::InvalidUrl,
            Online::NotFoundOrPrivate => Self::NotFoundOrPrivate,
            Online::EmptyPlaylist => Self::EmptyPlaylist,
            Online::Network => Self::Network,
            Online::Parse => Self::Parse,
        }
    }
}

/// The local tracks a playlist-link preview matches against, in library order.
pub(crate) fn local_track_refs(albums: &[Album]) -> Vec<LocalTrackRef> {
    albums
        .iter()
        .flat_map(|album| {
            album.tracks.iter().map(|track| LocalTrackRef {
                id: track.id.clone(),
                title: track.title.clone(),
                artist: track.artist.clone(),
                album: track.album.clone(),
                duration_s: track.duration,
            })
        })
        .collect()
}

/// Builds the GAP-B4 preview from an already-fetched remote playlist (pure; the network fetch
/// stays in [`Engine::preview_playlist_link_import`]).
pub(crate) fn preview_from_remote(
    remote: &RemotePlaylist,
    local: &[LocalTrackRef],
) -> RemotePlaylistPreview {
    let report = match_remote_tracks(&remote.tracks, local);
    RemotePlaylistPreview {
        source: match remote.source {
            RemotePlaylistSource::Spotify => LinkImportSource::Spotify,
            RemotePlaylistSource::YouTubeMusic => LinkImportSource::YouTubeMusic,
        },
        name: remote.name.clone(),
        matched: report
            .matched
            .into_iter()
            .map(|hit| MatchedRemoteTrack {
                remote_title: hit.remote_title,
                remote_artist: hit.remote_artist,
                local_track_id: hit.local_track_id,
                local_title: hit.local_title,
                local_artist: hit.local_artist,
            })
            .collect(),
        unmatched: report
            .unmatched
            .into_iter()
            .map(|track| UnmatchedRemoteTrack {
                title: track.title,
                artist: track.artist,
                album: track.album,
                duration_s: track.duration_s,
            })
            .collect(),
    }
}
