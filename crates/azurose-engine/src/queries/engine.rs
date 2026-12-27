//! The public query API on [`Engine`]: library pages, search, queue pages and small reads.
//!
//! Library queries read the published [`LibraryFeed`] and run their heavy work on the engine
//! runtime's blocking pool; the caller needs no Tokio context and the coordinator task is never
//! involved. The queue, recap, collections, stats and settings reads go through the actor and are
//! answered between two events.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use azurose_core::library_view::LibrarySort;
use azurose_core::listens::RecapSummary;
use azurose_core::{AppSettings, PlayableTrack};
use tokio::sync::oneshot;

use super::cache::{CacheState, LibraryFeed, QueryCache};
use super::pages;
use super::requests::QueryRequest;
use crate::protocol::query::{
    AlbumFilter, AlbumSummary, ArtistFilter, ArtistSummary, CollectionsSnapshot, Page, QueryError,
    QueueItem, QueueSection, ResolvedScope, SearchResults, StatsSnapshot, TrackFilter,
    TrackPlayStat, TrackScope, TrackSummary,
};
use crate::runtime::Engine;

impl Engine {
    /// One page of the album grid, in `sort`, optionally restricted to one artist.
    pub async fn albums_page(
        &self,
        sort: LibrarySort,
        filter: AlbumFilter,
        offset: u32,
        limit: u32,
    ) -> Result<Page<AlbumSummary>, QueryError> {
        self.query_cached(move |cache, feed, cancelled| {
            let (dataset, order, generation) = cache.album_query(feed, sort, cancelled)?;
            run_unless_cancelled(cancelled, || {
                pages::albums_page(&dataset, &order, &filter, feed, offset, limit, generation)
            })
        })
        .await
    }

    /// One page of the artist grid.
    pub async fn artists_page(
        &self,
        sort: LibrarySort,
        filter: ArtistFilter,
        offset: u32,
        limit: u32,
    ) -> Result<Page<ArtistSummary>, QueryError> {
        self.query_cached(move |cache, feed, cancelled| {
            let (dataset, order, generation) = cache.artist_query(feed, sort, cancelled)?;
            run_unless_cancelled(cancelled, || {
                pages::artists_page(&dataset, &order, &filter, offset, limit, generation)
            })
        })
        .await
    }

    /// One page of a track list.
    ///
    /// `sort` orders the `All`, `Album` and `Artist` scopes; a playlist, the liked list and a
    /// smart playlist keep their collection order (see [`TrackScope`]).
    pub async fn tracks_page(
        &self,
        scope: TrackScope,
        sort: LibrarySort,
        filter: TrackFilter,
        offset: u32,
        limit: u32,
    ) -> Result<Page<TrackSummary>, QueryError> {
        self.query_library(move |state, feed| {
            super::pages::tracks_page(state, feed, &scope, sort, &filter, offset, limit)
        })
        .await
    }

    /// Every track of a `scope`, ordered and filtered with its playback source descriptor, for
    /// key-based playback and queue commands (GAP-B1). `sort = None` keeps the scope's natural
    /// order (album stored order, artist albums oldest first, collection order); `Albums` and
    /// `AlbumKeys` carry their own order. Only the resolved `PlayableTrack`s leave the engine; no
    /// track list is sent in from a host.
    pub async fn scope_tracks(
        &self,
        scope: TrackScope,
        sort: Option<LibrarySort>,
        filter: TrackFilter,
    ) -> Result<ResolvedScope, QueryError> {
        self.query_library(move |state, feed| {
            super::scope::scope_tracks(state, feed, &scope, sort, &filter)
        })
        .await
    }

    /// Folds the query and returns capped album/artist/track hits plus matching playlists.
    pub async fn search(&self, query: impl Into<String>) -> Result<SearchResults, QueryError> {
        let query = query.into();
        self.query_cached(move |cache, feed, cancelled| {
            let (dataset, _) = cache.dataset_for(feed, cancelled)?;
            run_unless_cancelled(cancelled, || super::search::search(&dataset, feed, &query))
        })
        .await
    }

    /// Resolves library track ids (`Track.id`, the `TrackSummary::key`) to playable tracks in the
    /// requested order.
    ///
    /// Served from the published library feed, so playback commands never re-read
    /// `library.json`. Ids that no longer exist are skipped; the result may be empty. The work
    /// runs on the engine's blocking pool like every other library query.
    pub async fn tracks_by_keys(&self, keys: &[String]) -> Result<Vec<PlayableTrack>, QueryError> {
        let keys = keys.to_vec();
        self.query_cached(move |cache, feed, cancelled| {
            let (dataset, _) = cache.dataset_for(feed, cancelled)?;
            run_unless_cancelled(cancelled, || {
                keys.iter()
                    .filter_map(|key| dataset.track_positions.get(key).copied())
                    .map(|(album, track)| {
                        PlayableTrack::Local(
                            dataset.albums[album as usize].tracks[track as usize].clone(),
                        )
                    })
                    .collect()
            })
        })
        .await
    }

    /// One album's tracks in stored order, keyed by [`AlbumSummary::key`].
    ///
    /// Served from the published library feed. An unknown key (a stale album row from an older
    /// library generation) yields an empty list, not an error.
    pub async fn album_tracks(
        &self,
        album_key: impl Into<String>,
    ) -> Result<Vec<PlayableTrack>, QueryError> {
        let key = album_key.into();
        self.query_cached(move |cache, feed, cancelled| {
            let (dataset, _) = cache.dataset_for(feed, cancelled)?;
            run_unless_cancelled(cancelled, || {
                let Some(&album) = dataset.album_index.get(&key) else {
                    return Vec::new();
                };
                dataset.albums[album as usize]
                    .tracks
                    .iter()
                    .cloned()
                    .map(PlayableTrack::Local)
                    .collect()
            })
        })
        .await
    }

    /// One page of a queue section; `generation` is the queue revision.
    ///
    /// A queue page returns at most [`MAX_QUEUE_PAGE_LIMIT`](crate::protocol::query::MAX_QUEUE_PAGE_LIMIT)
    /// (500) rows, however large `limit` is; `total` still counts the whole section.
    pub async fn queue_page(
        &self,
        section: QueueSection,
        offset: u32,
        limit: u32,
    ) -> Result<Page<QueueItem>, QueryError> {
        let (reply, rx) = oneshot::channel();
        self.queries
            .send(QueryRequest::Queue {
                section,
                offset,
                limit,
                reply,
            })
            .map_err(|_| QueryError::Closed)?;
        rx.await.map_err(|_| QueryError::Closed)
    }

    /// The summary of a `HistoryCommand::ComputeRecap { request }`, once `RecapReady` arrived.
    ///
    /// `None` before the summary is ready (or after the cache evicted it). The summary is the one
    /// the off-thread recap job computed; asking again does not recompute it.
    pub async fn recap(&self, request: u64) -> Result<Option<RecapSummary>, QueryError> {
        let (reply, rx) = oneshot::channel();
        self.queries
            .send(QueryRequest::Recap { request, reply })
            .map_err(|_| QueryError::Closed)?;
        rx.await.map_err(|_| QueryError::Closed)
    }

    /// The collections plus the generation the snapshot reports.
    ///
    /// The clone of the style/playlist data happens on a blocking thread, never on the actor.
    pub async fn collections(&self) -> Result<CollectionsSnapshot, QueryError> {
        let (reply, rx) = oneshot::channel();
        self.queries
            .send(QueryRequest::Collections { reply })
            .map_err(|_| QueryError::Closed)?;
        let (generation, data) = rx.await.map_err(|_| QueryError::Closed)?;
        let data = self.run_blocking(move || (*data).clone()).await?;
        Ok(CollectionsSnapshot { generation, data })
    }

    /// Test/diagnostic hook: the track a listen is currently open for, if any.
    ///
    /// Not part of the rendering protocol; it lets the engine tests prove that a stopped undo
    /// does not open a listen for a track that is not audible.
    #[doc(hidden)]
    pub async fn active_listen_track(&self) -> Result<Option<String>, QueryError> {
        let (reply, rx) = oneshot::channel();
        self.queries
            .send(QueryRequest::ActiveListen { reply })
            .map_err(|_| QueryError::Closed)?;
        rx.await.map_err(|_| QueryError::Closed)
    }

    /// One cached page of play counters in track-id order, rebuilt only when `stats_generation`
    /// changes.
    pub async fn stats_page(
        &self,
        offset: u32,
        limit: u32,
    ) -> Result<Page<TrackPlayStat>, QueryError> {
        self.query_cached(move |cache, feed, cancelled| {
            let rows = cache.stats_rows_for(feed, cancelled)?;
            run_unless_cancelled(cancelled, || {
                let total = rows.len() as u32;
                let start = (offset as usize).min(rows.len());
                let end = start.saturating_add(limit as usize).min(rows.len());
                Page {
                    items: rows[start..end].to_vec(),
                    offset,
                    total,
                    generation: feed.stats_generation,
                }
            })
        })
        .await
    }

    /// The play stats as track-id-ordered rows plus the generation the snapshot reports.
    pub async fn stats(&self) -> Result<StatsSnapshot, QueryError> {
        let (reply, rx) = oneshot::channel();
        self.queries
            .send(QueryRequest::Stats { reply })
            .map_err(|_| QueryError::Closed)?;
        let (generation, stats) = rx.await.map_err(|_| QueryError::Closed)?;
        let rows = self
            .run_blocking(move || {
                let mut rows: Vec<TrackPlayStat> = stats
                    .tracks
                    .iter()
                    .map(|(track_id, stat)| TrackPlayStat {
                        track_id: track_id.clone(),
                        plays: stat.count.max(0) as u32,
                        last_played_ms: stat.last,
                    })
                    .collect();
                rows.sort_by(|a, b| a.track_id.cmp(&b.track_id));
                rows
            })
            .await?;
        Ok(StatsSnapshot { generation, rows })
    }

    /// How many listens the history store holds.
    ///
    /// This is the count a clear-history confirmation must name: every listen `ClearListens`
    /// deletes, not the number of distinct tracks in the stats rows.
    pub async fn listens_count(&self) -> Result<u32, QueryError> {
        let (reply, rx) = oneshot::channel();
        self.queries
            .send(QueryRequest::ListensCount { reply })
            .map_err(|_| QueryError::Closed)?;
        rx.await.map_err(|_| QueryError::Closed)
    }

    /// The UI-state entries (GAP-U1) as `(key, JSON text)` pairs sorted by key.
    ///
    /// Values are the JSON text stored under each `ui.` key in `settings.extra`, so a host
    /// round-trips them through [`Command::Settings(UpdateUiState)`] without knowing the typed
    /// settings shape.
    pub async fn ui_state(&self) -> Result<Vec<(String, String)>, QueryError> {
        let (reply, rx) = oneshot::channel();
        self.queries
            .send(QueryRequest::UiState { reply })
            .map_err(|_| QueryError::Closed)?;
        rx.await.map_err(|_| QueryError::Closed)
    }

    /// The coordinator's live settings.
    ///
    /// The actor answers with a clone of the same `AppSettings` it uses for playback and that
    /// every `Settings::Saved` event describes. Unlike reading `native-settings.json`, this is
    /// never one revision behind the announced event, and it keeps the `extra` keys and PEQ
    /// profiles a newer build stored even when this host only knows the stable fields.
    pub async fn settings(&self) -> Result<AppSettings, QueryError> {
        let (reply, rx) = oneshot::channel();
        self.queries
            .send(QueryRequest::Settings { reply })
            .map_err(|_| QueryError::Closed)?;
        rx.await.map_err(|_| QueryError::Closed)
    }

    /// Runs one library query against the published feed, on the engine's blocking pool.
    ///
    /// The work does not run on the caller's runtime: a query is safe to drive from a host
    /// executor (or from a plain thread with `block_on`) even when this engine owns the only Tokio
    /// runtime in the process.
    ///
    /// A dropped future leaves a cancellation flag set. A blocking task that has not started yet
    /// checks the flag once and returns without doing any work, so a page the host superseded
    /// (after a newer event it re-queried) costs nothing. A feed that was already replaced between
    /// the load and the hand-off is also reloaded in favour of the newest one before spawning.
    async fn query_cached<T, F>(&self, f: F) -> Result<T, QueryError>
    where
        T: Send + 'static,
        F: FnOnce(&QueryCache, &LibraryFeed, &AtomicBool) -> Option<T> + Send + 'static,
    {
        let feed = self.feed.load();
        let newest = self.feed.load();
        let feed = if newest.feed_id > feed.feed_id {
            newest
        } else {
            feed
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        let guard = Cancellation(Arc::clone(&cancelled));
        let cache = Arc::clone(&self.query_cache);
        let result = self
            .handle
            .spawn_blocking(move || {
                run_unless_cancelled(&cancelled, || f(&cache, &feed, &cancelled)).flatten()
            })
            .await
            .map_err(|_| QueryError::Failed)?;
        drop(guard);
        result.ok_or(QueryError::Cancelled)
    }

    async fn query_library<T, F>(&self, f: F) -> Result<T, QueryError>
    where
        T: Send + 'static,
        F: FnOnce(&mut CacheState, &LibraryFeed) -> T + Send + 'static,
    {
        self.query_cached(move |cache, feed, cancelled| {
            let mut state = cache.write();
            // Check again once the lock is ours: a page dropped while queued behind a
            // 25 000-track sort must not run after it anyway.
            run_unless_cancelled(cancelled, move || f(&mut state, feed))
        })
        .await
    }

    /// Runs `f` on the engine's blocking pool. Used by the actor-read queries, which copy a small
    /// payload; a host's runtime context is never required.
    async fn run_blocking<T, F>(&self, f: F) -> Result<T, QueryError>
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
    {
        self.handle
            .spawn_blocking(f)
            .await
            .map_err(|_| QueryError::Failed)
    }
}

/// Sets `cancelled` when the query future is dropped (including a host that abandons a page after
/// a newer event). The blocking task holds the flag; see [`Engine::query_cached`].
struct Cancellation(Arc<AtomicBool>);

impl Drop for Cancellation {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Runs `f` unless the query was cancelled before the blocking task got to start it.
fn run_unless_cancelled<T>(cancelled: &AtomicBool, f: impl FnOnce() -> T) -> Option<T> {
    if cancelled.load(Ordering::Relaxed) {
        None
    } else {
        Some(f())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_query_cancels_work_that_has_not_started() {
        let cancelled = Arc::new(AtomicBool::new(false));
        let guard = Cancellation(Arc::clone(&cancelled));
        drop(guard);

        let mut ran = false;
        let result = run_unless_cancelled(&cancelled, || {
            ran = true;
            7
        });
        assert_eq!(result, None);
        assert!(!ran, "cancelled blocking work must not run");

        // A live query still runs.
        let live = AtomicBool::new(false);
        let mut ran = false;
        let result = run_unless_cancelled(&live, || {
            ran = true;
            7
        });
        assert_eq!(result, Some(7));
        assert!(ran);
    }
}
