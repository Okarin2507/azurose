//! Coded notices (GAP-E6): the `Engine::Notice` kind, parameter and stable code types.

/// How an `Engine::Notice` is shown in the toast stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Info,
    Success,
    Warn,
    Error,
}

/// One named parameter of a coded notice (GAP-E6), e.g. `("count", "42")`.
///
/// Values are strings on purpose: counts, names, paths and error details all cross to the UI
/// as text the host can substitute into its localized template. The English `text` stays the
/// fallback for hosts that do not localize yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeParam {
    pub key: String,
    pub value: String,
}

impl NoticeParam {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}

/// The stable code of a coded notice (GAP-E6).
///
/// The UI switches on the code and substitutes [`NoticeParam`]s into its ARB string; `text`
/// remains the English fallback so existing hosts (CLI, logs) keep working unchanged. Notices
/// without a reason to localize carry `code: None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoticeCode {
    /// A library scan finished and discovered changes.
    ScanFinished,
    /// A library scan failed (`error` param).
    ScanFailed,
    /// A library scan was cancelled before applying anything.
    ScanCancelled,
    /// A scan (or ReplayGain scan) is already running; the request was queued or refused.
    ScanInProgress,
    /// Tracks are missing on disk after a scan (`count` param).
    MissingTracks,
    /// A background library operation failed (`error` param).
    LibraryError,
    /// A ReplayGain scan finished (`tagged`, `skipped`, `failed`, … params).
    ReplayGainFinished,
    /// A ReplayGain scan was cancelled; already-written tags were kept.
    ReplayGainCancelled,
    /// A ReplayGain scan failed (`error` param).
    ReplayGainFailed,
    /// No ReplayGain scanner is compiled in / available.
    ReplayGainNotAvailable,
    /// A ReplayGain scan found an empty library or album.
    ReplayGainEmpty,
    /// A ReplayGain album scan named an album that does not exist.
    ReplayGainAlbumNotFound,
    /// A ReplayGain scan started.
    ReplayGainStarted,
    /// Lyrics were saved for one track (`source` param when known).
    LyricsSaved,
    /// Lyrics could not be saved (`error` param).
    LyricsNotSaved,
    /// A lyrics batch finished (`synced`, `plain`, `skipped`, `not_found`, `failed` params).
    LyricsBatchFinished,
    /// A lyrics batch was cancelled (`synced`, `plain` params).
    LyricsBatchCancelled,
    /// An album cover was set (`album` param).
    CoverSet,
    /// An album cover could not be set (`error` param, `album` when known).
    CoverFailed,
    /// An artist picture was set from a local file (`artist` param when known).
    ArtistPictureSet,
    /// An artist picture was reset to the automatic one.
    ArtistPictureReset,
    /// An artist picture was refreshed online successfully.
    ArtistPictureRefreshed,
    /// No artist picture was found online.
    ArtistPictureNotFound,
    /// An artist picture operation failed (`error` param).
    ArtistPictureFailed,
    /// All automatic artist pictures were cleared (custom ones preserved).
    ArtistPicturesCleared,
    /// A backup ZIP was exported (`playlists`, `liked`, `covers` params).
    BackupExported,
    /// A playlist ZIP / M3U8 export finished (`name`, `count` params).
    PlaylistExported,
    /// An export (backup, playlist ZIP or M3U8) failed (`error` param).
    ExportFailed,
    /// A backup ZIP import finished (counts in the params).
    BackupImported,
    /// A playlist file import finished (`name`, `matched`, `unmatched` params).
    PlaylistImported,
    /// An import (backup, M3U or link) failed (`error` param).
    ImportFailed,
    /// An import matched nothing in the library.
    ImportEmpty,
    /// An import is already running; this one was refused.
    ImportInProgress,
    /// A playlist was deleted (`name` param); the undo journal carries the restore.
    PlaylistDeleted,
    /// The selected output device disappeared (`device_id`, `device_name` params).
    OutputDeviceLost,
    /// Switching the audio output failed (`error` param).
    OutputSwitchFailed,
    /// The audio engine could not start or stopped (`error` param when known).
    AudioEngineFailed,
    /// Playback failed (`error`, `title` params when known).
    PlaybackFailed,
    /// A crossfade could not begin (`error` param).
    CrossfadeFailed,
    /// Direct output has no volume control; volume stays at 100%.
    DirectVolumeLocked,
    /// Tracks were added to the queue / play next (`count`, `front` params).
    TracksQueued,
    /// Tags were saved (`written`, `failed` params).
    TagsSaved,
    /// Writing tags failed (`error` param).
    TagsSaveFailed,
    /// A listening-history import ran (`imported`, `skipped` params when known).
    ListensImported,
    /// Listening history was exported to a file (`added` param carries the count).
    ListensExported,
    /// A listening-history import was refused or discarded (`error` param).
    ListensImportFailed,
}

impl NoticeCode {
    /// The stable snake-case name of this code, for logs and the CLI event line.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ScanFinished => "scan_finished",
            Self::ScanFailed => "scan_failed",
            Self::ScanCancelled => "scan_cancelled",
            Self::ScanInProgress => "scan_in_progress",
            Self::MissingTracks => "missing_tracks",
            Self::LibraryError => "library_error",
            Self::ReplayGainFinished => "replay_gain_finished",
            Self::ReplayGainCancelled => "replay_gain_cancelled",
            Self::ReplayGainFailed => "replay_gain_failed",
            Self::ReplayGainNotAvailable => "replay_gain_not_available",
            Self::ReplayGainEmpty => "replay_gain_empty",
            Self::ReplayGainAlbumNotFound => "replay_gain_album_not_found",
            Self::ReplayGainStarted => "replay_gain_started",
            Self::LyricsSaved => "lyrics_saved",
            Self::LyricsNotSaved => "lyrics_not_saved",
            Self::LyricsBatchFinished => "lyrics_batch_finished",
            Self::LyricsBatchCancelled => "lyrics_batch_cancelled",
            Self::CoverSet => "cover_set",
            Self::CoverFailed => "cover_failed",
            Self::ArtistPictureSet => "artist_picture_set",
            Self::ArtistPictureReset => "artist_picture_reset",
            Self::ArtistPictureRefreshed => "artist_picture_refreshed",
            Self::ArtistPictureNotFound => "artist_picture_not_found",
            Self::ArtistPictureFailed => "artist_picture_failed",
            Self::ArtistPicturesCleared => "artist_pictures_cleared",
            Self::BackupExported => "backup_exported",
            Self::PlaylistExported => "playlist_exported",
            Self::ExportFailed => "export_failed",
            Self::BackupImported => "backup_imported",
            Self::PlaylistImported => "playlist_imported",
            Self::ImportFailed => "import_failed",
            Self::ImportEmpty => "import_empty",
            Self::ImportInProgress => "import_in_progress",
            Self::PlaylistDeleted => "playlist_deleted",
            Self::OutputDeviceLost => "output_device_lost",
            Self::OutputSwitchFailed => "output_switch_failed",
            Self::AudioEngineFailed => "audio_engine_failed",
            Self::PlaybackFailed => "playback_failed",
            Self::CrossfadeFailed => "crossfade_failed",
            Self::DirectVolumeLocked => "direct_volume_locked",
            Self::TracksQueued => "tracks_queued",
            Self::TagsSaved => "tags_saved",
            Self::TagsSaveFailed => "tags_save_failed",
            Self::ListensImported => "listens_imported",
            Self::ListensExported => "listens_exported",
            Self::ListensImportFailed => "listens_import_failed",
        }
    }
}
