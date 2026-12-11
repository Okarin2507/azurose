//! WP1.3 probes: the existing `azurose-linux` MPRIS service, tray icon and XDG portal file
//! chooser, running on Rust threads next to Flutter's GTK main loop.

use std::sync::{Mutex, OnceLock};

use anyhow::anyhow;
use azurose_linux::{MprisCommand, MprisService, MprisState, TrayCommand, TrayService};
use tokio::sync::mpsc;

use super::player::{self, PlayerEvent};

/// Player events mirrored into the MPRIS state (title, playback status).
static MPRIS_TX: OnceLock<mpsc::UnboundedSender<MprisUpdate>> = OnceLock::new();

enum MprisUpdate {
    Track { title: String, artist: String, album: String, art: Option<String> },
    Paused(bool),
    Duration(f64),
}

pub(crate) fn observe(ev: &PlayerEvent) {
    let Some(tx) = MPRIS_TX.get() else { return };
    let update = match ev {
        PlayerEvent::Track { title, artist, album, thumb_path, .. } => MprisUpdate::Track {
            title: title.clone(),
            artist: artist.clone(),
            album: album.clone(),
            art: thumb_path.clone(),
        },
        PlayerEvent::Paused { paused } => MprisUpdate::Paused(*paused),
        PlayerEvent::Duration { secs } => MprisUpdate::Duration(*secs),
        _ => return,
    };
    let _ = tx.send(update);
}

static STARTED: Mutex<bool> = Mutex::new(false);

/// Starts MPRIS and the tray icon. Call after `init_spike`. Errors are reported, not fatal: a
/// session without a tray host still runs the rest of the checks.
pub async fn start_desktop_services() -> anyhow::Result<Vec<String>> {
    {
        let mut started = STARTED.lock().map_err(|_| anyhow!("poisoned"))?;
        if *started {
            return Ok(vec!["already started".into()]);
        }
        *started = true;
    }
    let rt = player::spike_runtime().ok_or_else(|| anyhow!("init_spike was not called"))?;
    let status = rt
        .spawn(async {
            let mut status = Vec::new();
            match MprisService::start().await {
                Ok((mpris, cmds)) => {
                    status.push("mpris: ok".to_owned());
                    run_mpris(mpris, cmds);
                }
                Err(e) => status.push(format!("mpris: {e}")),
            }
            match TrayService::start().await {
                Ok((tray, cmds)) => {
                    status.push("tray: ok".to_owned());
                    tray.update_title("Azurose spike".to_owned()).await;
                    run_tray(tray, cmds);
                }
                Err(e) => status.push(format!("tray: {e}")),
            }
            status
        })
        .await?;
    Ok(status)
}

fn run_mpris(mpris: MprisService, mut cmds: mpsc::UnboundedReceiver<MprisCommand>) {
    let (tx, mut updates) = mpsc::unbounded_channel();
    let _ = MPRIS_TX.set(tx);
    let mpris = std::sync::Arc::new(mpris);
    let m = mpris.clone();
    tokio::spawn(async move {
        let mut state = MprisState::default();
        while let Some(u) = updates.recv().await {
            match u {
                MprisUpdate::Track { title, artist, album, art } => {
                    state.track_id = Some(format!("{title}|{album}"));
                    state.title = Some(title);
                    state.artist = Some(artist);
                    state.album = Some(album);
                    state.art_url = art.map(|p| format!("file://{p}"));
                    state.playback_status = "Playing".to_owned();
                }
                MprisUpdate::Paused(p) => {
                    state.playback_status = if p { "Paused" } else { "Playing" }.to_owned();
                }
                MprisUpdate::Duration(secs) => state.length_us = (secs * 1e6) as i64,
            }
            m.update_state(state.clone()).await;
        }
    });
    tokio::spawn(async move {
        let _keep = mpris;
        while let Some(cmd) = cmds.recv().await {
            let r = match cmd {
                MprisCommand::PlayPause | MprisCommand::Play | MprisCommand::Pause => {
                    player::toggle_pause()
                }
                MprisCommand::Next => player::next(),
                MprisCommand::Previous => player::previous(),
                MprisCommand::SetPositionUs(us) => player::seek(us as f64 / 1e6),
                MprisCommand::SetVolume(v) => player::set_volume(v),
                MprisCommand::Raise => {
                    player::emit_window("show");
                    Ok(())
                }
                MprisCommand::Quit => {
                    player::emit_window("quit");
                    Ok(())
                }
                _ => Ok(()),
            };
            if let Err(e) = r {
                eprintln!("mpris command failed: {e}");
            }
        }
    });
}

fn run_tray(tray: TrayService, mut cmds: mpsc::UnboundedReceiver<TrayCommand>) {
    tokio::spawn(async move {
        let _keep = tray;
        while let Some(cmd) = cmds.recv().await {
            match cmd {
                TrayCommand::ToggleWindow => player::emit_window("toggle"),
                TrayCommand::ShowWindow => player::emit_window("show"),
                TrayCommand::Quit => player::emit_window("quit"),
                _ => {}
            }
        }
    });
}

/// XDG portal file chooser (the same `ashpd` path the iced app uses).
pub async fn pick_music_files() -> anyhow::Result<Vec<String>> {
    let rt = player::spike_runtime().ok_or_else(|| anyhow!("init_spike was not called"))?;
    let files = rt
        .spawn(azurose_linux::pick_music_files())
        .await?
        .map_err(|e| anyhow!("portal: {e}"))?;
    Ok(files.into_iter().map(|p| p.display().to_string()).collect())
}
