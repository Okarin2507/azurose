//! Output menu on platforms without the Linux Direct ALSA path.

use azurose_core::backend::OutputInfo;

use crate::mpv_engine::AudioDevice;

/// Builds the output menu: System Default then the shared sinks the backend reported.
pub(super) fn build_output_infos(
    mpv_devs: &[AudioDevice],
    _direct_devs: &[(String, String)],
    _selected: &str,
) -> Vec<OutputInfo> {
    let mut opts = vec![OutputInfo {
        id: "auto".to_owned(),
        label: "System Default".to_owned(),
        is_direct: false,
    }];
    for device in mpv_devs {
        if device.name == "auto" || opts.iter().any(|o| o.id == device.name) {
            continue;
        }
        opts.push(OutputInfo {
            id: device.name.clone(),
            label: device.description.clone(),
            is_direct: false,
        });
    }
    opts
}
