//! Clean shutdown: snapshot the session before releasing audio, flush workers, then report
//! `Engine::ShutdownComplete`. Port of `legacy/desktop-iced/src/controller/mod.rs:881-1003`.

use std::time::Duration;

use tokio::sync::mpsc;
use tracing::{info, warn};

use super::Coordinator;
use crate::persist::PersistMsg;
use crate::protocol::Command;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::WindowAction;

impl Coordinator {
    pub(crate) async fn shutdown(&mut self) {
        self.shutting_down = true;
        self.shutdown_ytm();
        self.reset_ytm_video();

        // Snapshot playback session before stopping audio, then release audio & direct bit-perfect
        // resources FIRST so ALSA PCM, ReserveDevice1, and PipeWire default-sink pinning are freed
        // well ahead of the UI's ForceExit timer.
        self.finalize_listen();
        let (state, active_ids, original_ids) = self.queue.to_session(self.position_s);
        self.mpv.stop_playback();
        if self.direct_card.is_some() || self.reservation.is_some() {
            self.mpv.set_audio_device("null");
        }
        let _ = tokio::time::timeout(Duration::from_millis(1500), async {
            tokio::join!(self.crossfade.shutdown_async(), self.mpv.shutdown_async());
        })
        .await;
        self.teardown_direct_resources().await;

        // TODO(step2b): drain in-flight tag writes, playlist imports and ReplayGain batches here
        // (legacy `mod.rs:914-935`) once those handlers move into the engine.

        let _ = self.persist_tx.send(PersistMsg::SessionQueue {
            state,
            active_ids,
            original_ids,
        });
        if self.settings_dirty_since.take().is_some() {
            let _ = self
                .persist_tx
                .send(PersistMsg::Settings(Box::new(self.settings.clone())));
        }
        self.flush_persist().await;
        self.flush_listens().await;

        if let Some(t) = self.tray.take() {
            let _ = tokio::time::timeout(Duration::from_secs(1), t.shutdown()).await;
        }
        if let Some(rpc) = self.discord_rpc.take() {
            let _ = tokio::time::timeout(Duration::from_secs(1), rpc.shutdown()).await;
        }
        self.mpris = None;
        info!("Controller shut down cleanly");
    }
}

/// Coordinates a signal-triggered shutdown: asks the UI to flush any unsaved UI-local settings
/// (mini-window coordinates, Discogs token) briefly, then runs [`Coordinator::shutdown`] while
/// letting a second `SIGTERM`/`SIGINT` force an immediate exit.
pub(super) async fn run_signal_shutdown(
    coord: &mut Coordinator,
    cmd_rx: &mut mpsc::UnboundedReceiver<Command>,
    sigterm: &mut Option<tokio::signal::unix::Signal>,
    sigint: &mut Option<tokio::signal::unix::Signal>,
) {
    coord.emit(EventKind::Platform(event::platform::Event::WindowCommand(
        WindowAction::Quit,
    )));
    let flush_deadline = tokio::time::Instant::now() + Duration::from_millis(250);
    while let Ok(Some(cmd)) = tokio::time::timeout_at(flush_deadline, cmd_rx.recv()).await {
        match cmd {
            Command::Settings(crate::protocol::command::settings::Command::Update(next)) => {
                coord.apply_updated_settings(*next).await;
            }
            Command::Engine(crate::protocol::command::engine::Command::Shutdown) => break,
            _ => {}
        }
    }
    tokio::select! {
        _ = coord.shutdown() => {}
        _ = async {
            match sigterm.as_mut() {
                Some(s) => { s.recv().await; }
                None => std::future::pending::<()>().await,
            }
        } => {
            warn!("Received second SIGTERM during shutdown; exiting immediately");
            std::process::exit(143);
        }
        _ = async {
            match sigint.as_mut() {
                Some(s) => { s.recv().await; }
                None => std::future::pending::<()>().await,
            }
        } => {
            warn!("Received second SIGINT during shutdown; exiting immediately");
            std::process::exit(130);
        }
    }
    coord.emit(EventKind::Engine(event::engine::Event::ShutdownComplete));
}
