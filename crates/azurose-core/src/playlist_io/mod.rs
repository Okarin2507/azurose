//! Playlist import/export and the backup ZIP container.
//!
//! M3U/M3U8 parsing and writing, the Android 1.0.1 path mapper, and the hardened ZIP64 backup
//! reader/writer. The backup data semantics live in [`crate::backup`]; this module only owns the
//! files and the archive.

mod constants;
mod cover_names;
mod filename;
mod limits;
mod m3u;
mod path_mapper;
mod types;
mod util;
mod zip_export;
pub(crate) mod zip_read;

pub use constants::SAF_PREFIX;
pub use cover_names::{
    BackupBundle, BackupCoverFile, BackupListenFile, android_export_cover_name,
    is_android_cover_filename, is_content_cover_filename,
};
pub(crate) use cover_names::{extract_cover_basename, validate_import_cover_filename};
pub(crate) use filename::{FILE_COLLECTIONS, FILE_SETTINGS, FILE_STATS, PLAYLIST_COVER_PREFIX};
pub use filename::suggest_export_filename;
pub use limits::{
    ARCHIVE_IGNORED_RATIO_GRACE_BYTES, MAX_ARCHIVE_IGNORED_BYTES, MAX_ARCHIVE_IGNORED_RATIO,
    MAX_ARCHIVE_SCANNED_ENTRIES, MAX_ARCHIVE_TOTAL_BYTES, MAX_BACKUP_COVERS_TOTAL_BYTES,
    MAX_BACKUP_COVER_BYTES, MAX_BACKUP_COVER_COUNT, MAX_BACKUP_JSON_BYTES,
    MAX_BACKUP_LISTENS_TOTAL_BYTES, MAX_BACKUP_LISTEN_FILES, MAX_BACKUP_LISTEN_FILE_BYTES,
    MAX_M3U_BYTES,
};
pub use m3u::{
    M3uEntry, M3uImportResult, ParsedM3u, export_m3u8_file, format_m3u8, import_m3u_file,
    import_m3u_str, parse_m3u,
};
pub use path_mapper::{MapOutcome, TrackPathMapper, normalize_path_segments};
pub use types::PlaylistIoError;
pub(crate) use util::{dedupe_preserving_order, write_file_direct_or_cleanup};
pub use util::claim_next_id;
pub use zip_export::write_backup_zip;
pub use zip_read::{
    ZipArchiveSummary, inspect_backup_zip, inspect_backup_zip_file, read_backup_zip,
};
