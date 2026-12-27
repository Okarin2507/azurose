use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use azurose_core::{AppSettings, DisplayBackend, GpuPreference};
use tracing::{debug, info};

pub const PCI_VENDOR_NVIDIA: u32 = 0x10de;
pub const PCI_VENDOR_INTEL: u32 = 0x8086;
pub const PCI_VENDOR_AMD: u32 = 0x1002;

const VULKAN_ICD_DIRS: &[&str] = &[
    "/etc/vulkan/icd.d",
    "/usr/local/share/vulkan/icd.d",
    "/usr/share/vulkan/icd.d",
];

const EGL_VENDOR_DIRS: &[&str] = &[
    "/etc/glvnd/egl_vendor.d",
    "/usr/local/share/glvnd/egl_vendor.d",
    "/usr/share/glvnd/egl_vendor.d",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphicsPolicyReport {
    pub gpu_preference: GpuPreference,
    pub display_backend: DisplayBackend,
    pub detected_vendors: Vec<u32>,
    pub vk_driver_files: Option<String>,
    pub egl_vendor_files: Option<String>,
    pub wgpu_backend: Option<String>,
    pub wgpu_power_pref: Option<String>,
    pub effective_display: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphicsEnvPlan {
    pub set_vars: Vec<(&'static str, String)>,
    pub unset_vars: Vec<&'static str>,
    pub report: GraphicsPolicyReport,
}

/// Inspects `/sys/class/drm/card*/device/vendor`, scans standard Vulkan ICD and GLVND EGL
/// vendor directories, and applies non-destructive startup graphics & display backend policy
/// before GTK/Flutter or wgpu initializes.
///
/// Any variable already defined and non-empty in the caller's environment (`VK_DRIVER_FILES`,
/// `VK_ICD_FILENAMES`, `__EGL_VENDOR_LIBRARY_FILENAMES`, `__EGL_VENDOR_LIBRARY_DIRS`,
/// `__GLX_VENDOR_LIBRARY_NAME`, `__NV_PRIME_RENDER_OFFLOAD`, `WGPU_BACKEND`, `WGPU_POWER_PREF`)
/// is respected.
///
/// # Safety
/// Must be called from the main thread at process startup **before** spawning any worker threads
/// or starting the Tokio/GTK/Flutter runtime, because mutating process environment variables is
/// unsynchronized across concurrent threads on Unix.
pub unsafe fn apply_startup_graphics_policy(settings: &AppSettings) -> GraphicsPolicyReport {
    let drm_vendors = detect_drm_vendors(Path::new("/sys/class/drm"));
    let icd_paths = find_vulkan_icd_files(VULKAN_ICD_DIRS);
    let egl_vendor_paths = find_egl_vendor_files(EGL_VENDOR_DIRS);
    let existing_env: HashMap<String, String> = std::env::vars().collect();

    let plan = resolve_graphics_env_with_egl(
        settings,
        &drm_vendors,
        &icd_paths,
        &egl_vendor_paths,
        &existing_env,
    );
    for (key, value) in &plan.set_vars {
        // SAFETY: caller guarantees single-threaded startup before threads/runtime are spawned.
        unsafe {
            std::env::set_var(key, value);
        }
        debug!(key, value, "Applied startup graphics env policy");
    }
    for key in &plan.unset_vars {
        // SAFETY: caller guarantees single-threaded startup before threads/runtime are spawned.
        unsafe {
            std::env::remove_var(key);
        }
        debug!(
            key,
            "Cleared conflicting display env var per startup policy"
        );
    }
    info!(summary = %plan.report.summary, "Graphics policy initialized");
    plan.report
}

fn non_empty_env<'a>(env: &'a HashMap<String, String>, key: &str) -> Option<&'a str> {
    env.get(key).map(|v| v.trim()).filter(|v| !v.is_empty())
}

/// Pure policy resolver so unit tests can verify hybrid vs single-GPU behavior across distros.
pub fn resolve_graphics_env(
    settings: &AppSettings,
    drm_vendors: &[u32],
    icd_paths: &[PathBuf],
    existing_env: &HashMap<String, String>,
) -> GraphicsEnvPlan {
    resolve_graphics_env_with_egl(settings, drm_vendors, icd_paths, &[], existing_env)
}

/// Pure policy resolver covering Vulkan ICDs as well as GLVND EGL/GLX vendor selection for
/// Flutter's OpenGL/EGL renderer on hybrid Intel/AMD + NVIDIA laptops.
pub fn resolve_graphics_env_with_egl(
    settings: &AppSettings,
    drm_vendors: &[u32],
    icd_paths: &[PathBuf],
    egl_vendor_paths: &[PathBuf],
    existing_env: &HashMap<String, String>,
) -> GraphicsEnvPlan {
    let mut set_vars: Vec<(&'static str, String)> = Vec::new();
    let mut unset_vars: Vec<&'static str> = Vec::new();
    let has_nvidia = drm_vendors.contains(&PCI_VENDOR_NVIDIA);
    let has_intel = drm_vendors.contains(&PCI_VENDOR_INTEL);
    let has_amd = drm_vendors.contains(&PCI_VENDOR_AMD);
    let is_hybrid_nvidia = has_nvidia && (has_intel || has_amd);

    let has_user_vk_override = non_empty_env(existing_env, "VK_DRIVER_FILES").is_some()
        || non_empty_env(existing_env, "VK_ICD_FILENAMES").is_some();
    let has_user_egl_override =
        non_empty_env(existing_env, "__EGL_VENDOR_LIBRARY_FILENAMES").is_some()
            || non_empty_env(existing_env, "__EGL_VENDOR_LIBRARY_DIRS").is_some();
    let has_user_glx_override =
        non_empty_env(existing_env, "__GLX_VENDOR_LIBRARY_NAME").is_some();

    match settings.gpu_preference {
        GpuPreference::Igpu => {
            if is_hybrid_nvidia && !has_user_vk_override {
                let selected: Vec<String> = icd_paths
                    .iter()
                    .filter(|p| is_matching_igpu_icd(p, has_intel, has_amd))
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
                if !selected.is_empty() {
                    let joined = selected.join(":");
                    // Set both modern (VK_DRIVER_FILES) and legacy (VK_ICD_FILENAMES) vars for
                    // compatibility with both newer Vulkan loaders and older distro LTS loaders.
                    set_vars.push(("VK_DRIVER_FILES", joined.clone()));
                    set_vars.push(("VK_ICD_FILENAMES", joined));
                }
            }
            if is_hybrid_nvidia {
                let selected_egl: Vec<String> = egl_vendor_paths
                    .iter()
                    .filter(|p| is_mesa_egl_vendor(p))
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
                if !selected_egl.is_empty() {
                    if !has_user_egl_override {
                        // Keep GLVND EGL (Flutter Skia/Impeller on Wayland & X11) on Mesa
                        // Intel/AMD instead of loading `10_nvidia.json`, waking the dGPU and
                        // stalling on PRIME copies. When no enabled iGPU exists,
                        // `is_hybrid_nvidia` is false so NVIDIA stays active.
                        set_vars.push(("__EGL_VENDOR_LIBRARY_FILENAMES", selected_egl.join(":")));
                    }
                    if !has_user_glx_override {
                        set_vars.push(("__GLX_VENDOR_LIBRARY_NAME", "mesa".to_owned()));
                    }
                }
            }
            if non_empty_env(existing_env, "WGPU_BACKEND").is_none() {
                // Keep wgpu off GL/EGL probing on hybrid laptops so it doesn't load NVIDIA libEGL.
                set_vars.push(("WGPU_BACKEND", "vulkan".to_owned()));
            }
            if non_empty_env(existing_env, "WGPU_POWER_PREF").is_none() {
                set_vars.push(("WGPU_POWER_PREF", "low".to_owned()));
            }
        }
        GpuPreference::Dgpu => {
            if is_hybrid_nvidia {
                let glx_blocks_nvidia = non_empty_env(existing_env, "__GLX_VENDOR_LIBRARY_NAME")
                    .is_some_and(|v| !v.eq_ignore_ascii_case("nvidia"));
                let egl_blocks_nvidia =
                    non_empty_env(existing_env, "__EGL_VENDOR_LIBRARY_FILENAMES")
                        .is_some_and(|v| v.to_ascii_lowercase().contains("mesa"));
                if !glx_blocks_nvidia && !egl_blocks_nvidia {
                    if non_empty_env(existing_env, "__NV_PRIME_RENDER_OFFLOAD").is_none() {
                        set_vars.push(("__NV_PRIME_RENDER_OFFLOAD", "1".to_owned()));
                    }
                    if !has_user_glx_override {
                        set_vars.push(("__GLX_VENDOR_LIBRARY_NAME", "nvidia".to_owned()));
                    }
                }
            }
            if non_empty_env(existing_env, "WGPU_POWER_PREF").is_none() {
                set_vars.push(("WGPU_POWER_PREF", "high".to_owned()));
            }
        }
    }

    let has_wayland = non_empty_env(existing_env, "WAYLAND_DISPLAY").is_some()
        || non_empty_env(existing_env, "WAYLAND_SOCKET").is_some();
    let has_x11 = non_empty_env(existing_env, "DISPLAY").is_some();

    // winit 0.30 removed WINIT_UNIX_BACKEND and chooses Wayland whenever WAYLAND_DISPLAY /
    // WAYLAND_SOCKET are present, or X11 when only DISPLAY is present.
    let effective_display = match settings.display_backend {
        DisplayBackend::Auto => {
            if has_wayland {
                "Wayland (Auto)".to_owned()
            } else if has_x11 {
                "X11 (Auto)".to_owned()
            } else {
                "Auto".to_owned()
            }
        }
        DisplayBackend::Wayland => {
            if has_wayland {
                if has_x11 {
                    unset_vars.push("DISPLAY");
                }
                "Wayland".to_owned()
            } else if has_x11 {
                "X11 (Wayland unavailable)".to_owned()
            } else {
                "Wayland".to_owned()
            }
        }
        DisplayBackend::X11 => {
            if has_x11 {
                if non_empty_env(existing_env, "WAYLAND_DISPLAY").is_some() {
                    unset_vars.push("WAYLAND_DISPLAY");
                }
                if non_empty_env(existing_env, "WAYLAND_SOCKET").is_some() {
                    unset_vars.push("WAYLAND_SOCKET");
                }
                "X11".to_owned()
            } else if has_wayland {
                "Wayland (DISPLAY unavailable)".to_owned()
            } else {
                "X11".to_owned()
            }
        }
    };

    let get_effective = |key: &str| -> Option<String> {
        set_vars
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
            .or_else(|| non_empty_env(existing_env, key).map(str::to_owned))
    };

    let vk_driver_files = get_effective("VK_DRIVER_FILES")
        .or_else(|| non_empty_env(existing_env, "VK_ICD_FILENAMES").map(str::to_owned));
    let egl_vendor_files = get_effective("__EGL_VENDOR_LIBRARY_FILENAMES");
    let wgpu_backend = get_effective("WGPU_BACKEND");
    let wgpu_power_pref = get_effective("WGPU_POWER_PREF");

    let gpu_label = match settings.gpu_preference {
        GpuPreference::Igpu => {
            if is_hybrid_nvidia && (vk_driver_files.is_some() || egl_vendor_files.is_some()) {
                if has_intel {
                    "iGPU locked (Intel, hybrid dGPU dormant)"
                } else {
                    "iGPU locked (AMD, hybrid dGPU dormant)"
                }
            } else if has_nvidia && !is_hybrid_nvidia {
                "Single NVIDIA GPU (low power hint)"
            } else {
                "iGPU / Low-Power"
            }
        }
        GpuPreference::Dgpu => "dGPU (high performance)",
    };

    let summary = format!("{gpu_label} | {effective_display}");
    let report = GraphicsPolicyReport {
        gpu_preference: settings.gpu_preference,
        display_backend: settings.display_backend,
        detected_vendors: drm_vendors.to_vec(),
        vk_driver_files,
        egl_vendor_files,
        wgpu_backend,
        wgpu_power_pref,
        effective_display,
        summary,
    };

    GraphicsEnvPlan {
        set_vars,
        unset_vars,
        report,
    }
}

fn is_matching_igpu_icd(path: &Path, has_intel: bool, has_amd: bool) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    if !lower.ends_with(".json") {
        return false;
    }
    if cfg!(target_pointer_width = "64") && lower.contains("i686") {
        return false;
    }
    if lower.contains("nvidia") || lower.contains("lvp") || lower.contains("lavapipe") {
        return false;
    }
    (has_intel && (lower.contains("intel") || lower.contains("hasvk")))
        || (has_amd && (lower.contains("radeon") || lower.contains("amd")))
}

fn is_mesa_egl_vendor(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".json") && lower.contains("mesa") && !lower.contains("nvidia")
}

pub fn detect_drm_vendors(drm_root: &Path) -> Vec<u32> {
    let Ok(entries) = fs::read_dir(drm_root) else {
        return Vec::new();
    };
    let mut vendors = BTreeSet::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if !name_str.starts_with("card") || name_str.contains('-') {
            continue;
        }
        // Skip GPUs explicitly disabled in sysfs/BIOS (`device/enable == "0"`), so a
        // MUX-switched or disabled iGPU falls back cleanly to the remaining dGPU.
        let enable_path = entry.path().join("device/enable");
        if let Ok(raw_enable) = fs::read_to_string(enable_path)
            && raw_enable.trim() == "0"
        {
            continue;
        }
        let vendor_path = entry.path().join("device/vendor");
        if let Ok(raw) = fs::read_to_string(vendor_path) {
            let trimmed = raw.trim().trim_start_matches("0x").trim_start_matches("0X");
            if let Ok(id) = u32::from_str_radix(trimmed, 16) {
                vendors.insert(id);
            }
        }
    }
    vendors.into_iter().collect()
}

pub fn find_vulkan_icd_files(dirs: &[&str]) -> Vec<PathBuf> {
    find_json_files(dirs)
}

pub fn find_egl_vendor_files(dirs: &[&str]) -> Vec<PathBuf> {
    find_json_files(dirs)
}

fn find_json_files(dirs: &[&str]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut dir_paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|ext| ext.to_str()) == Some("json"))
            .collect();
        dir_paths.sort();
        found.extend(dir_paths);
    }
    found
}

#[path = "gpu_policy_tests.rs"]
#[cfg(test)]
mod tests;
