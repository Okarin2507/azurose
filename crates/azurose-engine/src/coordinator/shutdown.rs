//! Clean shutdown: snapshot the session before releasing audio, flush workers, then report
//! `Engine::ShutdownComplete`. Port of `legacy/desktop-iced/src/controller/mod.rs:881-1003`.

use std::time::Duration;

use azurose_core::platform::NullPlatform;
use tokio::sync::mpsc;
use tracing::{info, warn};

use super::Coordinator;
use crate::handlers::playlists::PlaylistIoDone;
use crate::handlers::replaygain::RgMsg;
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
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            self.library.watch_init_rx = None;
            self.library.watcher = None;
            self.library.watch_rx = None;
        }

        // Undo is invalidated by shutdown; a deleted playlist's cover is collected once the
        // collections file no longer references it (after the flush below).
        let undo_cover = self
            .undo
            .take()
            .and_then(|slot| slot.action.cover().map(str::to_owned));
        if let Some(url) = undo_cover.clone() {
            self.unpin_undo_cover(Some(&url));
        }
        // Snapshot the playback session and put it on disk BEFORE stopping the backend. Audio
        // release can take seconds or wedge (mpv, the spare crossfade stream, Direct ALSA and the
        // PipeWire bridge); an exit during that window must not lose the queue and position.
        self.finalize_listen();
        let session = self.queue.to_session(self.position_s);
        let _ = self.persist_tx.send(PersistMsg::SessionQueue(session));
        if self.settings_dirty_since.take().is_some() {
            let _ = self
                .persist_tx
                .send(PersistMsg::Settings(Box::new(self.settings.clone())));
        }
        self.flush_persist().await;
        self.backend.stop();
        self.crossfade.clear();
        // The backend bounds its own stages (mpv + spare 1.5 s, then Direct release and the
        // bridge with their own limits); this is only a backstop against a wedged backend.
        let _ = tokio::time::timeout(Duration::from_secs(8), self.backend.shutdown()).await;

        // Briefly drain in-flight tag writes, imports, or an active ReplayGain batch before
        // flushing state. Each drain loops until the worker's terminal message: a progress message
        // queued before the result must not swallow it.
        let deadline = tokio::time::Instant::now() + Duration::from_millis(350);
        if self.tags.in_flight {
            let mut result = None;
            drain_until(&mut self.tags.done_rx, deadline, |res| {
                result = Some(res);
                true
            })
            .await;
            if let Some(res) = result {
                self.handle_tag_done(res).await;
            }
        }
        if self.playlists.import_in_flight {
            let mut notices = Vec::new();
            let mut done = None;
            drain_until(&mut self.playlists.io_rx, deadline, |msg| match msg {
                PlaylistIoDone::Notice {
                    kind,
                    text,
                    code,
                    params,
                } => {
                    notices.push((kind, text, code, params));
                    false
                }
                terminal => {
                    done = Some(terminal);
                    true
                }
            })
            .await;
            for (kind, text, code, params) in notices {
                self.notice_coded(kind, text, code, params);
            }
            if let Some(done) = done {
                self.handle_playlist_io_done(done).await;
            }
        }
        if self.replaygain.cancel.is_some() {
            let deadline = tokio::time::Instant::now() + Duration::from_millis(1000);
            let mut done = None;
            drain_until(&mut self.replaygain.msg_rx, deadline, |msg| match msg {
                RgMsg::Progress { .. } => false,
                RgMsg::Done(outcome) => {
                    done = Some(outcome);
                    true
                }
            })
            .await;
            if let Some(done) = done {
                self.handle_replay_gain_done(done).await;
            }
        }

        // Anything a drain changed (an import finishing, a saved settings copy) goes out now; the
        // session itself was already flushed before the audio release above.
        if self.settings_dirty_since.take().is_some() {
            let _ = self
                .persist_tx
                .send(PersistMsg::Settings(Box::new(self.settings.clone())));
        }
        self.flush_persist().await;
        self.flush_listens().await;
        if let Some(url) = undo_cover {
            self.pending_undo_cover_gc.push(url);
        }
        // Covers held by a dropped undo slot are unreferenced after the flush.
        self.flush_pending_undo_covers().await;

        if let Some(rpc) = self.discord_rpc.take() {
            let _ = tokio::time::timeout(Duration::from_secs(1), rpc.shutdown()).await;
        }
        self.shutdown_platform().await;
        self.shutdown_tags();
        self.shutdown_playlists();
        self.shutdown_replay_gain();
        info!("Controller shut down cleanly");
    }

    /// Runs [`PlatformServices::shutdown`](azurose_core::platform::PlatformServices::shutdown) on
    /// a blocking thread: it waits (bounded, about a second) for the platform's own teardown —
    /// tray shutdown awaited, MPRIS dropped — and must not stall the actor's runtime while doing
    /// so. The platform is put back afterwards, so it lives until the coordinator drops, which is
    /// after `ShutdownComplete`: `LinuxPlatform` releases single-instance ownership there.
    async fn shutdown_platform(&mut self) {
        const BACKSTOP: Duration = Duration::from_secs(2);
        let platform = std::mem::replace(&mut self.platform, Box::new(NullPlatform));
        let join = tokio::task::spawn_blocking(move || {
            let mut platform = platform;
            platform.shutdown();
            platform
        });
        match tokio::time::timeout(BACKSTOP, join).await {
            Ok(Ok(platform)) => self.platform = platform,
            Ok(Err(err)) => warn!(error = %err, "Platform shutdown task failed"),
            Err(_) => warn!(
                bound = ?BACKSTOP,
                "Platform shutdown exceeded its backstop; continuing"
            ),
        }
    }
}

/// Drains an off-thread worker's messages until `on_msg` reports the terminal one or the deadline
/// passes. A progress message queued before the result must not swallow it.
async fn drain_until<T>(
    rx: &mut Option<mpsc::UnboundedReceiver<T>>,
    deadline: tokio::time::Instant,
    mut on_msg: impl FnMut(T) -> bool,
) {
    let Some(rx) = rx.as_mut() else {
        return;
    };
    loop {
        match tokio::time::timeout_at(deadline, rx.recv()).await {
            Ok(Some(msg)) => {
                if on_msg(msg) {
                    return;
                }
            }
            Ok(None) | Err(_) => return,
        }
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

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime")
            .block_on(future)
    }

    /// A `Progress` queued before `Done` must not make the shutdown drain drop the report.
    #[test]
    fn a_progress_queued_before_done_still_processes_done() {
        block_on(async {
            let (tx, rx) = mpsc::unbounded_channel();
            tx.send(RgMsg::Progress {
                completed: 1,
                total: 2,
            })
            .unwrap();
            tx.send(RgMsg::Done(None)).unwrap();
            let mut rx = Some(rx);
            let mut handled = 0;
            drain_until(
                &mut rx,
                tokio::time::Instant::now() + Duration::from_secs(2),
                |msg| {
                    handled += 1;
                    matches!(msg, RgMsg::Done(_))
                },
            )
            .await;
            assert_eq!(handled, 2, "the Done behind a Progress was dropped");
        });
    }
}
