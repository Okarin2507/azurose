//! Plain protocol value types shared by commands, events and snapshots.
//!
//! Everything here is data only: no channels, no player handles and no UI types. Payload types
//! that mirror a backend or platform crate are declared here so the protocol stays self-contained
//! and can cross the Flutter bridge later.

use std::fmt;

use azurose_core::PlayableTrack;

/// What follows the current track at the end of the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatMode {
    #[default]
    Off = 0,
    All = 1,
    One = 2,
}

impl RepeatMode {
    pub(crate) fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::All,
            2 => Self::One,
            _ => Self::Off,
        }
    }

    pub(crate) fn as_i32(self) -> i32 {
        self as i32
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    pub fn icon_name(self) -> &'static str {
        match self {
            Self::One => "repeat1",
            Self::Off | Self::All => "repeat",
        }
    }

    pub fn is_active(self) -> bool {
        self != Self::Off
    }
}

/// How often periodic `Transport::Position` updates are forwarded.
/// Explicit state changes (`Transport::PlaybackState`: play/pause, seek, new track, duration
/// change) always go through regardless of mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackTickMode {
    /// Focused main window or open mini-player: every new second and at least every 250 ms.
    Active,
    /// Visible but unfocused main window (tiled side-by-side or on another monitor):
    /// only when the displayed whole second changes (1 Hz).
    Unfocused,
    /// Hidden to tray, minimized, or compositor-suspended: suppress periodic ticks until resumed.
    Paused,
}

pub use super::notice::{NoticeCode, NoticeKind, NoticeParam};

/// A position in the two-section queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueRef {
    /// Index in the user "Play next" section.
    PlayNext(u32),
    /// Index in the playback source (album, playlist, artist, search, ...).
    Source(u32),
}

/// Which queue sections a command applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueScope {
    All,
    PlayNext,
    Source,
    /// Everything that has not played yet, in both sections. The current track keeps playing and
    /// the played history stays reachable with Previous ("Clear queue" in the UX spec).
    Upcoming,
}

/// What the single-slot Undo journal remembers.
///
/// The UI shows one snackbar at a time; an Undo command names the journal slot by token so a
/// stale button cannot undo a newer edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoKind {
    RemoveFromQueue,
    ClearQueue,
    MoveInQueue,
    DeletePlaylist,
}

/// Where the playback source came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceKind {
    Album,
    Playlist,
    Artist,
    Liked,
    SmartPlaylist,
    Search,
    Library,
    Radio,
    Ytm,
    #[default]
    Unknown,
}

/// Identity and display data of the playback source.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourceDescriptor {
    pub kind: SourceKind,
    /// Display title (`None` for an unknown or untitled source).
    pub title: Option<String>,
    /// Stable key within its kind (album key, playlist id, ...).
    pub key: Option<String>,
}

/// What a playlist export writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistExportTarget {
    Liked,
    Custom(i64),
    Smart(i64),
}

/// A single track identity with the display fields the protocol needs.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackRef {
    /// Runtime key: `Track.id` for local files, `"ytm:<video_id>"` for streams.
    pub key: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_s: f64,
    pub is_local: bool,
    /// Canonical short codec label (`FLAC`, `MP3`, …) for local files;
    /// empty for streams (their `StreamInfo` carries the codec).
    pub codec: String,
    /// Sample rate in Hz; 0 when unknown (streams).
    pub sample_rate: i32,
    /// Bits per sample; 0 when unknown or lossy (D-28 spec chip).
    pub bits_per_sample: i32,
    /// Average bitrate in kbps; 0 when unknown (streams).
    pub bitrate_kbps: i32,
}

impl From<&PlayableTrack> for TrackRef {
    fn from(track: &PlayableTrack) -> Self {
        let local = track.local_track();
        Self {
            key: track.runtime_key().to_owned(),
            title: track.title().to_owned(),
            artist: track.artist().to_owned(),
            album: track.album().to_owned(),
            duration_s: track.duration(),
            is_local: track.is_local(),
            codec: local
                .map(azurose_core::Track::short_codec)
                .filter(|c| c != "AUDIO")
                .unwrap_or_default(),
            sample_rate: local.map(|t| t.sample_rate).unwrap_or(0),
            bits_per_sample: local.map(|t| t.bits_per_sample).unwrap_or(0),
            bitrate_kbps: local.map(|t| t.bitrate_kbps).unwrap_or(0),
        }
    }
}

/// A string whose `Debug` output hides its contents (cookie headers, tokens).
#[derive(Clone, PartialEq, Eq, Default)]
pub struct RedactedString(String);

impl RedactedString {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for RedactedString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("\"<redacted>\"")
    }
}

/// One selectable audio output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceOption {
    pub id: String,
    pub label: String,
    pub is_direct: bool,
}

impl fmt::Display for DeviceOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

/// Result of judging what reaches the sound card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BitPerfectKind {
    /// No track/output to judge yet.
    #[default]
    Unknown,
    Perfect,
    /// Lossy source decoded straight to the card: direct, but not bit-perfect.
    Direct,
    NotPerfect,
    /// A direct device is configured but the card is not held (PipeWire playback).
    Inactive,
}

/// One coded reason the signal is not bit-perfect (GAP-E8), mirroring
/// `azurose_core::backend::BitPerfectReason` so the protocol stays self-contained.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BitPerfectReason {
    Volume,
    Equalizer,
    ReplayGain,
    Resampling,
    ChannelMixing,
    BitDepthReduction,
    LossyCodec,
    SharedOutput,
    HardwareUnavailable,
    Other,
}

impl BitPerfectReason {
    /// Maps the backend contract's reason onto the protocol one.
    pub fn from_backend(reason: azurose_core::backend::BitPerfectReason) -> Self {
        use azurose_core::backend::BitPerfectReason as B;
        match reason {
            B::Volume => Self::Volume,
            B::Equalizer => Self::Equalizer,
            B::ReplayGain => Self::ReplayGain,
            B::Resampling => Self::Resampling,
            B::ChannelMixing => Self::ChannelMixing,
            B::BitDepthReduction => Self::BitDepthReduction,
            B::LossyCodec => Self::LossyCodec,
            B::SharedOutput => Self::SharedOutput,
            B::HardwareUnavailable => Self::HardwareUnavailable,
            B::Other => Self::Other,
        }
    }

    /// The stable snake-case name, for logs and the CLI event line.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Volume => "volume",
            Self::Equalizer => "equalizer",
            Self::ReplayGain => "replay_gain",
            Self::Resampling => "resampling",
            Self::ChannelMixing => "channel_mixing",
            Self::BitDepthReduction => "bit_depth_reduction",
            Self::LossyCodec => "lossy_codec",
            Self::SharedOutput => "shared_output",
            Self::HardwareUnavailable => "hardware_unavailable",
            Self::Other => "other",
        }
    }
}

/// One side of the audio path as the backend reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioFormat {
    pub format: String,
    pub rate: i32,
    pub channels: i32,
}

/// The input and output formats of the active audio path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPath {
    pub input: Option<AudioFormat>,
    pub output: Option<AudioFormat>,
}

/// Everything the output chip needs to describe the current audio path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectStatus {
    pub audio_device: String,
    pub bit_perfect_status: String,
    pub bit_perfect_kind: BitPerfectKind,
    /// Coded reasons the signal is not bit-perfect (GAP-E8); empty when perfect/unknown.
    pub bit_perfect_reasons: Vec<BitPerfectReason>,
    pub direct_active: bool,
    pub direct_volume_hint: String,
    pub audio_path: AudioPath,
    pub pw_bridge_node_id: Option<u32>,
    pub direct_mixer_control: Option<String>,
}

/// Codec information of the current stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamInfo {
    pub key: String,
    pub codec: String,
    pub bitrate_kbps: i32,
    pub sample_rate: i32,
    /// Coded reasons the signal is not bit-perfect (GAP-E8); empty when none are known.
    pub bit_perfect_reasons: Vec<BitPerfectReason>,
}

/// System power profile (Linux `power-profiles-daemon`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PowerProfile {
    Performance,
    PowerSaver,
    /// PPD's "balanced" (or no PPD at all): the default tier.
    #[default]
    Unknown,
}

/// What the system power profile allows the app: animations, playback polling, scan threads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderTier {
    pub enable_animations: bool,
    pub poll_interval_ms: u64,
    pub scan_threads: usize,
}

/// Discord rich-presence connection state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiscordRpcStatus {
    #[default]
    Disabled,
    WaitingForDiscord,
    Connected,
    Rejected,
}

/// A window/tray request handled by the platform layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    Raise,
    Toggle,
    /// Tray "Mini player": switch between the main window and the mini player.
    ToggleMiniPlayer,
    Quit,
}

/// Redacted YouTube Music authentication state shown by the UI.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct YtmAuthUiState {
    pub signed_in: bool,
    pub account_hint: Option<String>,
    pub needs_reauth: Option<String>,
    pub auth_epoch: u64,
}

/// Music-video state of the current YouTube Music track.
///
/// The decoded frame surface is deliberately absent: video surfaces are a platform out-of-band
/// handle (P10), never protocol data.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct YtmVideoState {
    /// Runtime key (`ytm:<id>`) of the track this state describes.
    pub key: Option<String>,
    /// An official music video was found for the track.
    pub available: bool,
    /// The music video stream is being resolved or loaded.
    pub loading: bool,
    /// mpv plays the music video's audio, so synced lyrics no longer line up.
    pub mv_audio: bool,
    /// Video (not Cover) is selected and the surface should be drawn.
    pub shown: bool,
    /// Width / height of the music video picture, when known from its stream.
    pub aspect: Option<f32>,
}

/// Where a fetched lyric file is saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LyricSaveMode {
    SidecarLrc,
    EmbedTag,
    Both,
}

/// Where one track's chosen online lyrics are applied (GAP-B2).
///
/// The host picks from its platform: `Sidecar` writes `<audio>.lrc` beside the file (desktop),
/// `Cache` writes the app-private `lyrics_cache/` entry a mobile build reads first. The engine
/// never guesses the platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LyricsSaveTarget {
    Sidecar,
    Cache,
}

/// The picture currently resolved for one artist (GAP-B3), as a local file path.
///
/// `artist_key` is the 1.0 key (`artist_key`, Unicode lowercase only — never the folded search
/// key), so `artists/{a_,c_}<sha256(key)>.jpg` names match a 1.0.0 install. `custom` is true for
/// a user-set picture (`c_…`), false for an auto-fetched one (`a_…`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistPictureInfo {
    pub artist_key: String,
    pub path: String,
    pub custom: bool,
}

/// Online lyric providers enabled for a batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LyricProviders {
    pub lrclib: bool,
    pub netease: bool,
    pub kugou: bool,
    pub lyrics_ovh: bool,
}

impl Default for LyricProviders {
    fn default() -> Self {
        Self {
            lrclib: true,
            netease: true,
            kugou: true,
            lyrics_ovh: true,
        }
    }
}

impl LyricProviders {
    pub fn from_settings(settings: &azurose_core::AppSettings) -> Self {
        Self {
            lrclib: settings.lyrics_lrclib,
            netease: settings.lyrics_netease,
            kugou: settings.lyrics_kugou,
            lyrics_ovh: settings.lyrics_ovh,
        }
    }

    pub fn any_enabled(&self) -> bool {
        self.lrclib || self.netease || self.kugou || self.lyrics_ovh
    }

    pub fn enabled_count(&self) -> usize {
        usize::from(self.lrclib)
            + usize::from(self.netease)
            + usize::from(self.kugou)
            + usize::from(self.lyrics_ovh)
    }
}

/// Outcome of one track in a lyrics batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchItemOutcome {
    Synced(String),
    Plain(String),
    Skipped,
    NotFound,
    Failed(String),
}

/// One line of the lyrics batch log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchLogEntry {
    pub track_label: String,
    pub outcome: BatchItemOutcome,
}

/// Progress of a running lyrics batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricsBatchProgress {
    pub job_id: u64,
    pub phase: String,
    pub discovered_total: usize,
    pub processed: usize,
    pub current_track: String,
    pub latest: Option<BatchLogEntry>,
}

/// Final counters of a lyrics batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricsBatchSummary {
    pub job_id: u64,
    pub total: usize,
    pub found_synced: usize,
    pub found_plain: usize,
    pub skipped: usize,
    pub not_found: usize,
    pub failed: usize,
    pub cancelled: bool,
}

/// Outcome of one file of a listening-history import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportFileReport {
    pub name: String,
    /// Detected format label (`None` when the file could not be parsed).
    pub format: Option<String>,
    pub listens: usize,
    pub skipped: usize,
    pub error: Option<String>,
}

#[cfg(test)]
mod tests {
    use azurose_core::{Track, YtmTrack};

    use super::*;

    #[test]
    fn track_ref_carries_local_spec_fields() {
        let track = PlayableTrack::Local(Track {
            id: "/m/a.flac".to_owned(),
            title: "A".to_owned(),
            codec: "FLAC".to_owned(),
            sample_rate: 44_100,
            bits_per_sample: 16,
            bitrate_kbps: 1_000,
            ..Track::default()
        });
        let reference = TrackRef::from(&track);
        assert!(reference.is_local);
        assert_eq!(reference.codec, "FLAC");
        assert_eq!(reference.sample_rate, 44_100);
        assert_eq!(reference.bits_per_sample, 16);
        assert_eq!(reference.bitrate_kbps, 1_000);
    }

    #[test]
    fn track_ref_normalizes_local_codec_names_and_drops_unknown_audio() {
        for (raw, expected) in [
            ("MPEG 1 Layer 3", "MP3"),
            ("Vorbis I", "OGG"),
            ("PCM", "WAV"),
            ("Windows Media Audio", "WMA"),
            ("AUDIO", ""),
        ] {
            let track = PlayableTrack::Local(Track {
                id: format!("/m/{raw}.bin"),
                codec: raw.to_owned(),
                ..Track::default()
            });
            assert_eq!(TrackRef::from(&track).codec, expected, "raw={raw}");
        }
    }

    #[test]
    fn track_ref_zeroes_spec_fields_for_streams() {
        let track = PlayableTrack::YouTubeMusic(YtmTrack::new(
            "dQw4w9WgXcQ",
            "Song",
            "Artist",
            "Album",
            213.0,
            None,
            None,
            None,
            None,
        ));
        let reference = TrackRef::from(&track);
        assert!(!reference.is_local);
        assert_eq!(reference.codec, "");
        assert_eq!(reference.sample_rate, 0);
        assert_eq!(reference.bits_per_sample, 0);
        assert_eq!(reference.bitrate_kbps, 0);
    }
}
