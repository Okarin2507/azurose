//! Line output that survives a closed stdout.
//!
//! `--events` is a trace for scripts and pipes (`azurose-cli play --events … | head`). Rust ignores
//! `SIGPIPE`, so a plain `println!` would panic on the broken pipe. Every stdout write goes through
//! [`Out`] instead: the first failed write marks the stream broken, later writes are dropped, and
//! the caller treats that as a clean shutdown (the run still shuts the engine down and exits 0).

use std::fmt;
use std::io::Write;

/// Process stdout with broken-pipe handling.
pub(crate) struct Out {
    broken: bool,
}

impl Out {
    pub(crate) fn new() -> Self {
        Self { broken: false }
    }

    /// Whether stdout is gone; no further write can succeed.
    pub(crate) fn is_broken(&self) -> bool {
        self.broken
    }

    /// Writes one line through a locked stdout. Returns `false` once stdout is broken.
    pub(crate) fn line(&mut self, text: impl fmt::Display) -> bool {
        if self.broken {
            return false;
        }
        let mut stdout = std::io::stdout().lock();
        let result = writeln!(stdout, "{text}").and_then(|()| stdout.flush());
        if result.is_err() {
            self.broken = true;
            return false;
        }
        true
    }

    /// Writes `args` verbatim (no trailing newline). Returns `false` once stdout is broken.
    pub(crate) fn write(&mut self, args: fmt::Arguments<'_>) -> bool {
        if self.broken {
            return false;
        }
        let mut stdout = std::io::stdout().lock();
        let result = stdout.write_fmt(args).and_then(|()| stdout.flush());
        if result.is_err() {
            self.broken = true;
            return false;
        }
        true
    }
}

impl Default for Out {
    fn default() -> Self {
        Self::new()
    }
}
