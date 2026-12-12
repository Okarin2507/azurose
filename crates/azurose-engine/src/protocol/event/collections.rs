//! Collections, likes and stats events.
//!
//! Collections and stats payloads are no longer pushed as event payloads (WP3.5): a play can
//! change a 20 000-entry stats map, and a like can change a large liked list, so the event is only
//! the change signal. Fetch the data with the [`collections`](crate::Engine::collections) and
//! [`stats`](crate::Engine::stats) queries; the snapshot's `collections_generation` /
//! `stats_generation` say whether a cached copy is stale.

#[derive(Debug, Clone)]
pub enum Event {
    /// Collections changed (playlists, smart playlists, liked list): refetch them.
    Updated,
    /// The liked list gained/lost these ids after a toggle. `Updated` still means "refetch"
    /// (order, liked page); this delta lets a host update its set without asking again.
    LikedChanged {
        added: Vec<String>,
        removed: Vec<String>,
    },
    /// Play stats changed (a play was counted, a scan remapped ids, an import merged):
    /// refetch them.
    StatsUpdated,
}
