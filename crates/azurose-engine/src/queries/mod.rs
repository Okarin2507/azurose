//! Paged queries: the engine answers list reads without ever sending a whole list.
//!
//! # Where the answers come from
//!
//! * **Library pages** ([`Engine::albums_page`], [`Engine::artists_page`],
//!   [`Engine::tracks_page`], [`Engine::search`]) are computed from an immutable
//!   [`LibraryFeed`] the coordinator publishes. Publishing happens *before* the matching event is
//!   emitted (`Library::Changed`, `Collections::Updated`, `Collections::StatsUpdated`), so a
//!   query issued after a host saw an event reads a feed that is at least as new as the event.
//!   A page carries the generation it was computed from.
//!
//!   The heavy part (artist grouping, sorting 25 000 tracks) runs on the engine runtime's blocking
//!   pool (`Handle::spawn_blocking`), never on the coordinator task and never on the caller's
//!   runtime: a host without a Tokio context can still await a query. Sorted orders are memoised
//!   per library generation, sort key *and* stats generation: a play changes the played/plays
//!   orders, so those are recomputed for the new stats generation while any generation change
//!   still invalidates everything. Smart-playlist results are memoised per feed state and local
//!   day, so paging through one list evaluates its rules once.
//! * **Queue pages, recap, collections, stats and settings reads** are answered inside the
//!   coordinator actor, like the snapshot: they are small (a page of queue items, a cached recap,
//!   an `Arc` clone, a settings clone) and must match `seq` exactly.
//! * **Online queries** (`online`, WP5.16c) read settings and the feed snapshot, then run the
//!   network searches and playlist matching on the blocking pool: lyric/cover candidate searches
//!   (GAP-B2), the artist-picture path read (GAP-B3) and the playlist-link preview (GAP-B4).
//!
//! # The feed
//!
//! [`LibraryFeed`] is a cheap snapshot of the three `Arc`s a query needs (library albums, play
//! stats, collections) plus their generations. The coordinator rebuilds and publishes it on the
//! events that change any of them; the query cache keeps the derived, expensive data (the grouped
//! artist list, sorted orders, the folded search index) keyed by generation.

mod cache;
mod dataset;
mod engine;
mod filters;
mod online;
mod pages;
mod requests;
mod scope;
mod search;
pub(crate) mod ytm;
#[cfg(feature = "ytm")]
mod ytm_convert;

pub(crate) use cache::{FeedCell, LibraryFeed, QueryCache};
pub(crate) use requests::QueryRequest;

#[cfg(test)]
mod tests;
