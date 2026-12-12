//! The two-section play queue (O-15).
//!
//! - **`play_next` (user section)** holds the tracks the user inserted, in the order they chose.
//!   "Play next" inserts at the front of the unplayed region, "Add to queue" appends at the end.
//!   This section is never shuffled and never repeated.
//! - **`source`** is the album, playlist, artist, search or radio stream playback was started from:
//!   its play order, its pre-shuffle order (while shuffling), the cursor of the last sourced track
//!   played, and shuffle. Repeat applies to it; `RepeatMode::All` wraps the source only.
//!
//! Playback drains the unplayed user items first, then continues the source after its cursor.
//! Starting a new source keeps the unplayed user items: the start track plays immediately, then
//! the user items, then the rest of the source.

mod editing;
mod model;
mod navigation;
pub(crate) mod session;
mod shuffle;
mod source;
mod tracker;
mod user;

#[cfg(test)]
mod tests;

pub(crate) use editing::MoveResult;
pub(crate) use model::{MpvAdvance, PlaybackQueue};
pub(crate) use tracker::PlayTracker;
