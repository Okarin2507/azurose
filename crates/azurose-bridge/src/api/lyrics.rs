//! Single-track online lyrics: candidate search for the lyric picker and applying the chosen
//! entry (GAP-B2).
//!
//! The search is an async engine query (the picker awaits its candidates); applying a choice is
//! a fire-and-forget command whose result arrives as `Lyrics::Updated` (when the track is
//! playing) plus a `Notice`. The caller picks the save target for its platform: `Sidecar` beside
//! the file on desktop, `Cache` in `lyrics_cache/` on mobile.

use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::lyrics;
use flutter_rust_bridge::frb;

use crate::api::engine::{BridgeError, LyricsSaveTarget, engine, send_or_closed};

pub use azurose_engine::protocol::query::OnlineLyricCandidate;

/// Searches the enabled lyrics providers for one track's metadata ("Search online" / lyric
/// picker). Candidates arrive best-first carrying the text applying one would save; an empty
/// list means every provider answered and none matched.
pub async fn search_online_lyrics(
    title: String,
    artist: String,
    album: String,
    duration_s: Option<f64>,
) -> Result<Vec<OnlineLyricCandidate>, BridgeError> {
    let query = azurose_engine::protocol::query::OnlineLyricsQuery {
        title,
        artist,
        album,
        duration_s,
    };
    Ok(engine()?.search_online_lyrics(query).await?)
}

/// Reloads the current track's lyrics from disk/cache (UX_SPEC §4.6 "Reload").
/// The result arrives as `Lyrics::Updated`. The UI sends this when it attaches
/// after the engine already loaded the track (the snapshot carries no lyrics).
pub fn reload_lyrics() -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Lyrics(lyrics::Command::ReloadCurrent),
    )
}

/// Saves one chosen candidate's text for `track_id` (sidecar `.lrc` or the lyrics cache, per
/// `target`). The result arrives as `Lyrics::Updated` plus a notice.
pub fn apply_lyrics(
    track_id: String,
    text: String,
    target: LyricsSaveTarget,
) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Lyrics(lyrics::Command::ApplyLyrics {
            track_id,
            text,
            target,
        }),
    )
}

// ---------------------------------------------------------------------------------------------
// Mirrored engine / core types
// ---------------------------------------------------------------------------------------------

#[frb(mirror(OnlineLyricCandidate))]
pub struct _OnlineLyricCandidate {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_s: Option<f64>,
    /// The candidate's best text (synced LRC when it has one, else plain lyrics), if any.
    pub text: Option<String>,
    /// Whether `text` carries timestamps.
    pub synced: bool,
    pub instrumental: bool,
    /// Provider label (`LRCLIB`, `NetEase`, `KuGou`, `Lyrics.ovh`).
    pub source: String,
    /// The top candidate of its provider.
    pub best: bool,
}
