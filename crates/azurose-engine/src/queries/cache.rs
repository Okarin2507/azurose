//! The published library feed and the query-side cache derived from it.
//!
//! [`LibraryFeed`] is what the coordinator publishes before emitting a library, collections or
//! stats event. [`QueryCache`] turns a feed into pages: it builds a
//! [`Dataset`](super::dataset) once per library generation, memoises sorted orders per (library
//! generation, stats generation, sort key) and keeps the folded search index for the current
//! generation.
//!
//! A `Library::Changed` bump that carries the same album slice (a failed reorder still reloads)
//! keeps the dataset: only a new `Arc<[Album]>` rebuilds it. A play (new play stats) drops only
//! the played/plays orders, so a name-sorted page never re-sorts 25 000 tracks because a track
//! finished.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use azurose_core::library_view::{
    LibrarySort, sort_albums, sort_artists, sort_track_positions, sort_tracks,
};
use azurose_core::{Album, CollectionsData, PlayStats};

use super::dataset::{Dataset, TrackPos};

/// One consistent snapshot of everything a library query reads.
///
/// Published by the coordinator before the event that changed it; cloned by the `Engine` with
/// plain `Arc` clones, never by copying 20 000 tracks.
#[derive(Clone)]
pub(crate) struct LibraryFeed {
    pub(crate) albums: Arc<[Album]>,
    pub(crate) library_generation: u64,
    pub(crate) stats: Arc<PlayStats>,
    pub(crate) stats_generation: u64,
    pub(crate) collections: Arc<CollectionsData>,
}

impl LibraryFeed {
    /// The empty feed every engine starts with (generation 0, no albums).
    pub(crate) fn empty() -> Self {
        Self {
            albums: Arc::from(Vec::new()),
            library_generation: 0,
            stats: Arc::new(PlayStats::default()),
            stats_generation: 0,
            collections: Arc::new(CollectionsData::default()),
        }
    }
}

/// The shared slot the coordinator publishes the feed into and queries read from.
pub(crate) struct FeedCell(Mutex<Arc<LibraryFeed>>);

impl FeedCell {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self(Mutex::new(Arc::new(LibraryFeed::empty()))))
    }

    pub(crate) fn load(&self) -> Arc<LibraryFeed> {
        Arc::clone(&self.0.lock().unwrap_or_else(|p| p.into_inner()))
    }

    pub(crate) fn publish(&self, feed: Arc<LibraryFeed>) {
        *self.0.lock().unwrap_or_else(|p| p.into_inner()) = feed;
    }
}

/// The query-side cache. One per engine; every entry is derived from a [`LibraryFeed`].
pub(crate) struct QueryCache(Mutex<CacheState>);

impl QueryCache {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self(Mutex::new(CacheState::default())))
    }

    /// Locks the cache. Every caller runs inside `spawn_blocking`, so the lock never sits on a
    /// runtime worker while a 25 000-track sort runs.
    pub(crate) fn lock(&self) -> MutexGuard<'_, CacheState> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// The derived state: one dataset plus the orders computed for it.
pub(crate) struct CacheState {
    dataset: Arc<Dataset>,
    /// The newest library generation this cache has seen; every page carries it.
    library_generation: u64,
    orders: Orders,
}

impl Default for CacheState {
    fn default() -> Self {
        Self {
            dataset: Arc::new(Dataset::build(Arc::from(Vec::new()))),
            library_generation: 0,
            orders: Orders::default(),
        }
    }
}

/// Memoised orders with the stats generation each was computed for.
#[derive(Default)]
struct Orders {
    albums: HashMap<LibrarySort, (u64, Arc<[u32]>)>,
    artists: HashMap<LibrarySort, (u64, Arc<[u32]>)>,
    tracks: HashMap<LibrarySort, (u64, Arc<[TrackPos]>)>,
}

impl CacheState {
    /// The newest library generation this cache has seen.
    pub(crate) fn library_generation(&self) -> u64 {
        self.library_generation
    }

    /// The dataset for this feed, built (off the actor; the caller holds the cache lock in a
    /// blocking task) when the library changed. A feed older than the cache is ignored: a page
    /// may be newer than the request that asked for it, never older than an event a host saw.
    pub(crate) fn dataset(&mut self, feed: &LibraryFeed) -> Arc<Dataset> {
        if feed.library_generation > self.library_generation {
            self.library_generation = feed.library_generation;
            if !Arc::ptr_eq(&self.dataset.albums, &feed.albums) {
                self.dataset = Arc::new(Dataset::build(Arc::clone(&feed.albums)));
                self.orders = Orders::default();
            }
        }
        self.prune_orders(feed.stats_generation);
        Arc::clone(&self.dataset)
    }

    /// Drops the orders whose play stats moved; the name/date orders stay valid.
    fn prune_orders(&mut self, stats_generation: u64) {
        self.orders
            .albums
            .retain(|sort, (generation, _)| !sort.uses_stats() || *generation == stats_generation);
        self.orders
            .artists
            .retain(|sort, (generation, _)| !sort.uses_stats() || *generation == stats_generation);
        self.orders
            .tracks
            .retain(|sort, (generation, _)| !sort.uses_stats() || *generation == stats_generation);
    }

    /// The album order for `sort`, computed once per (library generation, stats generation).
    pub(crate) fn album_order(&mut self, feed: &LibraryFeed, sort: LibrarySort) -> Arc<[u32]> {
        if let Some((generation, order)) = self.orders.albums.get(&sort)
            && (!sort.uses_stats() || *generation == feed.stats_generation)
        {
            return Arc::clone(order);
        }
        let order: Arc<[u32]> = sort_albums(&self.dataset.albums, sort, &feed.stats)
            .into_iter()
            .map(|i| i as u32)
            .collect::<Vec<_>>()
            .into();
        self.orders
            .albums
            .insert(sort, (feed.stats_generation, Arc::clone(&order)));
        order
    }

    /// The artist order for `sort`.
    pub(crate) fn artist_order(&mut self, feed: &LibraryFeed, sort: LibrarySort) -> Arc<[u32]> {
        if let Some((generation, order)) = self.orders.artists.get(&sort)
            && (!sort.uses_stats() || *generation == feed.stats_generation)
        {
            return Arc::clone(order);
        }
        let order: Arc<[u32]> = sort_artists(
            &self.dataset.artists,
            &self.dataset.albums,
            sort,
            &feed.stats,
        )
        .into_iter()
        .map(|i| i as u32)
        .collect::<Vec<_>>()
        .into();
        self.orders
            .artists
            .insert(sort, (feed.stats_generation, Arc::clone(&order)));
        order
    }

    /// The whole-library track order for `sort`.
    pub(crate) fn track_order(&mut self, feed: &LibraryFeed, sort: LibrarySort) -> Arc<[TrackPos]> {
        if let Some((generation, order)) = self.orders.tracks.get(&sort)
            && (!sort.uses_stats() || *generation == feed.stats_generation)
        {
            return Arc::clone(order);
        }
        let order: Arc<[TrackPos]> = sort_tracks(&self.dataset.albums, sort, &feed.stats).into();
        self.orders
            .tracks
            .insert(sort, (feed.stats_generation, Arc::clone(&order)));
        order
    }

    /// Orders a subset of positions like the whole-library track order (album/artist scopes).
    pub(crate) fn sort_subset(
        &self,
        feed: &LibraryFeed,
        positions: &mut [TrackPos],
        sort: LibrarySort,
    ) {
        sort_track_positions(&self.dataset.albums, positions, sort, &feed.stats);
    }
}

#[cfg(test)]
impl CacheState {
    /// Builds a cache state directly around one library generation (unit tests).
    pub(crate) fn for_tests(albums: Arc<[Album]>, generation: u64) -> Self {
        Self {
            dataset: Arc::new(Dataset::build(albums)),
            library_generation: generation,
            orders: Orders::default(),
        }
    }
}
