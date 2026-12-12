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
        self.shutdown_ytm_video();
        self.reset_ytm_video();
        if let Some(cancel) = &self.library.scan_cancel {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        if let Some(cancel) = &self.replaygain.cancel {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        if let Some(cancel) = &self.lyrics.batch_cancel {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        if let Some(cancel) = self.lyrics.cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        self.library.watcher = None;
        self.library.watch_rx = None;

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

        // Briefly drain in-flight tag writes, imports, or an active ReplayGain batch before
        // flushing state.
        let deadline = tokio::time::Instant::now() + Duration::from_millis(350);
        if self.tags.in_flight
            && let Some(rx) = self.tags.done_rx.as_mut()
            && let Ok(Some(res)) = tokio::time::timeout_at(deadline, rx.recv()).await
        {
            self.handle_tag_done(res).await;
        }
        if self.playlists.import_in_flight
            && let Some(rx) = self.playlists.io_rx.as_mut()
            && let Ok(Some(done)) = tokio::time::timeout_at(deadline, rx.recv()).await
        {
            self.handle_playlist_io_done(done).await;
        }
        if self.replaygain.cancel.is_some()
            && let Some(rx) = self.replaygain.msg_rx.as_mut()
            && let Ok(Some(crate::handlers::replaygain::RgMsg::Done(done))) =
                tokio::time::timeout(Duration::from_millis(1000), rx.recv()).await
        {
            self.handle_replay_gain_done(done).await;
        }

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
        self.shutdown_tags();
        self.shutdown_playlists();
        self.shutdown_replay_gain();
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
