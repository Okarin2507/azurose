//! The CLI's single error type.
//!
//! Every failure that ends a command is a [`CliError`]: argument/environment problems map to exit
//! 2, engine and runtime failures to exit 1, and an empty source to exit 3 (see `args::USAGE`).

use crate::args::USAGE_ERROR;

/// A failure that ends the run with a specific exit code.
#[derive(Debug, thiserror::Error)]
pub(crate) enum CliError {
    /// Invalid command line or arguments that do not fit the scanned source.
    #[error("{0}")]
    Usage(String),
    /// Engine, scan, output or playback failure.
    #[error("{0}")]
    Engine(String),
    /// The paths produced no playable tracks.
    #[error("{0}")]
    NothingPlayable(String),
}

impl CliError {
    pub(crate) fn usage(message: impl Into<String>) -> Self {
        Self::Usage(message.into())
    }

    pub(crate) fn engine(message: impl Into<String>) -> Self {
        Self::Engine(message.into())
    }

    pub(crate) fn nothing_playable(message: impl Into<String>) -> Self {
        Self::NothingPlayable(message.into())
    }

    /// The process exit code documented in the usage text.
    pub(crate) fn code(&self) -> u8 {
        match self {
            Self::Usage(_) => USAGE_ERROR,
            Self::Engine(_) => 1,
            Self::NothingPlayable(_) => 3,
        }
    }

    pub(crate) fn message(&self) -> &str {
        match self {
            Self::Usage(message) | Self::Engine(message) | Self::NothingPlayable(message) => {
                message
            }
        }
    }
}
