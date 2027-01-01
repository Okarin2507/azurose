//! Cross-platform OS shutdown signals for the coordinator.
//!
//! On Unix, installs Tokio `SIGTERM`/`SIGINT` streams and reconciles them with the early signal
//! latch ([`crate::early_signal`]). On Windows, listens for `Ctrl+C` (`tokio::signal::ctrl_c`)
//! and has no POSIX `SIGTERM`.

use std::future::pending;

/// Platform shutdown signals prepared when the engine runtime starts.
pub(crate) struct ShutdownSignals {
    #[cfg(unix)]
    sigterm: Option<tokio::signal::unix::Signal>,
    #[cfg(unix)]
    sigint: Option<tokio::signal::unix::Signal>,
    #[cfg(unix)]
    early: Option<i32>,
    /// The early latch value read *before* Tokio's streams existed. `None` means a signal seen in
    /// `early` landed in the install window and may also be queued by Tokio.
    #[cfg(unix)]
    early_before_streams: Option<i32>,
}

impl ShutdownSignals {
    /// Installs OS signal streams inside an active Tokio runtime context and consumes the early
    /// shutdown latch.
    pub(crate) fn install_in_runtime() -> Self {
        #[cfg(unix)]
        {
            // Read (without consuming) the latch before Tokio's handlers exist. A signal that
            // lands between this read and the registration is the only one Tokio and the latch can
            // both see; `take_early_shutdown` drains that duplicate. A signal already latched here
            // is *not* drained, so a genuine second SIGTERM during startup still force-exits.
            let early_before_streams = crate::early_signal::early_shutdown_signal();
            let sigterm =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok();
            let sigint =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt()).ok();
            let early = crate::early_signal::take_early_shutdown_signal();
            Self {
                sigterm,
                sigint,
                early,
                early_before_streams,
            }
        }
        #[cfg(not(unix))]
        {
            let _ = crate::early_signal::take_early_shutdown_signal();
            Self {}
        }
    }

    /// Consumes a latched early shutdown signal, draining any duplicate queued by Tokio during
    /// stream registration. Returns `true` when the coordinator must enter signal shutdown now.
    pub(crate) async fn take_early_shutdown(&mut self) -> bool {
        #[cfg(unix)]
        {
            let Some(signal) = self.early.take() else {
                return false;
            };
            if self.early_before_streams.is_none() {
                let duplicate = match signal {
                    libc::SIGTERM => self.sigterm.as_mut(),
                    libc::SIGINT => self.sigint.as_mut(),
                    _ => None,
                };
                if let Some(stream) = duplicate {
                    let _ = tokio::time::timeout(std::time::Duration::ZERO, stream.recv()).await;
                }
            }
            true
        }
        #[cfg(not(unix))]
        {
            false
        }
    }

    /// Waits for `SIGTERM` on Unix; stays pending on non-Unix platforms.
    pub(crate) async fn recv_sigterm(&mut self) {
        #[cfg(unix)]
        match self.sigterm.as_mut() {
            Some(stream) => {
                stream.recv().await;
            }
            None => pending::<()>().await,
        }
        #[cfg(not(unix))]
        pending::<()>().await
    }

    /// Waits for `SIGINT` on Unix, or `Ctrl+C` on Windows.
    pub(crate) async fn recv_sigint(&mut self) {
        #[cfg(unix)]
        match self.sigint.as_mut() {
            Some(stream) => {
                stream.recv().await;
            }
            None => pending::<()>().await,
        }
        #[cfg(not(unix))]
        {
            if tokio::signal::ctrl_c().await.is_err() {
                pending::<()>().await;
            }
        }
    }
}
