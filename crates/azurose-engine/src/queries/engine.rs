//! The public query API on [`Engine`]: library pages, search, queue pages and small reads.
//!
//! Library queries read the published [`LibraryFeed`] and run their heavy work on a blocking
//! thread of the caller's runtime; the coordinator task is never involved. The queue, recap,
//! collections and stats reads go through the actor and are answered between two events.

use std::sync::Arc;

use azurose_core::library_view::LibrarySort;
use azurose_core::listens::RecapSummary;
use tokio::sync::oneshot;

use super::cache::{CacheState, LibraryFeed};
use super::pages;
use super::requests::QueryRequest;
use crate::protocol::query::{
    AlbumFilter, AlbumSummary, ArtistSummary, CollectionsSnapshot, Page, QueryError, QueueItem,
    QueueSection, SearchResults, StatsSnapshot, TrackPlayStat, TrackScope, TrackSummary,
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
        self.query_library(move |state, feed| {
            let dataset = state.dataset(feed);
            let order = state.album_order(feed, sort);
            pages::albums_page(
                &dataset,
                &order,
                &filter,
                offset,
                limit,
                state.library_generation(),
            )
        })
        .await
    }

    /// One page of the artist grid.
    pub async fn artists_page(
        &self,
        sort: LibrarySort,
        offset: u32,
        limit: u32,
    ) -> Result<Page<ArtistSummary>, QueryError> {
        self.query_library(move |state, feed| {
            let dataset = state.dataset(feed);
            let order = state.artist_order(feed, sort);
            pages::artists_page(&dataset, &order, offset, limit, state.library_generation())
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
        offset: u32,
        limit: u32,
    ) -> Result<Page<TrackSummary>, QueryError> {
        self.query_library(move |state, feed| {
            pages::tracks_page(state, feed, &scope, sort, offset, limit)
        })
        .await
    }

    /// Folds the query and returns capped album/artist/track hits plus matching playlists.
    pub async fn search(&self, query: impl Into<String>) -> Result<SearchResults, QueryError> {
        let query = query.into();
        self.query_library(move |state, feed| {
            let dataset = state.dataset(feed);
            pages::search(&dataset, feed, &query)
        })
        .await
    }

    /// One page of a queue section; `generation` is the queue revision.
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
        let data = run_blocking(move || (*data).clone()).await?;
        Ok(CollectionsSnapshot { generation, data })
    }

    /// The play stats as track-id-ordered rows plus the generation the snapshot reports.
    pub async fn stats(&self) -> Result<StatsSnapshot, QueryError> {
        let (reply, rx) = oneshot::channel();
        self.queries
            .send(QueryRequest::Stats { reply })
            .map_err(|_| QueryError::Closed)?;
        let (generation, stats) = rx.await.map_err(|_| QueryError::Closed)?;
        let rows = run_blocking(move || {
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

    /// Runs one library query against the published feed, on a blocking thread.
    async fn query_library<T, F>(&self, f: F) -> Result<T, QueryError>
    where
        T: Send + 'static,
        F: FnOnce(&mut CacheState, &LibraryFeed) -> T + Send + 'static,
    {
        let feed = self.feed.load();
        let cache = Arc::clone(&self.query_cache);
        run_blocking(move || {
            let mut state = cache.lock();
            f(&mut state, &feed)
        })
        .await
    }
}

async fn run_blocking<T, F>(f: F) -> Result<T, QueryError>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| QueryError::Failed)
}
