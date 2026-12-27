//! The published library feed and the query-side cache derived from it.
//!
//! [`LibraryFeed`] is what the coordinator publishes before emitting a library, collections or
//! stats event. [`QueryCache`] turns a feed into pages: it builds a
//! [`Dataset`](super::dataset) once per library generation, memoises sorted orders per (library
//! generation, stats generation, sort key), memoises smart-playlist evaluations per (library
//! generation, stats generation, collections generation, smart id, local day) and keeps the folded
//! search index for the current generation.
//!
//! A `Library::Changed` bump that carries the same album slice (a failed reorder still reloads)
//! keeps the dataset: only a new `Arc<[Album]>` rebuilds it. A play (new play stats) drops only
//! the played/plays orders, so a name-sorted page never re-sorts 25 000 tracks because a track
//! finished.
//!
//! Every feed carries one monotonic `feed_id`, bumped on every publish. The cache remembers the
//! newest id it has seen: a query that captured an older feed (it started before the event, or its
//! task runs late) computes its answer but never prunes or replaces the entries derived from the
//! newer feed.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock, RwLockWriteGuard};

use azurose_core::library_view::{
    LibrarySort, sort_albums, sort_artists, sort_track_positions, sort_tracks,
};
use azurose_core::listens::time::local_day_number;
use azurose_core::{Album, CollectionsData, PlayStats, SmartPlaylistData, SmartPlaylists};

use super::dataset::{Dataset, TrackPos};
use crate::protocol::query::TrackPlayStat;

/// One consistent snapshot of everything a library query reads.
///
/// Published by the coordinator before the event that changed it; cloned by the `Engine` with
/// plain `Arc` clones, never by copying 20 000 tracks.
#[derive(Clone)]
pub(crate) struct LibraryFeed {
    /// Monotonic publish counter: every feed is newer than the feed it replaced.
    pub(crate) feed_id: u64,
    pub(crate) albums: Arc<[Album]>,
    pub(crate) library_generation: u64,
    pub(crate) stats: Arc<PlayStats>,
    pub(crate) stats_generation: u64,
    pub(crate) collections: Arc<CollectionsData>,
    pub(crate) collections_generation: u64,
}

impl LibraryFeed {
    /// The empty feed every engine starts with (generation 0, no albums).
    pub(crate) fn empty() -> Self {
        Self {
            feed_id: 0,
            albums: Arc::from(Vec::new()),
            library_generation: 0,
            stats: Arc::new(PlayStats::default()),
            stats_generation: 0,
            collections: Arc::new(CollectionsData::default()),
            collections_generation: 0,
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
///
/// Uses an `RwLock` so warm concurrent reads grab immutable `Arc`s and drop the lock before
/// running filtering, search, or DTO construction.
pub(crate) struct QueryCache(RwLock<CacheState>);

impl QueryCache {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self(RwLock::new(CacheState::default())))
    }

    /// Exclusive access for cache misses and multi-step helpers (`tracks_page`, `scope_tracks`).
    /// Every caller runs inside `spawn_blocking`, so the lock never sits on a runtime worker.
    pub(crate) fn write(&self) -> RwLockWriteGuard<'_, CacheState> {
        self.0.write().unwrap_or_else(|p| p.into_inner())
    }

    /// Returns the immutable `(dataset, library_generation)` for `feed`, dropping the lock
    /// before the caller filters, searches, or builds DTOs. Returns `None` if `cancelled` fires
    /// before the write fallback runs.
    pub(crate) fn dataset_for(
        &self,
        feed: &LibraryFeed,
        cancelled: &AtomicBool,
    ) -> Option<(Arc<Dataset>, u64)> {
        {
            let state = self.0.read().unwrap_or_else(|p| p.into_inner());
            if let Some(hit) = state.cached_dataset(feed) {
                return Some(hit);
            }
        }
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let mut state = self.write();
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let dataset = state.dataset(feed);
        Some((dataset, state.library_generation()))
    }

    /// Returns `(dataset, album_order, library_generation)` with a read-first fast path.
    pub(crate) fn album_query(
        &self,
        feed: &LibraryFeed,
        sort: LibrarySort,
        cancelled: &AtomicBool,
    ) -> Option<(Arc<Dataset>, Arc<[u32]>, u64)> {
        {
            let state = self.0.read().unwrap_or_else(|p| p.into_inner());
            if let (Some((dataset, generation)), Some(order)) =
                (state.cached_dataset(feed), state.cached_album_order(feed, sort))
            {
                return Some((dataset, order, generation));
            }
        }
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let mut state = self.write();
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let dataset = state.dataset(feed);
        let order = state.album_order(feed, sort);
        Some((dataset, order, state.library_generation()))
    }

    /// Returns `(dataset, artist_order, library_generation)` with a read-first fast path.
    pub(crate) fn artist_query(
        &self,
        feed: &LibraryFeed,
        sort: LibrarySort,
        cancelled: &AtomicBool,
    ) -> Option<(Arc<Dataset>, Arc<[u32]>, u64)> {
        {
            let state = self.0.read().unwrap_or_else(|p| p.into_inner());
            if let (Some((dataset, generation)), Some(order)) =
                (state.cached_dataset(feed), state.cached_artist_order(feed, sort))
            {
                return Some((dataset, order, generation));
            }
        }
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let mut state = self.write();
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let dataset = state.dataset(feed);
        let order = state.artist_order(feed, sort);
        Some((dataset, order, state.library_generation()))
    }

    /// Returns the sorted play-stats slice for `feed` with a read-first fast path.
    pub(crate) fn stats_rows_for(
        &self,
        feed: &LibraryFeed,
        cancelled: &AtomicBool,
    ) -> Option<Arc<[TrackPlayStat]>> {
        {
            let state = self.0.read().unwrap_or_else(|p| p.into_inner());
            if let Some(rows) = state.cached_stats_rows(feed) {
                return Some(rows);
            }
        }
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let mut state = self.write();
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        Some(state.stats_rows(feed))
    }

    /// Evicts the folded search index if unused for `max_idle` without blocking active queries.
    pub(crate) fn evict_idle_search_index(&self, max_idle: std::time::Duration) -> bool {
        let Ok(state) = self.0.try_read() else {
            return false;
        };
        state.dataset.evict_search_index_if_idle(max_idle)
    }
}

/// The derived state: one dataset plus the orders computed for it.
pub(crate) struct CacheState {
    dataset: Arc<Dataset>,
    /// The newest library generation this cache has seen; every page carries it.
    library_generation: u64,
    /// The newest `LibraryFeed::feed_id` seen. Feeds older than this never prune or replace
    /// derived entries (a slow query must not roll the cache back).
    latest_feed_id: u64,
    orders: Orders,
    /// Smart-playlist evaluations, keyed by the state they were computed from.
    smart: HashMap<SmartOrderKey, Arc<[TrackPos]>>,
    /// Cached sorted play-stats table, keyed by `stats_generation`.
    sorted_stats: Option<(u64, Arc<[TrackPlayStat]>)>,
    #[cfg(test)]
    smart_evaluations: usize,
}

impl Default for CacheState {
    fn default() -> Self {
        Self {
            dataset: Arc::new(Dataset::build(Arc::from(Vec::new()))),
            library_generation: 0,
            latest_feed_id: 0,
            orders: Orders::default(),
            smart: HashMap::new(),
            sorted_stats: None,
            #[cfg(test)]
            smart_evaluations: 0,
        }
    }
}

impl CacheState {
    /// Returns the sorted play-stats slice for `feed`, rebuilding only when `stats_generation`
    /// advances. Avoids cloning and sorting the whole stats table on every paged read.
    pub(crate) fn stats_rows(&mut self, feed: &LibraryFeed) -> Arc<[TrackPlayStat]> {
        fn build_rows(feed: &LibraryFeed) -> Arc<[TrackPlayStat]> {
            let mut rows: Vec<TrackPlayStat> = feed
                .stats
                .tracks
                .iter()
                .map(|(track_id, stat)| TrackPlayStat {
                    track_id: track_id.clone(),
                    plays: stat.count.max(0) as u32,
                    last_played_ms: stat.last,
                })
                .collect();
            rows.sort_by(|a, b| a.track_id.cmp(&b.track_id));
            Arc::from(rows)
        }

        if let Some((cached_gen, rows)) = &self.sorted_stats {
            if *cached_gen == feed.stats_generation {
                return Arc::clone(rows);
            }
            if feed.stats_generation < *cached_gen {
                // Stale feed: compute without overwriting the newer cached table.
                return build_rows(feed);
            }
        }
        let arc = build_rows(feed);
        self.sorted_stats = Some((feed.stats_generation, Arc::clone(&arc)));
        arc
    }
}

/// One smart-playlist evaluation. Any input that can change the result is in the key: the library
/// (track set/order), plays, collections (liked ids), the playlist itself and the local day (the
/// `random` sort is seeded per day; `within` rules count days from "now").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct SmartOrderKey {
    library_generation: u64,
    stats_generation: u64,
    collections_generation: u64,
    playlist: i64,
    local_day: i64,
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

    fn is_feed_warm(&self, feed: &LibraryFeed) -> bool {
        feed.feed_id <= self.latest_feed_id && feed.library_generation <= self.library_generation
    }

    fn cached_dataset(&self, feed: &LibraryFeed) -> Option<(Arc<Dataset>, u64)> {
        self.is_feed_warm(feed)
            .then(|| (Arc::clone(&self.dataset), self.library_generation))
    }

    fn cached_album_order(&self, feed: &LibraryFeed, sort: LibrarySort) -> Option<Arc<[u32]>> {
        let (generation, order) = self.orders.albums.get(&sort)?;
        (!sort.uses_stats() || *generation == feed.stats_generation).then(|| Arc::clone(order))
    }

    fn cached_artist_order(&self, feed: &LibraryFeed, sort: LibrarySort) -> Option<Arc<[u32]>> {
        let (generation, order) = self.orders.artists.get(&sort)?;
        (!sort.uses_stats() || *generation == feed.stats_generation).then(|| Arc::clone(order))
    }

    fn cached_stats_rows(&self, feed: &LibraryFeed) -> Option<Arc<[TrackPlayStat]>> {
        let (cached_gen, rows) = self.sorted_stats.as_ref()?;
        (*cached_gen == feed.stats_generation).then(|| Arc::clone(rows))
    }

    /// Records `feed` as seen and reports whether it is older than the newest feed this cache has
    /// already observed.
    fn observe(&mut self, feed: &LibraryFeed) -> bool {
        if feed.feed_id > self.latest_feed_id {
            self.latest_feed_id = feed.feed_id;
            self.prune_orders(feed.stats_generation);
            false
        } else {
            feed.feed_id < self.latest_feed_id
        }
    }

    /// The dataset for this feed, built (off the actor; the caller holds the cache lock in a
    /// blocking task) when the library changed. A feed older than the cache is ignored: a page
    /// may be newer than the request that asked for it, never older than an event a host saw.
    pub(crate) fn dataset(&mut self, feed: &LibraryFeed) -> Arc<Dataset> {
        let stale = self.observe(feed);
        if feed.library_generation > self.library_generation {
            // Build first, then publish the generation: a panicking build must not leave the
            // cache claiming a generation whose dataset it never installed.
            if !Arc::ptr_eq(&self.dataset.albums, &feed.albums) {
                let dataset = Arc::new(Dataset::build(Arc::clone(&feed.albums)));
                self.dataset = dataset;
                self.orders = Orders::default();
                self.smart.clear();
            }
            self.library_generation = feed.library_generation;
        }
        if !stale {
            self.prune_orders(feed.stats_generation);
        }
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

    /// Keeps only the smart orders this feed can still answer for. The playlist set is small, so a
    /// day's entries for the current generation are all the cache needs.
    fn prune_smart(&mut self, feed: &LibraryFeed, local_day: i64) {
        self.smart.retain(|key, _| {
            key.library_generation == feed.library_generation
                && key.stats_generation == feed.stats_generation
                && key.collections_generation == feed.collections_generation
                && key.local_day == local_day
        });
    }

    /// The album order for `sort`, computed once per (library generation, stats generation).
    pub(crate) fn album_order(&mut self, feed: &LibraryFeed, sort: LibrarySort) -> Arc<[u32]> {
        let stale = self.observe(feed);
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
        if !stale {
            self.orders
                .albums
                .insert(sort, (feed.stats_generation, Arc::clone(&order)));
        }
        order
    }

    /// The artist order for `sort`.
    pub(crate) fn artist_order(&mut self, feed: &LibraryFeed, sort: LibrarySort) -> Arc<[u32]> {
        let stale = self.observe(feed);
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
        if !stale {
            self.orders
                .artists
                .insert(sort, (feed.stats_generation, Arc::clone(&order)));
        }
        order
    }

    /// The whole-library track order for `sort`.
    pub(crate) fn track_order(&mut self, feed: &LibraryFeed, sort: LibrarySort) -> Arc<[TrackPos]> {
        let stale = self.observe(feed);
        if let Some((generation, order)) = self.orders.tracks.get(&sort)
            && (!sort.uses_stats() || *generation == feed.stats_generation)
        {
            return Arc::clone(order);
        }
        let order: Arc<[TrackPos]> = sort_tracks(&self.dataset.albums, sort, &feed.stats).into();
        if !stale {
            self.orders
                .tracks
                .insert(sort, (feed.stats_generation, Arc::clone(&order)));
        }
        order
    }

    /// The evaluated positions of one smart playlist, memoised per feed state and local day.
    ///
    /// A page asks for one contiguous slice, but the rules, sort and limit define the whole list;
    /// without this cache every page re-evaluated every track of the library. The liked ids are
    /// folded into a `HashSet` once per evaluation instead of scanned per track.
    pub(crate) fn smart_order(
        &mut self,
        feed: &LibraryFeed,
        playlist: &SmartPlaylistData,
        now_ms: i64,
    ) -> Arc<[TrackPos]> {
        let stale = self.observe(feed);
        let day = local_day_number(now_ms);
        let key = SmartOrderKey {
            library_generation: feed.library_generation,
            stats_generation: feed.stats_generation,
            collections_generation: feed.collections_generation,
            playlist: playlist.id,
            local_day: day,
        };
        if let Some(order) = self.smart.get(&key) {
            return Arc::clone(order);
        }
        let dataset = Arc::clone(&self.dataset);
        let liked: HashSet<&str> = feed.collections.liked.iter().map(String::as_str).collect();
        let entries = dataset.positions.iter().filter_map(|&(a, t)| {
            let album = &dataset.albums[a as usize];
            album
                .tracks
                .get(t as usize)
                .map(|track| (track, album, (a, t)))
        });
        let positions = SmartPlaylists::evaluate_indices(
            playlist,
            entries,
            |id| feed.stats.get(id),
            |id| liked.contains(id),
            now_ms,
        );
        #[cfg(test)]
        {
            self.smart_evaluations += 1;
        }
        let order: Arc<[TrackPos]> = positions.into();
        if !stale {
            self.prune_smart(feed, day);
            self.smart.insert(key, Arc::clone(&order));
        }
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
            latest_feed_id: 0,
            orders: Orders::default(),
            smart: HashMap::new(),
            sorted_stats: None,
            smart_evaluations: 0,
        }
    }

    /// How many smart-playlist evaluations this cache has run (memoisation regression tests).
    pub(crate) fn smart_evaluations(&self) -> usize {
        self.smart_evaluations
    }
}
