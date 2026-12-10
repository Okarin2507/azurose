use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use azurose_audio::{AudioPath, BitPerfectKind, DirectDevice, VideoFrameSlot};
use azurose_core::listens::{ListenSource, RecapPeriod, RecapSummary};
use azurose_core::{
    Album, AppSettings, CollectionsData, CoverPalette, LyricsDoc, PeqProfile, PlayStats,
    PlayableTrack, SmartPlaylistData, TagEdit, YtmTrack,
};
use azurose_linux::{DiscordRpcStatus, PowerProfile, RenderTier, SingleInstanceCommand};
use tokio::sync::mpsc;

use crate::playback::RepeatMode;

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

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct YtmAuthUiState {
    pub signed_in: bool,
    pub account_hint: Option<String>,
    pub needs_reauth: Option<String>,
    pub auth_epoch: u64,
}

/// Music-video state of the current YouTube Music track, mirrored by the Fullscreen view.
#[derive(Debug, Clone, Default)]
pub struct YtmVideoUiState {
    /// Runtime key (`ytm:<id>`) of the track this state describes.
    pub key: Option<Arc<str>>,
    /// An official music video was found for the track.
    pub available: bool,
    /// The music video stream is being resolved or loaded.
    pub loading: bool,
    /// mpv plays the music video's audio, so synced lyrics no longer line up.
    pub mv_audio: bool,
    /// Frames to draw while video is on; the UI only reads it. Kept (decoding off screen)
    /// for a grace period after switching to Cover so switching back is instant.
    pub surface: Option<Arc<VideoFrameSlot>>,
    /// Video (not Cover) is selected and `surface` should be drawn.
    pub shown: bool,
    /// Width / height of the music video picture, when known from its stream.
    pub aspect: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceOption {
    pub id: String,
    pub label: String,
    pub is_direct: bool,
}

impl DeviceOption {
    pub(super) fn direct(d: DirectDevice) -> Self {
        Self {
            id: d.name,
            label: d.description,
            is_direct: true,
        }
    }
}

impl fmt::Display for DeviceOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    Raise,
    Toggle,
    /// Tray "Mini player": switch between the main window and the mini player.
    ToggleMiniPlayer,
    Quit,
}

/// How a [`ControllerEvent::Notice`] is shown in the toast stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Info,
    Success,
    Warn,
    Error,
}

/// How often `Coordinator::emit_playback_tick` forwards periodic `TimePos` updates to the UI.
/// Explicit state changes (`emit_playback`: play/pause, seek, new track, duration change)
/// always go through regardless of mode.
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistExportTarget {
    Liked,
    Custom(i64),
    Smart(i64),
}

#[derive(Debug, Clone)]
pub enum ControllerCommand {
    SetPlaybackTickMode(PlaybackTickMode),
    PlayTrackList {
        tracks: Vec<PlayableTrack>,
        start_index: Option<usize>,
        shuffle: Option<bool>,
    },
    JumpToQueueIndex(usize),
    PlayNextTracks(Vec<PlayableTrack>),
    EnqueueTracks(Vec<PlayableTrack>),
    RemoveQueueIndex(usize),
    ClearQueue,
    TogglePlayPause,
    Next,
    Previous,
    ToggleShuffle,
    CycleRepeat,
    SeekSeconds(f64),
    SetVolume(f64),
    ToggleMute,
    SelectAudioDevice(String),
    RefreshDevices,
    UpdateSettings(Box<AppSettings>),
    SetEqEnabled(bool),
    ApplyPeqProfile {
        profile: PeqProfile,
        enable_if_off: bool,
        emit_settings: bool,
    },
    SavePeqProfile(PeqProfile),
    DeletePeqProfile(String),
    ImportPeqFile(PathBuf),
    ExportPeqFile {
        profile: PeqProfile,
        dest: PathBuf,
    },
    SetReplayGain(String),
    SetCrossfadeSeconds(i32),
    ToggleLike(String),
    ToggleLikeTracks(Vec<String>),
    CreatePlaylist(String),
    CreatePlaylistWithTracks {
        name: String,
        track_ids: Vec<String>,
    },
    DeletePlaylist(i64),
    RenamePlaylist {
        id: i64,
        name: String,
    },
    AddTracksToPlaylist {
        playlist_id: i64,
        track_ids: Vec<String>,
    },
    TogglePlaylistTracks {
        playlist_id: i64,
        track_ids: Vec<String>,
    },
    RemoveTrackFromPlaylist {
        playlist_id: i64,
        track_id: String,
    },
    /// A track row was dragged on a playlist page: `track_ids` is the list as shown.
    SetPlaylistOrder {
        playlist_id: i64,
        track_ids: Vec<String>,
    },
    SetLikedOrder(Vec<String>),
    /// A track row was dragged on an album without track numbers.
    SetAlbumOrder {
        name: String,
        artist: String,
        track_ids: Vec<String>,
    },
    SetPlaylistCover {
        playlist_id: i64,
        image_path: PathBuf,
    },
    RemovePlaylistCover(i64),
    SaveSmartPlaylist(SmartPlaylistData),
    DeleteSmartPlaylist(i64),
    ExportPlaylistM3u8 {
        target: PlaylistExportTarget,
        dest: PathBuf,
    },
    ExportPlaylistZip {
        playlist_id: i64,
        dest: PathBuf,
    },
    ExportCollectionsZip {
        dest: PathBuf,
    },
    ImportPlaylistM3u {
        path: PathBuf,
    },
    ImportCollectionsZip {
        path: PathBuf,
        replace: bool,
    },
    DeleteAlbums(Vec<(String, String)>),
    ScanFolders(Vec<PathBuf>),
    ScanFiles(Vec<PathBuf>),
    ImportPaths(Vec<PathBuf>),
    RemoveLibraryFolder(String),
    /// F5 / tray: rescans every library root without dropping anything; tracks whose files are
    /// gone are reported with [`ControllerEvent::MissingTracks`].
    RescanLibrary,
    /// Settings: drop every cached album cover and extract them again from the files.
    ResyncCovers,
    /// Settings: scan the current library with `rsgain` and write ReplayGain 2.0 tags.
    ScanReplayGain,
    CancelReplayGain,
    /// User confirmed [`ControllerEvent::MissingTracks`]: scan `roots` and drop missing tracks.
    PruneMissing {
        roots: Vec<PathBuf>,
    },
    SaveTags {
        paths: Vec<PathBuf>,
        album_key: Option<String>,
        edit: TagEdit,
    },
    ReloadCurrentLyrics,
    StartLyricsBatch {
        job_id: u64,
        targets: Vec<PathBuf>,
        save_mode: crate::media::lyrics_fetch::LyricSaveMode,
        skip_existing: bool,
        providers: azurose_linux::LyricProviders,
    },
    CancelLyricsBatch,
    /// Aggregate a period of the listening history off-thread; answered with
    /// [`ControllerEvent::RecapReady`] carrying the same `request`.
    ComputeRecap {
        request: u64,
        period: RecapPeriod,
    },
    /// Parse provider history files, match them to the library and merge them in.
    ImportListens {
        paths: Vec<PathBuf>,
    },
    /// Write the whole history to `dest` as CSV or JSON Lines.
    ExportListens {
        dest: PathBuf,
        csv: bool,
    },
    /// `None` clears the whole history, `Some(src)` only the listens imported from `src`.
    ClearListens {
        source: Option<ListenSource>,
    },
    /// The recap for `period` was shown (or dismissed): never offer it again automatically.
    MarkRecapSeen(RecapPeriod),
    ProbeYtmTools,
    ImportYtmCookiesFile(PathBuf),
    ImportYtmCookiesHeader(RedactedString),
    /// Imports from the first of these browsers (chosen one first) with a signed-in session.
    ImportYtmCookiesBrowser(Vec<azurose_core::YtmBrowserSource>),
    SignOutYtm,
    DismissYtmReauthNotice,
    ReportYtmAuthExpired {
        auth_epoch: u64,
        reason: String,
    },
    YtmArtReady {
        video_id: String,
    },
    StartYtmRadio(YtmTrack),
    /// Fullscreen Now Playing is open and the window visible: look up the music video of the
    /// current YouTube Music track (and of later ones while it stays open). `false` turns video off.
    SetYtmVideoView(bool),
    /// Cover | Video toggle. Turning video off keeps the music video's audio playing.
    SetYtmVideoActive(bool),
    Shutdown,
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

#[derive(Debug, Clone)]
pub enum ControllerEvent {
    LibraryLoaded(Arc<[Album]>),
    CollectionsUpdated(CollectionsData),
    /// The liked list gained/lost these ids after a toggle. `CollectionsUpdated` still carries the
    /// full list (order, liked page); this delta lets the UI update its set without rebuilding it.
    LikedChanged {
        added: Vec<String>,
        removed: Vec<String>,
    },
    StatsUpdated(Arc<PlayStats>),
    /// The listening history changed (`version` is `ListenStore::version`, `count` its length).
    ListensChanged {
        version: u64,
        count: usize,
    },
    /// A monthly or yearly recap should be offered now.
    RecapDue(RecapPeriod),
    RecapReady {
        request: u64,
        period: RecapPeriod,
        summary: Arc<RecapSummary>,
    },
    ListenImportDone {
        files: Vec<ImportFileReport>,
        added: usize,
        duplicates: usize,
        matched: usize,
    },
    QueueUpdated {
        /// Shared with the controller's queue: a track change sends the same list again for free.
        tracks: Arc<Vec<PlayableTrack>>,
        index: Option<usize>,
        shuffle: bool,
        repeat: RepeatMode,
        /// How many tracks right after the current one were queued by hand.
        hand_len: usize,
    },
    DevicesUpdated(Vec<DeviceOption>),
    TrackChanged(Option<PlayableTrack>),
    StreamInfoUpdated {
        key: Arc<str>,
        codec: String,
        bitrate_kbps: i32,
        sample_rate: i32,
    },
    YtmResolving(Option<Arc<str>>),
    YtmVideoUpdated(YtmVideoUiState),
    BufferingChanged(bool),
    YtmToolStatus {
        ytdlp_version: Option<String>,
        js_runtime: Option<String>,
    },
    YtmAuthImporting(bool),
    YtmAuthUpdated {
        ui: YtmAuthUiState,
        #[cfg(feature = "youtube-music")]
        context: Option<azurose_linux::ytm::YtmAuthContext>,
    },
    AccentPaletteChanged {
        palette: Option<CoverPalette>,
        /// `Some` when the result belongs to a specific queue entry; the UI drops stale ones.
        track_id: Option<String>,
    },
    LyricsUpdated {
        track_id: Option<String>,
        lyrics: Option<LyricsDoc>,
    },
    PlaybackState {
        is_playing: bool,
        position_s: f64,
        duration_s: f64,
    },
    VolumeState {
        volume: f64,
        muted: bool,
    },
    DirectStatus {
        audio_device: String,
        bit_perfect_status: String,
        bit_perfect_kind: BitPerfectKind,
        direct_active: bool,
        direct_volume_hint: String,
        audio_path: AudioPath,
        pw_bridge_node_id: Option<u32>,
        direct_mixer_control: Option<String>,
    },
    PowerTierChanged {
        profile: PowerProfile,
        tier: RenderTier,
    },
    /// The desktop's light/dark preference, at startup and on every change.
    SystemColorScheme {
        dark: bool,
    },
    SettingsSaved(Box<AppSettings>),
    Notice {
        kind: NoticeKind,
        text: String,
    },
    ScanProgress {
        phase: &'static str,
        scanned: usize,
        total: usize,
    },
    ScanFinished,
    MissingTracks {
        count: usize,
        roots: Vec<PathBuf>,
    },
    TagsSaved {
        first_path: Option<PathBuf>,
        written: usize,
        failed: Vec<String>,
    },
    LyricsBatchProgress(crate::media::lyrics_fetch::LyricsBatchProgress),
    LyricsBatchFinished(crate::media::lyrics_fetch::LyricsBatchSummary),
    CoversInvalidated(Vec<PathBuf>),
    /// Resync covers finished: only images already loaded should reload pixels.
    CoversResynced(Vec<PathBuf>),
    AlbumsDeleteFinished,
    TrayAvailable(bool),
    /// Result of probing `rsgain` on PATH (`Some("rsgain 3.8")` when available, `None` if absent).
    ReplayGainToolStatus(Option<String>),
    DiscordRpcStatus(DiscordRpcStatus),
    WindowCommand(WindowAction),
    ShutdownComplete,
}

pub struct StartupContext {
    pub settings: AppSettings,
    pub single_instance_rx: Option<mpsc::UnboundedReceiver<SingleInstanceCommand>>,
    /// Paths / `file://` URIs given on the primary instance's own command line ("Open with").
    pub open_uris: Vec<String>,
}
