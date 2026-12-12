//! Size and entry-count budgets shared by the playlist and backup readers/writers.

pub const MAX_M3U_BYTES: usize = 16 * 1024 * 1024;

pub const MAX_BACKUP_JSON_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_BACKUP_COVER_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_BACKUP_COVERS_TOTAL_BYTES: usize = 50 * 1024 * 1024;
pub const MAX_ARCHIVE_TOTAL_BYTES: usize = 64 * 1024 * 1024;
/// Most playlist cover files in one backup (a full + thumb pair per playlist); one value on every
/// platform (desktop 1.0.0 used 499).
pub const MAX_BACKUP_COVER_COUNT: usize = 500;
pub const MAX_ARCHIVE_SCANNED_ENTRIES: usize = 50_000;
pub const MAX_ARCHIVE_IGNORED_BYTES: u64 = 1 << 30;
pub const ARCHIVE_IGNORED_RATIO_GRACE_BYTES: u64 = 8 * 1024 * 1024;
pub const MAX_ARCHIVE_IGNORED_RATIO: u64 = 100;
/// Listening history in a backup (`listens/<year>.jsonl`): its own budget, apart from the JSON
/// and cover limits (a long history is far larger than the other files).
pub const MAX_BACKUP_LISTEN_FILE_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_BACKUP_LISTENS_TOTAL_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_BACKUP_LISTEN_FILES: usize = 200;
