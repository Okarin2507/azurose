//! Crossfade: the pure equal-power policy and the engine-side state of an active fade.
//!
//! The backend executes the fade (it owns the spare stream and the volumes); the engine decides
//! when a fade starts, which pair fades and keeps the 40 ms step timer. Moved from the iced
//! controller's `playback/crossfade.rs`.

mod policy;
mod state;

pub(crate) use policy::CrossfadeMath;
pub(crate) use state::CrossfadeState;
