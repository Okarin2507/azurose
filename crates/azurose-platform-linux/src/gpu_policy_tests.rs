use super::*;

fn sample_icds() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/usr/share/vulkan/icd.d/intel_hasvk_icd.x86_64.json"),
        PathBuf::from("/usr/share/vulkan/icd.d/intel_icd.i686.json"),
        PathBuf::from("/usr/share/vulkan/icd.d/intel_icd.x86_64.json"),
        PathBuf::from("/usr/share/vulkan/icd.d/lvp_icd.x86_64.json"),
        PathBuf::from("/usr/share/vulkan/icd.d/nvidia_icd.json"),
        PathBuf::from("/usr/share/vulkan/icd.d/radeon_icd.x86_64.json"),
    ]
}

#[test]
fn hybrid_igpu_filters_32bit_treats_empty_env_as_unset_and_locks_intel_or_amd() {
    let mut env = HashMap::new();
    env.insert("WAYLAND_DISPLAY".to_owned(), "wayland-0".to_owned());
    env.insert("DISPLAY".to_owned(), ":0".to_owned());
    // Empty env overrides must be ignored like unset.
    env.insert("VK_DRIVER_FILES".to_owned(), String::new());
    env.insert("WGPU_BACKEND".to_owned(), "  ".to_owned());

    let plan = resolve_graphics_env(
        &AppSettings {
            gpu_preference: GpuPreference::Igpu,
            display_backend: DisplayBackend::Wayland,
            ..AppSettings::default()
        },
        &[PCI_VENDOR_NVIDIA, PCI_VENDOR_INTEL],
        &sample_icds(),
        &env,
    );
    let expected_icd = "/usr/share/vulkan/icd.d/intel_hasvk_icd.x86_64.json:/usr/share/vulkan/icd.d/intel_icd.x86_64.json";
    assert_eq!(plan.report.vk_driver_files.as_deref(), Some(expected_icd));
    assert!(
        plan.set_vars
            .contains(&("VK_ICD_FILENAMES", expected_icd.to_owned()))
    );
    assert_eq!(plan.report.wgpu_backend.as_deref(), Some("vulkan"));
    assert_eq!(plan.report.wgpu_power_pref.as_deref(), Some("low"));
    assert_eq!(plan.unset_vars, vec!["DISPLAY"]);
    assert_eq!(plan.report.effective_display, "Wayland");

    let amd = resolve_graphics_env(
        &AppSettings {
            gpu_preference: GpuPreference::Igpu,
            ..AppSettings::default()
        },
        &[PCI_VENDOR_AMD, PCI_VENDOR_NVIDIA],
        &sample_icds(),
        &HashMap::new(),
    );
    assert_eq!(
        amd.report.vk_driver_files.as_deref(),
        Some("/usr/share/vulkan/icd.d/radeon_icd.x86_64.json")
    );
}

#[test]
fn preserves_overrides_and_supports_all_modes() {
    let mut env = HashMap::new();
    env.insert(
        "VK_ICD_FILENAMES".to_owned(),
        "/custom/my_icd.json".to_owned(),
    );
    env.insert("WGPU_BACKEND".to_owned(), "gl".to_owned());
    env.insert("WGPU_POWER_PREF".to_owned(), "high".to_owned());

    let override_plan = resolve_graphics_env(
        &AppSettings {
            gpu_preference: GpuPreference::Igpu,
            display_backend: DisplayBackend::Auto,
            ..AppSettings::default()
        },
        &[PCI_VENDOR_NVIDIA, PCI_VENDOR_INTEL],
        &sample_icds(),
        &env,
    );
    assert_eq!(
        override_plan.report.vk_driver_files.as_deref(),
        Some("/custom/my_icd.json")
    );
    assert_eq!(override_plan.report.wgpu_backend.as_deref(), Some("gl"));
    assert_eq!(
        override_plan.report.wgpu_power_pref.as_deref(),
        Some("high")
    );
    assert!(override_plan.set_vars.is_empty());

    let mut x11_env = HashMap::new();
    x11_env.insert("WAYLAND_DISPLAY".to_owned(), "wayland-0".to_owned());
    x11_env.insert("DISPLAY".to_owned(), ":0".to_owned());
    let dgpu = resolve_graphics_env(
        &AppSettings {
            gpu_preference: GpuPreference::Dgpu,
            display_backend: DisplayBackend::X11,
            ..AppSettings::default()
        },
        &[PCI_VENDOR_NVIDIA],
        &sample_icds(),
        &x11_env,
    );
    assert_eq!(dgpu.report.wgpu_power_pref.as_deref(), Some("high"));
    assert_eq!(dgpu.unset_vars, vec!["WAYLAND_DISPLAY"]);
    assert_eq!(dgpu.report.effective_display, "X11");
    assert!(dgpu.report.summary.starts_with("dGPU"));
    assert_eq!(VULKAN_ICD_DIRS[0], "/etc/vulkan/icd.d");
}

#[test]
fn hybrid_igpu_locks_egl_and_glx_to_mesa_and_skips_when_igpu_absent_or_disabled() {
    let egl_vendors = vec![
        PathBuf::from("/usr/share/glvnd/egl_vendor.d/10_nvidia.json"),
        PathBuf::from("/usr/share/glvnd/egl_vendor.d/50_mesa.json"),
    ];

    // Hybrid Intel + NVIDIA with iGPU preference locks EGL & GLX to Mesa.
    let hybrid = resolve_graphics_env_with_egl(
        &AppSettings {
            gpu_preference: GpuPreference::Igpu,
            ..AppSettings::default()
        },
        &[PCI_VENDOR_INTEL, PCI_VENDOR_NVIDIA],
        &sample_icds(),
        &egl_vendors,
        &HashMap::new(),
    );
    assert_eq!(
        hybrid.report.egl_vendor_files.as_deref(),
        Some("/usr/share/glvnd/egl_vendor.d/50_mesa.json")
    );
    assert!(hybrid.set_vars.contains(&(
        "__EGL_VENDOR_LIBRARY_FILENAMES",
        "/usr/share/glvnd/egl_vendor.d/50_mesa.json".to_owned()
    )));
    assert!(
        hybrid
            .set_vars
            .contains(&("__GLX_VENDOR_LIBRARY_NAME", "mesa".to_owned()))
    );

    // User EGL/GLX overrides are preserved untouched.
    let mut overrides = HashMap::new();
    overrides.insert(
        "__EGL_VENDOR_LIBRARY_FILENAMES".to_owned(),
        "/custom/egl.json".to_owned(),
    );
    overrides.insert("__GLX_VENDOR_LIBRARY_NAME".to_owned(), "nvidia".to_owned());
    let respected = resolve_graphics_env_with_egl(
        &AppSettings {
            gpu_preference: GpuPreference::Igpu,
            ..AppSettings::default()
        },
        &[PCI_VENDOR_INTEL, PCI_VENDOR_NVIDIA],
        &sample_icds(),
        &egl_vendors,
        &overrides,
    );
    assert!(
        !respected
            .set_vars
            .iter()
            .any(|(k, _)| *k == "__EGL_VENDOR_LIBRARY_FILENAMES"
                || *k == "__GLX_VENDOR_LIBRARY_NAME")
    );

    // Single NVIDIA GPU (no iGPU or iGPU disabled): never force Mesa EGL/GLX.
    let dgpu_only = resolve_graphics_env_with_egl(
        &AppSettings {
            gpu_preference: GpuPreference::Igpu,
            ..AppSettings::default()
        },
        &[PCI_VENDOR_NVIDIA],
        &sample_icds(),
        &egl_vendors,
        &HashMap::new(),
    );
    assert!(dgpu_only.report.egl_vendor_files.is_none());
    assert!(
        !dgpu_only
            .set_vars
            .iter()
            .any(|(k, _)| *k == "__EGL_VENDOR_LIBRARY_FILENAMES"
                || *k == "__GLX_VENDOR_LIBRARY_NAME")
    );

    // Explicit dGPU preference leaves EGL/GLX unlocked from Mesa and enables PRIME offload.
    let pref_dgpu = resolve_graphics_env_with_egl(
        &AppSettings {
            gpu_preference: GpuPreference::Dgpu,
            ..AppSettings::default()
        },
        &[PCI_VENDOR_INTEL, PCI_VENDOR_NVIDIA],
        &sample_icds(),
        &egl_vendors,
        &HashMap::new(),
    );
    assert!(pref_dgpu.report.egl_vendor_files.is_none());
    assert!(
        pref_dgpu
            .set_vars
            .contains(&("__NV_PRIME_RENDER_OFFLOAD", "1".to_owned()))
    );
    assert!(
        pref_dgpu
            .set_vars
            .contains(&("__GLX_VENDOR_LIBRARY_NAME", "nvidia".to_owned()))
    );

    let amd_nvidia = resolve_graphics_env_with_egl(
        &AppSettings {
            gpu_preference: GpuPreference::Dgpu,
            ..AppSettings::default()
        },
        &[PCI_VENDOR_AMD, PCI_VENDOR_NVIDIA],
        &sample_icds(),
        &egl_vendors,
        &HashMap::new(),
    );
    assert!(
        amd_nvidia
            .set_vars
            .contains(&("__NV_PRIME_RENDER_OFFLOAD", "1".to_owned()))
    );
    assert!(
        amd_nvidia
            .set_vars
            .contains(&("__GLX_VENDOR_LIBRARY_NAME", "nvidia".to_owned()))
    );

    // User GLX override to Mesa suppresses NVIDIA PRIME offload to avoid split policy.
    let mut mesa_override = HashMap::new();
    mesa_override.insert("__GLX_VENDOR_LIBRARY_NAME".to_owned(), "mesa".to_owned());
    let respected_mesa = resolve_graphics_env_with_egl(
        &AppSettings {
            gpu_preference: GpuPreference::Dgpu,
            ..AppSettings::default()
        },
        &[PCI_VENDOR_INTEL, PCI_VENDOR_NVIDIA],
        &sample_icds(),
        &egl_vendors,
        &mesa_override,
    );
    assert!(
        !respected_mesa
            .set_vars
            .iter()
            .any(|(k, _)| *k == "__NV_PRIME_RENDER_OFFLOAD" || *k == "__GLX_VENDOR_LIBRARY_NAME")
    );

    // Explicit __NV_PRIME_RENDER_OFFLOAD override is respected.
    let mut nv_override = HashMap::new();
    nv_override.insert("__NV_PRIME_RENDER_OFFLOAD".to_owned(), "0".to_owned());
    let respected_nv = resolve_graphics_env_with_egl(
        &AppSettings {
            gpu_preference: GpuPreference::Dgpu,
            ..AppSettings::default()
        },
        &[PCI_VENDOR_INTEL, PCI_VENDOR_NVIDIA],
        &sample_icds(),
        &egl_vendors,
        &nv_override,
    );
    assert!(
        !respected_nv
            .set_vars
            .iter()
            .any(|(k, _)| *k == "__NV_PRIME_RENDER_OFFLOAD")
    );

    // Single-GPU systems and dual Intel+AMD (without boot_vga data) emit no blind PRIME vars.
    for vendors in [&[PCI_VENDOR_NVIDIA][..], &[PCI_VENDOR_AMD][..], &[PCI_VENDOR_INTEL, PCI_VENDOR_AMD][..]] {
        let plan = resolve_graphics_env_with_egl(
            &AppSettings {
                gpu_preference: GpuPreference::Dgpu,
                ..AppSettings::default()
            },
            vendors,
            &sample_icds(),
            &egl_vendors,
            &HashMap::new(),
        );
        assert!(
            !plan
                .set_vars
                .iter()
                .any(|(k, _)| *k == "__NV_PRIME_RENDER_OFFLOAD"
                    || *k == "__GLX_VENDOR_LIBRARY_NAME"
                    || *k == "DRI_PRIME")
        );
    }

    // detect_drm_vendors ignores a card with device/enable == "0" (disabled iGPU).
    let dir = std::env::temp_dir().join(format!(
        "azurose-drm-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("card0/device")).unwrap();
    fs::create_dir_all(dir.join("card1/device")).unwrap();
    fs::write(dir.join("card0/device/vendor"), "0x10de\n").unwrap();
    fs::write(dir.join("card0/device/enable"), "1\n").unwrap();
    fs::write(dir.join("card1/device/vendor"), "0x8086\n").unwrap();
    fs::write(dir.join("card1/device/enable"), "0\n").unwrap();
    assert_eq!(detect_drm_vendors(&dir), vec![PCI_VENDOR_NVIDIA]);
    let _ = fs::remove_dir_all(&dir);
}
