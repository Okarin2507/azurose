pub mod backend;
pub mod libmpv;
pub mod mpv_engine;
pub mod video;

pub use libmpv::{LibMpvClient, LibMpvError, MpvEventMsg, MpvValue};
pub use mpv_engine::{
    AO_INIT_FAILED, AudioDevice, AudioPath, EngineEvent, EqualizerConfig, MpvEngine, PeqFilterKind,
    PeqFilterSpec, PlayTarget,
};
pub use video::{VideoFrame, VideoFrameSlot};

impl azurose_core::backend::VideoSurface for VideoFrameSlot {
    fn set_hidden(&self, hidden: bool) {
        VideoFrameSlot::set_hidden(self, hidden);
    }
}
