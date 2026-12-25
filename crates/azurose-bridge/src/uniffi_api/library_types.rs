//! Library browse DTOs for the media service (WP6.2): paged album/artist/track rows and
//! the album detail, split from `types` (engine snapshot/settings/errors) for size.
//! See `TrackDetailU` for why track rows carry play URIs the Dart rows do not.

use azurose_core::{CoverPaths, PlayableTrack, TrackLocator};

/// One album row of a browse page. `key` is the engine's opaque album key
/// (`name + U+001F + album artist`): send it back unchanged.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AlbumSummaryU {
    pub key: String,
    pub name: String,
    pub artist: String,
    pub year: i32,
    pub added_at: i64,
    pub track_count: u32,
    pub duration_s: f64,
    pub thumb_path: Option<String>,
    pub full_path: Option<String>,
    pub quality: Option<String>,
}

impl From<azurose_engine::protocol::query::AlbumSummary> for AlbumSummaryU {
    fn from(a: azurose_engine::protocol::query::AlbumSummary) -> Self {
        Self {
            key: a.key,
            name: a.name,
            artist: a.artist,
            year: a.year,
            added_at: a.added_at,
            track_count: a.track_count,
            duration_s: a.duration_s,
            thumb_path: a.cover_thumb,
            full_path: a.cover_full,
            quality: a.quality,
        }
    }
}

/// One page of the album grid (the service's browse root pages through these).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AlbumPageU {
    pub items: Vec<AlbumSummaryU>,
    pub offset: u32,
    pub total: u32,
    pub generation: u64,
}

/// One artist row of a browse page.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ArtistSummaryU {
    pub key: String,
    pub name: String,
    pub album_count: u32,
    pub track_count: u32,
    pub newest_added_at: i64,
}

impl From<azurose_engine::protocol::query::ArtistSummary> for ArtistSummaryU {
    fn from(a: azurose_engine::protocol::query::ArtistSummary) -> Self {
        Self {
            key: a.key,
            name: a.name,
            album_count: a.album_count,
            track_count: a.track_count,
            newest_added_at: a.newest_added_at,
        }
    }
}

/// One page of the artist grid.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ArtistPageU {
    pub items: Vec<ArtistSummaryU>,
    pub offset: u32,
    pub total: u32,
    pub generation: u64,
}

/// One playable track as the service needs it: display fields plus the URI ExoPlayer opens
/// (`file://` for a plain file, the stored `content://` for a SAF document) and both cover
/// paths. Built from the engine's `PlayableTrack`, never re-read from `library.json`.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct TrackDetailU {
    /// Track identity (`Track.id`): absolute path, or `/saf/<document id>` on Android.
    pub key: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_s: f64,
    /// The local file path (for SAF tracks: the logical id's backing path field, unused by
    /// the player — `play_uri` is what opens).
    pub file_path: String,
    /// What a player opens: the stored `src` URI, else the `file://` URL of `file_path`.
    pub play_uri: String,
    pub track_number: i32,
    pub disc_number: i32,
    /// Short codec label (`FLAC`, `MP3`, `DSD64`, …); empty for a stream.
    pub codec: String,
    /// The track's quality line (`FLAC / 24BIT / 96KHZ`); empty for a stream.
    pub quality: String,
    pub sample_rate: i32,
    pub bits_per_sample: i32,
    pub channels: i32,
    pub thumb_path: Option<String>,
    pub full_path: Option<String>,
    pub replay_gain_track_db: Option<f64>,
    pub replay_gain_track_peak: Option<f64>,
    pub replay_gain_album_db: Option<f64>,
    pub replay_gain_album_peak: Option<f64>,
}

impl TrackDetailU {
    pub(crate) fn from_playable(track: &PlayableTrack) -> Self {
        match track {
            PlayableTrack::Local(t) => Self {
                key: t.id.clone(),
                title: t.title.clone(),
                artist: t.artist.clone(),
                album: t.album.clone(),
                duration_s: t.duration,
                file_path: t.file_path.clone(),
                play_uri: t.play_uri(),
                track_number: t.track_number,
                disc_number: t.disc_number,
                codec: t.short_codec(),
                quality: azurose_core::Track::album_quality_label_iter(std::iter::once(t))
                    .unwrap_or_default(),
                sample_rate: t.sample_rate,
                bits_per_sample: t.bits_per_sample,
                channels: t.channels,
                thumb_path: t
                    .cover_thumb_path
                    .as_deref()
                    .map(|p| p.to_string_lossy().into_owned()),
                full_path: t
                    .cover_full_path
                    .as_deref()
                    .map(|p| p.to_string_lossy().into_owned()),
                replay_gain_track_db: t.replay_gain.track_gain_db.map(f64::from),
                replay_gain_track_peak: t.replay_gain.track_peak.map(f64::from),
                replay_gain_album_db: t.replay_gain.album_gain_db.map(f64::from),
                replay_gain_album_peak: t.replay_gain.album_peak.map(f64::from),
            },
            PlayableTrack::YouTubeMusic(y) => Self {
                key: y.key.to_string(),
                title: y.title.clone(),
                artist: y.artist.clone(),
                album: y.album.clone(),
                duration_s: y.duration,
                file_path: y.key.to_string(),
                play_uri: format!("ytm://{}", y.video_id),
                track_number: 0,
                disc_number: 0,
                codec: String::new(),
                quality: String::new(),
                sample_rate: 0,
                bits_per_sample: 0,
                channels: 0,
                thumb_path: None,
                full_path: None,
                replay_gain_track_db: None,
                replay_gain_track_peak: None,
                replay_gain_album_db: None,
                replay_gain_album_peak: None,
            },
        }
    }

    /// A page row whose playable track vanished between the page and the enrichment lookup
    /// (same generation, so this is a belt-and-braces fallback): the key is the track ID of a local
    /// track, which is all `play_uri` needs.
    pub(crate) fn from_summary(summary: &azurose_engine::protocol::query::TrackSummary) -> Self {
        Self {
            key: summary.key.clone(),
            title: summary.title.clone(),
            artist: summary.artist.clone(),
            album: summary.album.clone(),
            duration_s: summary.duration_s,
            file_path: summary.key.clone(),
            play_uri: CoverPaths::to_file_url(&TrackLocator::path(&summary.key)),
            track_number: summary.track_number,
            disc_number: summary.disc_number,
            codec: summary.codec.clone(),
            quality: summary.quality.clone(),
            sample_rate: summary.sample_rate,
            bits_per_sample: summary.bits_per_sample,
            channels: summary.channels,
            thumb_path: summary.cover_thumb.clone(),
            full_path: None,
            replay_gain_track_db: None,
            replay_gain_track_peak: None,
            replay_gain_album_db: None,
            replay_gain_album_peak: None,
        }
    }

    /// Fallback detail from a playback `TrackRef` (for streams such as `ytm:<video_id>` that
    /// are not indexed in the local library feed). Uses the cached YTM thumbnail on disk when
    /// present so Android's MediaSession notification / Dynamic Island / AVRCP get full info.
    pub(crate) fn from_track_ref(track: &azurose_engine::protocol::types::TrackRef) -> Self {
        let ytm_video_id = track.key.strip_prefix("ytm:");
        let ytm_cover = ytm_video_id
            .map(CoverPaths::ytm_art_path)
            .filter(|path| path.is_file())
            .map(|path| path.to_string_lossy().into_owned());
        let play_uri = match ytm_video_id {
            Some(vid) => format!("ytm://{vid}"),
            None => CoverPaths::to_file_url(&TrackLocator::path(&track.key)),
        };
        Self {
            key: track.key.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            duration_s: track.duration_s,
            file_path: track.key.clone(),
            play_uri,
            track_number: 0,
            disc_number: 0,
            codec: track.codec.clone(),
            quality: String::new(),
            sample_rate: track.sample_rate,
            bits_per_sample: track.bits_per_sample,
            channels: 0,
            thumb_path: ytm_cover.clone(),
            full_path: ytm_cover,
            replay_gain_track_db: None,
            replay_gain_track_peak: None,
            replay_gain_album_db: None,
            replay_gain_album_peak: None,
        }
    }
}

/// One page of track details (enriched summaries; see [`TrackDetailU`]).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct TrackPageU {
    pub items: Vec<TrackDetailU>,
    pub offset: u32,
    pub total: u32,
    pub generation: u64,
}

/// One album with its tracks in stored order: the browse `onGetItem`/`onGetChildren` payload
/// for an album node. `name`/`artist` are parsed out of the opaque album key (the only
/// identity the engine publishes for an album); covers come from the first local track.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AlbumDetailU {
    pub key: String,
    pub name: String,
    pub artist: String,
    pub thumb_path: Option<String>,
    pub full_path: Option<String>,
    pub tracks: Vec<TrackDetailU>,
}

impl AlbumDetailU {
    pub(crate) fn from_tracks(key: String, tracks: Vec<TrackDetailU>) -> Self {
        let (name, artist) = match key.split_once('\u{1f}') {
            Some((name, artist)) => (name.to_owned(), artist.to_owned()),
            None => (key.clone(), String::new()),
        };
        let first = tracks
            .iter()
            .find(|t| t.thumb_path.is_some() || t.full_path.is_some());
        Self {
            thumb_path: first.and_then(|t| t.thumb_path.clone()),
            full_path: first.and_then(|t| t.full_path.clone()),
            key,
            name,
            artist,
            tracks,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn album_key_splits_name_and_artist() {
        let detail = AlbumDetailU::from_tracks("Greatest\u{1f}Queen".to_owned(), Vec::new());
        assert_eq!(detail.name, "Greatest");
        assert_eq!(detail.artist, "Queen");
        let bare = AlbumDetailU::from_tracks("NoSeparator".to_owned(), Vec::new());
        assert_eq!(bare.name, "NoSeparator");
        assert_eq!(bare.artist, "");
    }

    #[test]
    fn track_detail_from_track_ref_preserves_ytm_metadata_and_cached_art() {
        let video_id = "dQw4w9WgXcQ";
        let art_path = CoverPaths::ytm_art_path(video_id);
        let parent = art_path.parent().expect("ytm art dir");
        std::fs::create_dir_all(parent).expect("create ytm art dir");
        std::fs::write(&art_path, b"\xff\xd8\xff\xe0").expect("write fake jpeg");

        let track_ref = azurose_engine::protocol::types::TrackRef {
            key: format!("ytm:{video_id}"),
            title: "Never Gonna Give You Up".to_owned(),
            artist: "Rick Astley".to_owned(),
            album: "Whenever You Need Somebody".to_owned(),
            duration_s: 213.0,
            is_local: false,
            codec: String::new(),
            sample_rate: 0,
            bits_per_sample: 0,
            bitrate_kbps: 0,
            album_key: None,
            artist_key: None,
        };
        let detail = TrackDetailU::from_track_ref(&track_ref);
        assert_eq!(detail.key, format!("ytm:{video_id}"));
        assert_eq!(detail.title, "Never Gonna Give You Up");
        assert_eq!(detail.artist, "Rick Astley");
        assert_eq!(detail.album, "Whenever You Need Somebody");
        assert_eq!(detail.duration_s, 213.0);
        assert_eq!(detail.play_uri, format!("ytm://{video_id}"));
        assert_eq!(
            detail.thumb_path.as_deref(),
            Some(art_path.to_string_lossy().as_ref())
        );

        let _ = std::fs::remove_file(&art_path);
        let without_art = TrackDetailU::from_track_ref(&track_ref);
        assert_eq!(without_art.thumb_path, None);
    }
}
