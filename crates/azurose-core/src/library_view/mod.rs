//! Library grid view helpers: album, artist and track ordering, artist grouping, search and the
//! default smart playlists.
//!
//! One implementation for every platform (WP3.5): the frozen desktop
//! `legacy/desktop-iced/src/playback/library_view.rs` merged with Android 1.0.1
//! `legacy/android/rust/azurose-core/src/library_view.rs`. The reconciliation table (what differs
//! and which behaviour won) is in [`sort`]. In short: desktop sort/order/track modes are kept, the
//! Android sort keys, folding, `artist_key`, `group_artists` and `search_*` are kept, and
//! `YearAsc` sorts an unknown (0) year last like desktop.

mod artists;
mod playlists;
mod search;
mod sort;

pub use artists::group_artists;
pub use playlists::ensure_default_smart_playlists;
pub use search::{
    artist_key, contains_folded, fold, folded_terms, matches_terms, search_albums,
    single_artist_key,
    search_artists,
};
pub use sort::{
    LibrarySort, SortField, SortOrder, sort_albums, sort_artists, sort_library, sort_track_positions,
    sort_tracks,
};

#[cfg(test)]
mod tests;
