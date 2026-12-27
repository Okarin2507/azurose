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

    fn set_surface_size(&self, width: u32, height: u32) {
        VideoFrameSlot::set_surface_size(self, width, height);
    }

    fn frame_generation(&self) -> u64 {
        VideoFrameSlot::frame_generation(self)
    }

    fn aspect(&self) -> Option<f32> {
        VideoFrameSlot::aspect(self)
    }

    fn copy_rgba_frame(
        &self,
        dst: &mut [u8],
    ) -> azurose_core::backend::CopyRgbaResult {
        VideoFrameSlot::copy_rgba_frame(self, dst)
    }

    fn set_frame_callback(&self, cb: Option<std::sync::Arc<dyn Fn() + Send + Sync>>) {
        VideoFrameSlot::set_frame_callback(self, cb);
    }
}
