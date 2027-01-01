//! Cross-platform OS shutdown signals for the coordinator.
//!
//! On Unix, installs Tokio `SIGTERM`/`SIGINT` streams and reconciles them with the early signal
//! latch ([`crate::early_signal`]). On Windows, keeps a persistent `Ctrl+C` stream
//! (`tokio::signal::windows::CtrlC`) created once at runtime startup.

use std::future::pending;

/// Which OS shutdown signal woke the coordinator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShutdownSignal {
    #[cfg_attr(not(unix), allow(dead_code))]
    Term,
    #[cfg_attr(not(any(unix, windows)), allow(dead_code))]
    Int,
}

impl ShutdownSignal {
    /// Human-readable name for shutdown logs.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Term => "SIGTERM",
            Self::Int => {
                if cfg!(windows) {
                    "Ctrl+C"
                } else {
                    "SIGINT"
                }
            }
        }
    }
}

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
    #[cfg(windows)]
    ctrl_c: Option<tokio::signal::windows::CtrlC>,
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
        #[cfg(windows)]
        {
            let _ = crate::early_signal::take_early_shutdown_signal();
            Self {
                ctrl_c: tokio::signal::windows::ctrl_c().ok(),
            }
        }
        #[cfg(not(any(unix, windows)))]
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

    /// Waits for the next OS shutdown signal (`SIGTERM`/`SIGINT` on Unix, `Ctrl+C` on Windows).
    ///
    /// A single method avoids borrowing `ShutdownSignals` mutably twice in outer `tokio::select!`
    /// blocks while keeping disjoint field borrows inside.
    pub(crate) async fn recv(&mut self) -> ShutdownSignal {
        #[cfg(unix)]
        {
            let sigterm = &mut self.sigterm;
            let sigint = &mut self.sigint;
            tokio::select! {
                _ = async {
                    match sigterm.as_mut() {
                        Some(stream) => { stream.recv().await; }
                        None => pending::<()>().await,
                    }
                } => ShutdownSignal::Term,
                _ = async {
                    match sigint.as_mut() {
                        Some(stream) => { stream.recv().await; }
                        None => pending::<()>().await,
                    }
                } => ShutdownSignal::Int,
            }
        }
        #[cfg(windows)]
        {
            match self.ctrl_c.as_mut() {
                Some(stream) => {
                    if stream.recv().await.is_some() {
                        ShutdownSignal::Int
                    } else {
                        pending::<ShutdownSignal>().await
                    }
                }
                None => pending::<ShutdownSignal>().await,
            }
        }
        #[cfg(not(any(unix, windows)))]
        {
            pending::<ShutdownSignal>().await
        }
    }
}
