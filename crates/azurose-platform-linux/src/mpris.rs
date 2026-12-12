use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, RwLock};

use azurose_core::platform::{LoopStatus, MediaCommand, MediaSession, PlaybackStatus};
use tokio::sync::mpsc;
use tracing::{debug, warn};
use zbus::object_server::SignalEmitter;
use zbus::{ObjectPath, OwnedObjectPath, OwnedVariant, Variant};

/// A valid, unique MPRIS track id for a track id (its file path): a hash under the app's own
/// namespace, since the spec reserves `/org/mpris`.
pub fn track_object_path(track_id: &str) -> String {
    let hash = crate::fnv1a_64(track_id.as_bytes());
    format!("/org/azurose/track/t{hash:016x}")
}

/// Positions further apart than this are a jump (seek, restart) and get a `Seeked` signal.
const SEEK_JUMP_US: u64 = 2_000_000;

fn playback_status_str(status: PlaybackStatus) -> &'static str {
    match status {
        PlaybackStatus::Stopped => "Stopped",
        PlaybackStatus::Playing => "Playing",
        PlaybackStatus::Paused => "Paused",
    }
}

fn loop_status_str(status: LoopStatus) -> &'static str {
    match status {
        LoopStatus::None => "None",
        LoopStatus::Track => "Track",
        LoopStatus::Playlist => "Playlist",
    }
}

fn loop_status_from_str(status: &str) -> LoopStatus {
    match status {
        "Track" => LoopStatus::Track,
        "Playlist" => LoopStatus::Playlist,
        _ => LoopStatus::None,
    }
}

fn metadata_map(session: &MediaSession) -> HashMap<String, OwnedVariant> {
    let mut map = HashMap::new();
    let Some(id) = session.track_id.as_deref() else {
        return map;
    };
    let obj_str = track_object_path(id);
    if let Ok(path) = ObjectPath::try_from(obj_str.as_str())
        && let Ok(val) = OwnedVariant::try_from(Variant::from(path))
    {
        map.insert("mpris:trackid".to_owned(), val);
    }
    if let Some(title) = session.title.as_deref()
        && !title.is_empty()
        && let Ok(val) = OwnedVariant::try_from(Variant::from(title))
    {
        map.insert("xesam:title".to_owned(), val);
    }
    if let Some(artist) = session.artist.as_deref()
        && !artist.is_empty()
        && let Ok(val) = OwnedVariant::try_from(Variant::from(vec![artist.to_owned()]))
    {
        map.insert("xesam:artist".to_owned(), val);
    }
    if let Some(album) = session.album.as_deref()
        && !album.is_empty()
        && let Ok(val) = OwnedVariant::try_from(Variant::from(album))
    {
        map.insert("xesam:album".to_owned(), val);
    }
    if let Some(art_url) = session.art_url.as_deref()
        && !art_url.is_empty()
        && let Ok(val) = OwnedVariant::try_from(Variant::from(art_url))
    {
        map.insert("mpris:artUrl".to_owned(), val);
    }
    if session.length_us > 0
        && let Ok(val) = OwnedVariant::try_from(Variant::from(session.length_us))
    {
        map.insert("mpris:length".to_owned(), val);
    }
    map
}

struct MediaPlayer2Root {
    cmd_tx: mpsc::UnboundedSender<MediaCommand>,
}

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl MediaPlayer2Root {
    #[zbus(property)]
    async fn can_quit(&self) -> bool {
        true
    }

    #[zbus(property)]
    async fn can_raise(&self) -> bool {
        true
    }

    #[zbus(property)]
    async fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property)]
    async fn identity(&self) -> &str {
        "Azurose"
    }

    #[zbus(property)]
    async fn desktop_entry(&self) -> &str {
        "azurose"
    }

    #[zbus(property)]
    async fn supported_uri_schemes(&self) -> Vec<String> {
        vec!["file".to_owned()]
    }

    #[zbus(property)]
    async fn supported_mime_types(&self) -> Vec<String> {
        vec![
            "audio/flac".to_owned(),
            "audio/mpeg".to_owned(),
            "audio/ogg".to_owned(),
            "audio/mp4".to_owned(),
            "audio/wav".to_owned(),
            "audio/x-wav".to_owned(),
            "audio/opus".to_owned(),
        ]
    }

    async fn raise(&self) {
        let _ = self.cmd_tx.send(MediaCommand::Raise);
    }

    async fn quit(&self) {
        let _ = self.cmd_tx.send(MediaCommand::Quit);
    }
}

struct MediaPlayer2Player {
    state: Arc<RwLock<MediaSession>>,
    /// Live playback position, updated on every poll without a PropertiesChanged signal
    /// (clients read Position on demand, as the spec intends).
    position_us: Arc<AtomicI64>,
    cmd_tx: mpsc::UnboundedSender<MediaCommand>,
}

impl MediaPlayer2Player {
    fn read_with<R>(&self, f: impl FnOnce(&MediaSession) -> R) -> R {
        match self.state.read() {
            Ok(g) => f(&g),
            Err(p) => f(&p.into_inner()),
        }
    }
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl MediaPlayer2Player {
    #[zbus(property)]
    async fn playback_status(&self) -> String {
        self.read_with(|s| playback_status_str(s.status).to_owned())
    }

    #[zbus(property)]
    async fn loop_status(&self) -> String {
        self.read_with(|s| loop_status_str(s.loop_status).to_owned())
    }

    #[zbus(property)]
    async fn set_loop_status(&self, status: String) {
        let _ = self.cmd_tx.send(MediaCommand::SetLoopStatus(loop_status_from_str(&status)));
    }

    #[zbus(property)]
    async fn rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    async fn set_rate(&self, _rate: f64) {}

    #[zbus(property)]
    async fn shuffle(&self) -> bool {
        self.read_with(|s| s.shuffle)
    }

    #[zbus(property)]
    async fn set_shuffle(&self, shuffle: bool) {
        let _ = self.cmd_tx.send(MediaCommand::SetShuffle(shuffle));
    }

    #[zbus(property)]
    async fn metadata(&self) -> HashMap<String, OwnedVariant> {
        self.read_with(metadata_map)
    }

    #[zbus(property)]
    async fn volume(&self) -> f64 {
        self.read_with(|s| s.volume)
    }

    #[zbus(property)]
    async fn set_volume(&self, volume: f64) {
        if !volume.is_finite() {
            return;
        }
        let _ = self
            .cmd_tx
            .send(MediaCommand::SetVolume(volume.clamp(0.0, 1.0)));
    }

    #[zbus(property)]
    async fn position(&self) -> i64 {
        self.position_us.load(Ordering::Relaxed)
    }

    #[zbus(property)]
    async fn minimum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    async fn maximum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    async fn can_go_next(&self) -> bool {
        self.read_with(|s| s.can_go_next)
    }

    #[zbus(property)]
    async fn can_go_previous(&self) -> bool {
        self.read_with(|s| s.can_go_previous)
    }

    #[zbus(property)]
    async fn can_play(&self) -> bool {
        self.read_with(|s| s.can_play)
    }

    #[zbus(property)]
    async fn can_pause(&self) -> bool {
        self.read_with(|s| s.can_pause)
    }

    #[zbus(property)]
    async fn can_seek(&self) -> bool {
        self.read_with(|s| s.can_seek)
    }

    #[zbus(property)]
    async fn can_control(&self) -> bool {
        true
    }

    async fn next(&self) {
        let _ = self.cmd_tx.send(MediaCommand::Next);
    }

    async fn previous(&self) {
        let _ = self.cmd_tx.send(MediaCommand::Previous);
    }

    async fn pause(&self) {
        let _ = self.cmd_tx.send(MediaCommand::Pause);
    }

    async fn play_pause(&self) {
        let _ = self.cmd_tx.send(MediaCommand::PlayPause);
    }

    async fn stop(&self) {
        let _ = self.cmd_tx.send(MediaCommand::Stop);
    }

    async fn play(&self) {
        let _ = self.cmd_tx.send(MediaCommand::Play);
    }

    async fn seek(&self, offset: i64) {
        let _ = self.cmd_tx.send(MediaCommand::SeekBy(offset));
    }

    async fn set_position(&self, track_id: OwnedObjectPath, position: i64) {
        if !position_matches_track(&self.state, track_id.as_str(), position) {
            return;
        }
        let _ = self.cmd_tx.send(MediaCommand::SeekTo(position));
    }

    async fn open_uri(&self, _uri: String) {}

    #[zbus(signal)]
    async fn seeked(emitter: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;
}

fn position_matches_track(state: &RwLock<MediaSession>, obj_path: &str, position_us: i64) -> bool {
    if position_us < 0 {
        return false;
    }
    let guard = state.read().unwrap_or_else(|p| p.into_inner());
    let Some(id) = guard.track_id.as_deref() else {
        return false;
    };
    if track_object_path(id) != obj_path {
        return false;
    }
    guard.length_us <= 0 || position_us <= guard.length_us
}

struct StateDiff {
    playback_status: bool,
    metadata: bool,
    volume: bool,
    loop_status: bool,
    shuffle: bool,
    can_go_next: bool,
    can_go_previous: bool,
    can_play: bool,
    can_pause: bool,
    can_seek: bool,
}

impl StateDiff {
    fn between(prev: &MediaSession, next: &MediaSession) -> Self {
        Self {
            playback_status: prev.status != next.status,
            metadata: prev.track_id != next.track_id
                || prev.title != next.title
                || prev.artist != next.artist
                || prev.album != next.album
                || prev.art_url != next.art_url
                || prev.length_us != next.length_us,
            volume: (prev.volume - next.volume).abs() > 0.002,
            loop_status: prev.loop_status != next.loop_status,
            shuffle: prev.shuffle != next.shuffle,
            can_go_next: prev.can_go_next != next.can_go_next,
            can_go_previous: prev.can_go_previous != next.can_go_previous,
            can_play: prev.can_play != next.can_play,
            can_pause: prev.can_pause != next.can_pause,
            can_seek: prev.can_seek != next.can_seek,
        }
    }
}

const MPRIS_PATH: &str = "/org/mpris/MediaPlayer2";
const MPRIS_BUS_NAME: &str = "org.mpris.MediaPlayer2.azurose";

pub struct MprisService {
    conn: zbus::Connection,
    state: Arc<RwLock<MediaSession>>,
    position_us: Arc<AtomicI64>,
}

impl MprisService {
    pub async fn start() -> Result<(Self, mpsc::UnboundedReceiver<MediaCommand>), String> {
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let state = Arc::new(RwLock::new(MediaSession::default()));
        let position_us = Arc::new(AtomicI64::new(0));

        let root = MediaPlayer2Root {
            cmd_tx: cmd_tx.clone(),
        };
        let player = MediaPlayer2Player {
            state: Arc::clone(&state),
            position_us: Arc::clone(&position_us),
            cmd_tx,
        };

        let conn = zbus::connection::Builder::session()
            .name(MPRIS_BUS_NAME)
            .serve_at(MPRIS_PATH, root)
            .serve_at(MPRIS_PATH, player)
            .build()
            .await
            .map_err(|e| format!("MPRIS D-Bus connection failed: {e}"))?;

        debug!(bus_name = MPRIS_BUS_NAME, "MPRIS service started");
        Ok((
            Self {
                conn,
                state,
                position_us,
            },
            cmd_rx,
        ))
    }

    /// Updates the live position. Emits `Seeked` only when it jumped by more than 2 s
    /// during active playback; ordinary progress and non-playing state are silent.
    pub async fn update_position(&self, position_us: i64) {
        let pos = position_us.max(0);
        let prev = self.position_us.swap(pos, Ordering::Relaxed);
        let is_playing = self
            .state
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .status
            == PlaybackStatus::Playing;
        if is_playing && prev >= 0 && pos.abs_diff(prev) > SEEK_JUMP_US {
            self.emit_seeked(pos).await;
        }
    }

    /// An explicit seek: stores the position and always emits `Seeked`.
    pub async fn seeked_to(&self, position_us: i64) {
        let pos = position_us.max(0);
        self.position_us.store(pos, Ordering::Relaxed);
        self.emit_seeked(pos).await;
    }

    pub async fn update_state(&self, next: MediaSession) {
        self.position_us
            .store(next.position_us.max(0), Ordering::Relaxed);
        let diff = {
            let mut guard = match self.state.write() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            let prev = std::mem::replace(&mut *guard, next);
            StateDiff::between(&prev, &guard)
        };

        let Ok(iface) = self
            .conn
            .object_server()
            .interface::<_, MediaPlayer2Player>(MPRIS_PATH)
            .await
        else {
            return;
        };
        let emitter = iface.signal_emitter();
        let player = iface.get().await;

        if diff.playback_status
            && let Err(e) = player.playback_status_changed(emitter).await
        {
            warn!(error = %e, "Failed emitting MPRIS PlaybackStatus change");
        }
        if diff.metadata {
            let _ = player.metadata_changed(emitter).await;
        }
        if diff.volume {
            let _ = player.volume_changed(emitter).await;
        }
        if diff.loop_status {
            let _ = player.loop_status_changed(emitter).await;
        }
        if diff.shuffle {
            let _ = player.shuffle_changed(emitter).await;
        }
        if diff.can_go_next {
            let _ = player.can_go_next_changed(emitter).await;
        }
        if diff.can_go_previous {
            let _ = player.can_go_previous_changed(emitter).await;
        }
        if diff.can_play {
            let _ = player.can_play_changed(emitter).await;
        }
        if diff.can_pause {
            let _ = player.can_pause_changed(emitter).await;
        }
        if diff.can_seek {
            let _ = player.can_seek_changed(emitter).await;
        }
    }

    pub async fn emit_seeked(&self, position_us: i64) {
        if let Ok(iface) = self
            .conn
            .object_server()
            .interface::<_, MediaPlayer2Player>(MPRIS_PATH)
            .await
        {
            let _ = MediaPlayer2Player::seeked(iface.signal_emitter(), position_us.max(0)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trackid_of(id: &str) -> String {
        let state = MediaSession {
            track_id: Some(id.to_owned()),
            ..MediaSession::default()
        };
        let map = metadata_map(&state);
        let val = map.get("mpris:trackid").expect("trackid present");
        let path = ObjectPath::try_from(val.clone()).expect("trackid is an object path");
        path.as_str().to_owned()
    }

    #[test]
    fn trackid_and_set_position_guards() {
        let ids = [
            "/music/Ado/01 唱.flac",
            "/music/Ado/01 踊.flac",
            "/music/Ado/01 __.flac",
            "/music/Ado/01 ..flac",
            "",
            "/music/a b/c#d?.flac",
        ];
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            let path = trackid_of(id);
            assert!(path.starts_with("/org/azurose/track/"), "{path}");
            assert!(!path.starts_with("/org/mpris"));
            assert!(ObjectPath::try_from(path.as_str()).is_ok());
            assert_eq!(path, track_object_path(id), "stable across calls");
            assert!(seen.insert(path), "duplicate trackid for {id:?}");
        }
        assert!(metadata_map(&MediaSession::default()).is_empty());

        let state = RwLock::new(MediaSession {
            track_id: Some("/music/a.flac".to_owned()),
            length_us: 10_000_000,
            ..MediaSession::default()
        });
        let valid_obj = track_object_path("/music/a.flac");
        let wrong_obj = track_object_path("/music/b.flac");
        assert!(position_matches_track(&state, &valid_obj, 5_000_000));
        assert!(!position_matches_track(&state, &valid_obj, -1));
        assert!(!position_matches_track(&state, &valid_obj, 10_000_001));
        assert!(!position_matches_track(&state, &wrong_obj, 5_000_000));
    }

    #[tokio::test]
    #[ignore = "requires a D-Bus session bus"]
    async fn mpris_service_registers_on_the_session_bus() {
        let (service, _commands) = MprisService::start()
            .await
            .expect("MPRIS needs a session bus");
        service
            .update_state(MediaSession {
                status: PlaybackStatus::Playing,
                track_id: Some("/music/test.flac".to_owned()),
                title: Some("Test".to_owned()),
                ..MediaSession::default()
            })
            .await;
    }

    #[test]
    fn a_media_session_maps_to_the_mpris_properties() {
        let session = MediaSession {
            status: PlaybackStatus::Playing,
            track_id: Some("/music/01.flac".to_owned()),
            title: Some("Title".to_owned()),
            artist: Some("Artist".to_owned()),
            album: Some("Album".to_owned()),
            art_url: Some("file:///covers/a.jpg".to_owned()),
            length_us: 10_000_000,
            position_us: 2_000_000,
            volume: 0.75,
            can_go_next: true,
            can_go_previous: false,
            can_play: true,
            can_pause: true,
            can_seek: true,
            loop_status: LoopStatus::Track,
            shuffle: true,
        };
        assert_eq!(playback_status_str(session.status), "Playing");
        assert_eq!(loop_status_str(session.loop_status), "Track");
        let map = metadata_map(&session);
        for key in [
            "mpris:trackid",
            "xesam:title",
            "xesam:artist",
            "xesam:album",
            "mpris:artUrl",
            "mpris:length",
        ] {
            assert!(map.contains_key(key), "missing {key}");
        }
        assert!(metadata_map(&MediaSession::default()).is_empty());
        assert_eq!(loop_status_from_str("Playlist"), LoopStatus::Playlist);
        assert_eq!(loop_status_from_str("Track"), LoopStatus::Track);
        assert_eq!(loop_status_from_str("None"), LoopStatus::None);
        assert_eq!(loop_status_from_str("garbage"), LoopStatus::None);
    }
}
