//! Windows WASAPI output menu helpers.

use azurose_core::backend::OutputInfo;

use crate::mpv_engine::AudioDevice;

/// Builds deduplicated Windows output menu entries: System Default (`auto`), shared WASAPI
/// endpoints, and WASAPI Exclusive endpoints.
pub(super) fn build_output_infos(
    mpv_devs: &[AudioDevice],
    direct_devs: &[(String, String)],
    _selected: &str,
) -> Vec<OutputInfo> {
    super::wasapi::build_wasapi_output_infos(mpv_devs, direct_devs)
}
