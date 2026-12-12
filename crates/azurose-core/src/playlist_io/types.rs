//! The playlist I/O error type.

use thiserror::Error;

use crate::zip_archive::ZipError;

#[derive(Debug, Error)]
pub enum PlaylistIoError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Zip(#[from] ZipError),
    #[error("Playlist file is not valid UTF-8.")]
    InvalidUtf8,
    #[error("Playlist file contains binary data (NUL bytes).")]
    BinaryData,
    #[error("{what} is too large to import (limit {limit}).")]
    TooLarge { what: &'static str, limit: String },
    #[error("Playlist file contains no track entries.")]
    EmptyPlaylist,
    #[error("No tracks in playlist ({total} entries) matched your library.")]
    NoMatchingTracks { total: usize },
    #[error("Backup archive contains no Azurose data files.")]
    EmptyBackup,
    #[error("Invalid JSON in {file}: {message}")]
    InvalidJson { file: &'static str, message: String },
    #[error("Invalid playlist cover '{name}': {reason}")]
    InvalidCover { name: String, reason: &'static str },
    #[error("Image error while importing cover '{name}': {message}")]
    CoverImage { name: String, message: String },
}
