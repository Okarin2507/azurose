//! One process-wide interrupt listener.
//!
//! The listener is installed once at the top of `main`, before the app dir and the engine exist, so
//! an early Ctrl-C is never lost to a not-yet-created signal future. SIGINT and SIGTERM both count
//! as an interrupt; the run loop waits on [`Interrupt::wait`] instead of re-creating
//! `tokio::signal::ctrl_c()` per step.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::Notify;

/// A latch set by the first SIGINT/SIGTERM of the process.
#[derive(Clone)]
pub(crate) struct Interrupt {
    fired: Arc<AtomicBool>,
    notify: Arc<Notify>,
}

impl Interrupt {
    /// Installs the signal listeners and spawns the task that sets the latch.
    ///
    /// The unix streams are registered here, synchronously, so the handlers are active before the
    /// caller does anything else with the process.
    pub(crate) fn install() -> Self {
        let fired = Arc::new(AtomicBool::new(false));
        let notify = Arc::new(Notify::new());
        let task_fired = Arc::clone(&fired);
        let task_notify = Arc::clone(&notify);
        #[cfg(unix)]
        let streams = match (
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt()),
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()),
        ) {
            (Ok(interrupt), Ok(terminate)) => Some((interrupt, terminate)),
            (interrupt, terminate) => {
                if let Err(error) = interrupt {
                    eprintln!("azurose-cli: cannot listen for SIGINT: {error}");
                }
                if let Err(error) = terminate {
                    eprintln!("azurose-cli: cannot listen for SIGTERM: {error}");
                }
                None
            }
        };
        tokio::spawn(async move {
            #[cfg(unix)]
            {
                let Some((mut interrupt, mut terminate)) = streams else {
                    return;
                };
                tokio::select! {
                    _ = interrupt.recv() => {}
                    _ = terminate.recv() => {}
                }
            }
            #[cfg(not(unix))]
            if let Err(error) = tokio::signal::ctrl_c().await {
                eprintln!("azurose-cli: cannot listen for Ctrl-C: {error}");
                return;
            }
            task_fired.store(true, Ordering::SeqCst);
            // `notify_one` stores a permit, so a signal that lands between the flag check and the
            // wait is not lost.
            task_notify.notify_one();
        });
        Self { fired, notify }
    }

    /// Resolves after the first interrupt; later calls return immediately.
    pub(crate) async fn wait(&self) {
        loop {
            if self.fired.load(Ordering::SeqCst) {
                return;
            }
            let notified = self.notify.notified();
            if self.fired.load(Ordering::SeqCst) {
                return;
            }
            notified.await;
        }
    }
}
