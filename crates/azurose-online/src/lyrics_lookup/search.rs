//! Shared song-search keyword fallback and metadata ranking for online lyrics providers.

use std::cmp::Reverse;

use crate::artwork_lookup::normalize::{is_generic_artist, primary_artist};

use super::{FetchLyricsError, LyricQuery, fallback_search_titles, score_metadata};

/// Metadata fields needed to rank provider search results before fetching lyric bodies.
pub(super) trait SongMeta {
    fn title(&self) -> &str;
    fn artist(&self) -> &str;
    fn album(&self) -> &str;
    fn duration_s(&self) -> Option<f64>;
}

/// Runs the fallback search chain (full artist+title → primary artist+title → cleaned titles),
/// sorts results by descending metadata score, and truncates to `limit`.
pub(super) fn search_ranked_songs<T: SongMeta>(
    query: &LyricQuery,
    limit: usize,
    mut search_once: impl FnMut(&str) -> Result<Vec<T>, FetchLyricsError>,
) -> Result<Vec<T>, FetchLyricsError> {
    if !query.is_valid() {
        return Err(FetchLyricsError::InvalidQuery);
    }
    let has_artist = !is_generic_artist(&query.artist);
    let primary = primary_artist(&query.artist);
    let primary_kw = if has_artist {
        format!("{} {}", query.artist.trim(), query.title.trim())
    } else {
        query.title.trim().to_owned()
    };
    let mut songs = search_once(&primary_kw)?;

    if songs.is_empty() && has_artist && primary != query.artist.trim() {
        let kw = format!("{primary} {}", query.title.trim());
        songs = search_once(&kw)?;
    }

    if songs.is_empty() {
        // Track-cleaned title first (Android parity, WP6.6), album-cleaned as last fallback.
        for cleaned in fallback_search_titles(&query.title) {
            if !songs.is_empty() {
                continue;
            }
            let kw = if has_artist {
                format!("{primary} {cleaned}")
            } else {
                cleaned
            };
            songs = search_once(&kw)?;
        }
    }

    songs.sort_by_key(|s| {
        Reverse(score_metadata(
            query,
            s.title(),
            s.artist(),
            s.album(),
            s.duration_s(),
        ))
    });
    songs.truncate(limit);
    Ok(songs)
}
