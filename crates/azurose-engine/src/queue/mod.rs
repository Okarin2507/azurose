//! The play queue (flat-list model).
//!
//! `tracks` is the play order: what follows the current track is what plays next, in shuffle too.
//! Shuffle stays scoped to the current album or playlist: turning it on keeps the current track
//! first and shuffles the remaining tracks in the queue randomly; turning it off restores the
//! unshuffled queue order at the current track.
//!
//! Tracks queued by hand form a line right after the current track: enqueueing adds to the end of
//! that line, play next inserts at its front. The line plays before the rest of the queue.
//!
//! The two-section model (user "Play next" section + source context, O-15) replaces this flat
//! list in WP3.2 step 3; this step moves the behaviour unchanged.

mod editing;
mod model;
mod navigation;
mod session;
mod shuffle;
mod tracker;

#[cfg(test)]
mod tests;

// The queue is the module API for the step-2 handlers; tests are the only consumers in step 1.
#[allow(unused_imports)]
pub(crate) use model::{MpvAdvance, PlaybackQueue};
#[allow(unused_imports)]
pub(crate) use tracker::PlayTracker;
