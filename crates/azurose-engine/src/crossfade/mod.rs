//! Crossfade: the pure equal-power policy/math and the temporary spare-instance manager.

mod manager;
pub(crate) mod policy;

pub(crate) use manager::{CrossfadeManager, FadeStep};
pub(crate) use policy::CrossfadeMath;
