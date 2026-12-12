//! Library grid view helpers: album/artist ordering, artist grouping, search and the default
//! smart playlists. Parked in core until the engine owns it (P3, WP3.2).

mod artists;
mod playlists;
mod search;
mod sort;

pub use artists::group_artists;
pub use playlists::ensure_default_smart_playlists;
pub use search::{artist_key, contains_folded, fold, search_albums, search_artists};
pub use sort::{LibrarySort, sort_library};

#[cfg(test)]
use sort::{sort_albums, sort_artists};

#[cfg(test)]
mod tests;
