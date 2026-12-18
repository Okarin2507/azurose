//! Pure conversions from `azurose-online` YouTube Music models to engine protocol DTOs.
//!
//! Kept in a sibling module so `queries/ytm.rs` stays inside the §3.8 size limit.

use azurose_online::ytm::{
    YtmAlbumCard as OnlineAlbum, YtmArtistCard as OnlineArtist, YtmArtistDetail as OnlineArtistDetail,
    YtmCollectionDetail as OnlineCollection, YtmError, YtmHomeFeed,
    YtmPlaylistCard as OnlinePlaylist, YtmSearchFilter as OnlineFilter,
    YtmSearchResults as OnlineSearch,
};

use crate::protocol::query_ytm::{
    YtmAlbumCard, YtmArtistCard, YtmArtistDetail, YtmCollectionDetail, YtmPlaylistCard,
    YtmQueryError, YtmSearchFilter, YtmSearchResults, YtmShelf, YtmShelfItem,
};

pub(super) fn map_ytm_error(err: YtmError) -> YtmQueryError {
    match err {
        YtmError::InvalidVideoId => {
            YtmQueryError::InvalidArgument("invalid YouTube video id".to_owned())
        }
        YtmError::InvalidUrl => {
            YtmQueryError::InvalidArgument("invalid or unsupported YouTube URL".to_owned())
        }
        YtmError::ToolMissing(message) => YtmQueryError::Permanent(message),
        YtmError::Cancelled => YtmQueryError::Cancelled,
        YtmError::Offline(message) => YtmQueryError::Offline(message),
        YtmError::Permanent(message) => YtmQueryError::Permanent(message),
        YtmError::Transient(message) => YtmQueryError::Transient(message),
        YtmError::AuthExpired => YtmQueryError::AuthExpired,
        YtmError::Parse(message) => YtmQueryError::Parse(message),
    }
}

pub(super) fn online_filter(filter: YtmSearchFilter) -> OnlineFilter {
    match filter {
        YtmSearchFilter::Songs => OnlineFilter::Songs,
        YtmSearchFilter::Albums => OnlineFilter::Albums,
        YtmSearchFilter::Artists => OnlineFilter::Artists,
        YtmSearchFilter::Playlists => OnlineFilter::Playlists,
    }
}

pub(super) fn album_card_from_online(card: OnlineAlbum) -> YtmAlbumCard {
    YtmAlbumCard {
        browse_id: card.browse_id,
        title: card.title,
        artist: card.artist,
        year: card.year,
        artwork_url: card.artwork_url,
    }
}

pub(super) fn artist_card_from_online(card: OnlineArtist) -> YtmArtistCard {
    YtmArtistCard {
        browse_id: card.browse_id,
        name: card.name,
        subtitle: card.subtitle,
        artwork_url: card.artwork_url,
    }
}

pub(super) fn playlist_card_from_online(card: OnlinePlaylist) -> YtmPlaylistCard {
    YtmPlaylistCard {
        browse_id: card.browse_id,
        title: card.title,
        subtitle: card.subtitle,
        artwork_url: card.artwork_url,
    }
}

pub(super) fn feed_from_online(feed: YtmHomeFeed) -> crate::protocol::query_ytm::YtmFeed {
    crate::protocol::query_ytm::YtmFeed {
        shelves: feed
            .shelves
            .into_iter()
            .map(|shelf| YtmShelf {
                title: shelf.title,
                items: shelf
                    .items
                    .into_iter()
                    .map(|item| match item {
                        azurose_online::ytm::YtmShelfItem::Track(track) => {
                            YtmShelfItem::Track(track)
                        }
                        azurose_online::ytm::YtmShelfItem::Album(album) => {
                            YtmShelfItem::Album(album_card_from_online(album))
                        }
                        azurose_online::ytm::YtmShelfItem::Artist(artist) => {
                            YtmShelfItem::Artist(artist_card_from_online(artist))
                        }
                        azurose_online::ytm::YtmShelfItem::Playlist(playlist) => {
                            YtmShelfItem::Playlist(playlist_card_from_online(playlist))
                        }
                    })
                    .collect(),
            })
            .collect(),
        continuation: feed.continuation,
    }
}

/// Extracts a four-digit release year from free-form subtitle/description text.
pub(super) fn extract_year(text: &str) -> Option<String> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter(|token| token.len() == 4)
        .filter_map(|token| token.parse::<u16>().ok())
        .find(|year| (1900..=2100).contains(year))
        .map(|year| year.to_string())
}

pub(super) fn collection_from_online(detail: OnlineCollection) -> YtmCollectionDetail {
    let year = extract_year(&detail.subtitle).or_else(|| extract_year(&detail.description));
    YtmCollectionDetail {
        browse_id: detail.browse_id,
        title: detail.title,
        subtitle: detail.subtitle,
        description: detail.description,
        thumbnail_url: detail.artwork_url,
        year,
        is_album: detail.is_album,
        artist_browse_id: detail.artist_browse_id,
        tracks: detail.tracks,
        continuation: detail.continuation,
    }
}

pub(super) fn artist_detail_from_online(detail: OnlineArtistDetail) -> YtmArtistDetail {
    YtmArtistDetail {
        browse_id: detail.browse_id,
        name: detail.name,
        description: detail.description,
        subscribers: detail.subscribers,
        thumbnail_url: detail.artwork_url,
        songs: detail.top_songs,
        albums: detail
            .albums
            .into_iter()
            .map(album_card_from_online)
            .collect(),
        singles: detail
            .singles
            .into_iter()
            .map(album_card_from_online)
            .collect(),
    }
}

pub(super) fn search_from_online(results: OnlineSearch) -> YtmSearchResults {
    YtmSearchResults {
        tracks: results.tracks,
        albums: results
            .albums
            .into_iter()
            .map(album_card_from_online)
            .collect(),
        artists: results
            .artists
            .into_iter()
            .map(artist_card_from_online)
            .collect(),
        playlists: results
            .playlists
            .into_iter()
            .map(playlist_card_from_online)
            .collect(),
        continuation: results.continuation,
    }
}

/// Pure outcome classifier: `AuthExpired` produces the `ReportAuthExpired` command the query
/// sends once it returns to the engine handle.
pub(crate) fn classify_ytm_result<T>(
    result: Result<T, YtmError>,
    auth_epoch: u64,
) -> (Option<(u64, String)>, Result<T, YtmQueryError>) {
    match result {
        Ok(value) => (None, Ok(value)),
        Err(YtmError::AuthExpired) => (
            Some((auth_epoch, "YouTube authentication rejected".to_owned())),
            Err(YtmQueryError::AuthExpired),
        ),
        Err(err) => (None, Err(map_ytm_error(err))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_expired_result_reports_the_epoch_and_maps_to_auth_expired() {
        let (report, outcome) = classify_ytm_result::<()>(Err(YtmError::AuthExpired), 7);
        assert_eq!(
            report,
            Some((7, "YouTube authentication rejected".to_owned()))
        );
        assert_eq!(outcome, Err(YtmQueryError::AuthExpired));
    }

    #[test]
    fn ytm_errors_map_to_stable_query_variants() {
        assert_eq!(
            map_ytm_error(YtmError::InvalidVideoId),
            YtmQueryError::InvalidArgument("invalid YouTube video id".to_owned())
        );
        assert_eq!(
            map_ytm_error(YtmError::Offline("dns".into())),
            YtmQueryError::Offline("dns".into())
        );
        assert_eq!(
            map_ytm_error(YtmError::Transient("429".into())),
            YtmQueryError::Transient("429".into())
        );
        assert_eq!(
            map_ytm_error(YtmError::Parse("bad".into())),
            YtmQueryError::Parse("bad".into())
        );
    }

    #[test]
    fn year_is_extracted_from_album_subtitles() {
        assert_eq!(extract_year("Album • 2020").as_deref(), Some("2020"));
        assert_eq!(extract_year("1959 · Remastered").as_deref(), Some("1959"));
        assert_eq!(extract_year("Live at 1234").as_deref(), None);
        assert_eq!(extract_year("Single").as_deref(), None);
    }
}
