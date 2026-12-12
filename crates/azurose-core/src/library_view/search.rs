//! Case-insensitive text keys and library search.

use crate::models::{Album, ArtistSummary, UNKNOWN_ARTIST};

/// Case-insensitive text key (Unicode lowercase), used for every comparison and match in the library.
pub fn fold(s: &str) -> String {
    s.to_lowercase()
}

/// Whether `haystack` contains `folded_needle` (already [`fold`]ed), ignoring case. ASCII text — the
/// common case — is matched in place without allocating; anything else falls back to [`fold`].
pub fn contains_folded(haystack: &str, folded_needle: &str) -> bool {
    if folded_needle.is_empty() {
        return true;
    }
    if haystack.is_ascii() && folded_needle.is_ascii() {
        let (h, n) = (haystack.as_bytes(), folded_needle.as_bytes());
        return h.len() >= n.len() && h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n));
    }
    fold(haystack).contains(folded_needle)
}

/// The artist key an artist page is opened with.
pub fn artist_key(name: &str) -> String {
    let trimmed = name.trim();
    fold(if trimmed.is_empty() {
        UNKNOWN_ARTIST
    } else {
        trimmed
    })
}

/// SEARCH, ALBUMS: albums whose name or artist contains the query (already folded).
pub fn search_albums(albums: &[Album], q: &str) -> Vec<usize> {
    albums
        .iter()
        .enumerate()
        .filter(|(_, a)| contains_folded(&a.name, q) || contains_folded(&a.artist, q))
        .map(|(i, _)| i)
        .collect()
}

/// SEARCH, ARTISTS: artists whose name contains the query (already folded), by name.
pub fn search_artists(artists: &[ArtistSummary], q: &str) -> Vec<usize> {
    let mut idx: Vec<usize> = artists
        .iter()
        .enumerate()
        .filter(|(_, a)| contains_folded(&a.name, q))
        .map(|(i, _)| i)
        .collect();
    idx.sort_by_cached_key(|&i| fold(&artists[i].name));
    idx
}
