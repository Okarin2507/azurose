//! Pure audio-output helpers: device labels, gains, sink stages and PEQ specs.
//!
//! Port of the free functions in `legacy/desktop-iced/src/controller/audio.rs:36-222`.

use std::path::{Path, PathBuf};

use azurose_audio_linux::{
    AlsaDirect, DirectDevice, HwGain, HwVolume, cubic_db, cubic_level, is_bridge_node_name,
};
use azurose_audio_mpv::{AudioDevice, PeqFilterKind, PeqFilterSpec};
use azurose_core::{CoverPaths, PeqFilterType, PeqProfile};

use crate::protocol::types::DeviceOption;

/// System stage assumed when the DAC's level cannot be read at all (about -18 dB): never full.
pub(super) const UNKNOWN_SINK_STAGE: f64 = 0.5;
/// Ignore system-stage changes smaller than this (slider units) when mirroring external edits.
pub(super) const SINK_STAGE_EPSILON: f64 = 0.005;

/// Crash-recovery record of the user's default sink while the bridge holds the default.
/// Empty content means the key was unset before Azurose pinned it.
pub(super) fn pinned_default_file() -> PathBuf {
    CoverPaths::app_dir().join("direct-default-sink.json")
}

pub(super) fn read_pinned_default(path: &Path) -> Option<Option<String>> {
    let raw = std::fs::read_to_string(path).ok()?;
    let raw = raw.trim();
    Some((!raw.is_empty()).then(|| raw.to_owned()))
}

/// Hardware gain for direct mode: system stage (what PipeWire's sink applied before direct, now
/// the bridge sink's volume) × app volume, both on the cubic curve, plus the track's ReplayGain.
pub(super) fn direct_gain(sink_vol: f64, app_vol: f64, rg_db: f64) -> HwGain {
    HwGain::new(
        sink_vol * app_vol,
        cubic_db(sink_vol) + cubic_db(app_vol) + rg_db,
    )
}

/// New system stage after someone else (alsamixer, the DAC's own buttons) moved the control from
/// `base` to `now`: the same dB step is applied to the system stage, so steps, clamping and
/// rounding in what Azurose wrote never feed back.
///
/// When the previous reading sat at the control's floor or ceiling, what Azurose asked for
/// (`target_db`) was clamped, so the step is measured from that unclamped target instead.
pub(super) fn sink_stage_after_external_change(
    sink_vol: f64,
    target_db: f64,
    base: HwVolume,
    now: HwVolume,
) -> Option<f64> {
    let v = match (base, now) {
        (HwVolume::Db { cur: b, min, max }, HwVolume::Db { cur: n, .. }) => {
            if !b.is_finite() || !n.is_finite() || (n - b).abs() < 0.01 || sink_vol <= 0.0 {
                return None;
            }
            let clamped = (b - min).abs() < 0.01 || (b - max).abs() < 0.01;
            let from = if clamped && target_db.is_finite() {
                target_db
            } else {
                b
            };
            cubic_level(cubic_db(sink_vol) + (n - from))
        }
        (HwVolume::Raw(b), HwVolume::Raw(n)) => {
            if b <= 0.0 || (n - b).abs() < 1e-6 {
                return None;
            }
            sink_vol * n / b
        }
        _ => return None,
    };
    Some(v.clamp(0.0, 1.0))
}

/// The system stage to start direct mode with: the lower of PipeWire's own sink volume for the
/// DAC (covers software volume) and what the DAC's control reads.
pub(super) fn initial_sink_stage(pipewire: Option<f64>, hardware: Option<f64>) -> f64 {
    match (pipewire, hardware) {
        (Some(p), Some(h)) => p.min(h),
        (Some(v), None) | (None, Some(v)) => v,
        (None, None) => UNKNOWN_SINK_STAGE,
    }
    .clamp(0.0, 1.0)
}

/// App volume to use after leaving direct so the DAC is not louder than it was in direct.
/// PipeWire restores its own sink volume (`restored`); only ever lowers the app volume, since
/// the new output may not be the same DAC.
pub(super) fn app_volume_after_direct(
    app_vol: f64,
    sink_in_direct: f64,
    restored: Option<f64>,
) -> f64 {
    match restored {
        Some(r) if r > 0.0 && sink_in_direct + SINK_STAGE_EPSILON < r => {
            (app_vol * sink_in_direct / r).clamp(0.0, 1.0)
        }
        _ => app_vol,
    }
}

pub(super) fn saved_device_replacement(saved: &str) -> Option<String> {
    let bridge = saved.split_once('/').is_some_and(|(backend, node)| {
        matches!(backend, "pipewire" | "pulse") && is_bridge_node_name(node)
    });
    if bridge {
        return Some("auto".to_owned());
    }
    if AlsaDirect::is_direct(saved)
        && let Some(card) = AlsaDirect::card_of(saved)
        && !AlsaDirect::is_usb_card(card)
    {
        return Some("auto".to_owned());
    }
    None
}

pub(crate) fn direct_failure_message(holders: &[String]) -> String {
    if holders.is_empty() {
        "Direct output · the card could not be opened. Press play to retry".to_owned()
    } else {
        format!(
            "Direct output · card busy: in use by {}. Press play to retry",
            holders.join(", ")
        )
    }
}

/// Builds deduplicated OUTPUT menu entries: System Default (`auto`), shared sinks, then direct DACs.
pub(crate) fn build_device_options(
    mpv_devs: &[AudioDevice],
    direct_devs: &[DirectDevice],
    selected: &str,
) -> Vec<DeviceOption> {
    let mut opts = vec![DeviceOption {
        id: "auto".to_owned(),
        label: "System Default".to_owned(),
        is_direct: false,
    }];
    let mut shared: Vec<(String, u8, DeviceOption)> = Vec::new();
    for d in mpv_devs {
        let Some((backend, node)) = d.name.split_once('/') else {
            continue;
        };
        if !matches!(backend, "pipewire" | "pulse") || node.is_empty() || is_bridge_node_name(node)
        {
            continue;
        }
        let rank = if d.name == selected {
            0
        } else if backend == "pipewire" {
            1
        } else {
            2
        };
        let opt = DeviceOption {
            id: d.name.clone(),
            label: d.description.clone(),
            is_direct: false,
        };
        match shared.iter_mut().find(|(n, _, _)| n == node) {
            Some(entry) if rank < entry.1 => *entry = (node.to_owned(), rank, opt),
            Some(_) => {}
            None => shared.push((node.to_owned(), rank, opt)),
        }
    }
    for (_, _, opt) in shared {
        let prefix = format!("{} #", opt.label);
        let same = opts
            .iter()
            .filter(|o| o.label == opt.label || o.label.starts_with(&prefix))
            .count();
        let label = if same > 0 {
            format!("{} #{}", opt.label, same + 1)
        } else {
            opt.label
        };
        opts.push(DeviceOption { label, ..opt });
    }
    for d in direct_devs {
        if !opts.iter().any(|o| o.id == d.name) {
            opts.push(DeviceOption {
                id: d.name.clone(),
                label: d.description.clone(),
                is_direct: true,
            });
        }
    }
    opts
}

pub(crate) fn peq_filter_specs(profile: &PeqProfile) -> (f64, Vec<PeqFilterSpec>) {
    let preamp = profile.effective_preamp_db();
    let specs = profile
        .bands
        .iter()
        .map(|b| PeqFilterSpec {
            enabled: b.enabled,
            kind: match b.filter_type {
                PeqFilterType::Pk => PeqFilterKind::Pk,
                PeqFilterType::Lsq => PeqFilterKind::Lsq,
                PeqFilterType::Hsq => PeqFilterKind::Hsq,
                PeqFilterType::Lp => PeqFilterKind::Lp,
                PeqFilterType::Hp => PeqFilterKind::Hp,
            },
            freq: b.freq,
            gain: b.gain,
            q: b.q,
        })
        .collect();
    (preamp, specs)
}

#[cfg(test)]
mod tests;
