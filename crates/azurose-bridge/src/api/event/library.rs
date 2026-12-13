//! Library change, scan, missing-track and cover events.

use azurose_engine::protocol::event::library as library_events;

/// Most cover paths one event carries. A larger change carries no list and sets `covers_all`,
/// because 20 000 path strings would dwarf every other payload on the stream.
pub const MAX_COVER_PATHS: usize = 256;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LibraryEventKind {
    #[default]
    Changed,
    ScanProgress,
    ScanFinished,
    MissingTracks,
    CoversInvalidated,
    CoversResynced,
    AlbumsDeleteFinished,
    /// An artist picture changed (GAP-B3); see `artist_picture`.
    ArtistPictureChanged,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibraryEvent {
    pub kind: LibraryEventKind,
    pub changed: Option<LibraryChangedDto>,
    pub scan_progress: Option<ScanProgressDto>,
    /// `ScanFinished` reports whether the pass stopped early.
    pub scan_cancelled: Option<bool>,
    pub missing_tracks: Option<MissingTracksDto>,
    /// `CoversInvalidated`/`CoversResynced`: the paths whose pixels must be reloaded. Empty when
    /// `covers_all` is `true`.
    pub covers: Option<Vec<String>>,
    /// `CoversInvalidated`/`CoversResynced`: the change touched more than [`MAX_COVER_PATHS`]
    /// covers, so the UI must reload every cached cover instead of a list.
    pub covers_all: Option<bool>,
    /// `ArtistPictureChanged`: the artist and the picture resolved for them (`None` path when
    /// the artist now has no picture).
    pub artist_picture: Option<ArtistPictureChangedDto>,
}

impl LibraryEvent {
    fn new(kind: LibraryEventKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }
}

impl From<library_events::Event> for LibraryEvent {
    fn from(event: library_events::Event) -> Self {
        use library_events::Event as E;
        match event {
            E::Changed {
                generation,
                album_count,
                track_count,
                library_folder_count,
                restored_from_backup,
            } => Self {
                changed: Some(LibraryChangedDto {
                    generation,
                    album_count,
                    track_count,
                    library_folder_count,
                    restored_from_backup,
                }),
                ..Self::new(LibraryEventKind::Changed)
            },
            E::ScanProgress {
                phase,
                scanned,
                total,
            } => Self {
                scan_progress: Some(ScanProgressDto {
                    phase,
                    scanned,
                    total,
                }),
                ..Self::new(LibraryEventKind::ScanProgress)
            },
            E::ScanFinished { cancelled } => Self {
                scan_cancelled: Some(cancelled),
                ..Self::new(LibraryEventKind::ScanFinished)
            },
            E::MissingTracks { count, roots } => Self {
                missing_tracks: Some(MissingTracksDto {
                    count,
                    roots: path_strings(roots),
                }),
                ..Self::new(LibraryEventKind::MissingTracks)
            },
            E::CoversInvalidated(paths) => {
                let (covers, all) = cover_paths(paths);
                Self {
                    covers: Some(covers),
                    covers_all: Some(all),
                    ..Self::new(LibraryEventKind::CoversInvalidated)
                }
            }
            E::CoversResynced(paths) => {
                let (covers, all) = cover_paths(paths);
                Self {
                    covers: Some(covers),
                    covers_all: Some(all),
                    ..Self::new(LibraryEventKind::CoversResynced)
                }
            }
            E::AlbumsDeleteFinished => Self::new(LibraryEventKind::AlbumsDeleteFinished),
            E::ArtistPictureChanged {
                artist_key,
                path,
                custom,
            } => Self {
                artist_picture: Some(ArtistPictureChangedDto {
                    artist_key,
                    path: path.map(|p| p.to_string_lossy().into_owned()),
                    custom,
                }),
                ..Self::new(LibraryEventKind::ArtistPictureChanged)
            },
        }
    }
}

/// The path list, or an empty list plus the "reload everything" flag above the cap.
fn cover_paths(paths: Vec<std::path::PathBuf>) -> (Vec<String>, bool) {
    if paths.len() > MAX_COVER_PATHS {
        (Vec::new(), true)
    } else {
        (path_strings(paths), false)
    }
}

fn path_strings(paths: Vec<std::path::PathBuf>) -> Vec<String> {
    paths
        .into_iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryChangedDto {
    pub generation: u64,
    pub album_count: u32,
    pub track_count: u32,
    /// Configured library folders; zero means no library source (first run).
    pub library_folder_count: u32,
    pub restored_from_backup: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanProgressDto {
    pub phase: String,
    pub scanned: usize,
    pub total: usize,
}

/// `ArtistPictureChanged` payload: the canonical 1.0 artist key and the picture resolved for
/// them now (`path = None` when the artist has no picture).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistPictureChangedDto {
    pub artist_key: String,
    pub path: Option<String>,
    /// True when `path` is a user-customized picture, false for an auto-fetched one.
    pub custom: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingTracksDto {
    pub count: usize,
    pub roots: Vec<String>,
}
