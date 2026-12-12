//! Limits that apply to the backup module's own bookkeeping.

/// How many source roots the import remembers for the post-scan remap (newest kept).
pub const MAX_SAVED_SOURCE_ROOTS: usize = 32;
