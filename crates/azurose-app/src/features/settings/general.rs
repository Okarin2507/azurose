//! Settings → General: Appearance, Graphics & Display, and Audio & System.

use azurose_core::{ColorSchemePref, DirectVolumeBridge, DisplayBackend, GpuPreference};
use azurose_linux::DiscordRpcStatus;
use iced::widget::{column, pick_list, row, tooltip};
use iced::{Alignment, Element};

use crate::{App, BridgeOption, DisplayOption, GpuOption, Message, theme, ui};

const GPU_OPTS: [GpuOption; 2] = [
    GpuOption(GpuPreference::Igpu),
    GpuOption(GpuPreference::Dgpu),
];

const DISP_OPTS: [DisplayOption; 3] = [
    DisplayOption(DisplayBackend::Auto),
    DisplayOption(DisplayBackend::Wayland),
    DisplayOption(DisplayBackend::X11),
];

const BRIDGE_OPTS: [BridgeOption; 2] = [
    BridgeOption(DirectVolumeBridge::VirtualSink),
    BridgeOption(DirectVolumeBridge::HardwareOnly),
];

pub(super) fn view_general(app: &App) -> Vec<Element<'_, Message>> {
    let scheme = app.settings.color_scheme;
    let appearance = ui::section_card_labeled(
        Some("image"),
        "Appearance",
        Some("Color scheme and dynamic Material 3 theming extracted from playing artwork."),
        column![
            ui::setting_row(
                "Color scheme",
                "Follows your desktop preference live, or locks to Light or Dark.",
                "System tracks the XDG desktop portal color-scheme preference automatically without restarting.",
                ui::segmented_buttons(
                    vec![
                        (
                            "System".to_owned(),
                            scheme == ColorSchemePref::System,
                            Some(Message::SetColorScheme(ColorSchemePref::System)),
                        ),
                        (
                            "Light".to_owned(),
                            scheme == ColorSchemePref::Light,
                            Some(Message::SetColorScheme(ColorSchemePref::Light)),
                        ),
                        (
                            "Dark".to_owned(),
                            scheme == ColorSchemePref::Dark,
                            Some(Message::SetColorScheme(ColorSchemePref::Dark)),
                        ),
                    ],
                    false,
                ),
            ),
            ui::divider(),
            ui::setting_row(
                "Dynamic accent from cover",
                "Generates a Material 3 Tonal Spot palette from the active album cover.",
                "Smoothly cross-fades interface highlights and full-screen ambient glow to match each track's artwork.",
                ui::switch(
                    app.settings.accent_from_cover,
                    Some(Message::ToggleAccentFromCover(!app.settings.accent_from_cover)),
                ),
            ),
        ]
        .spacing(12)
        .into(),
    );

    let anim_status = if app.animations_enabled() {
        "Active"
    } else if !app.render_tier.enable_animations {
        "Paused (Power Saver)"
    } else {
        "Off"
    };
    let titlebar_status = if app.settings.show_titlebar {
        "Visible"
    } else {
        "Hidden (drag top bar to move)"
    };
    let graphics = ui::section_card_labeled(
        Some("maximize2"),
        "Graphics & display",
        Some("Window chrome, GPU selection for hybrid laptops, and motion preferences."),
        column![
            ui::setting_row(
                "Window control bar",
                "Show or hide the top minimize / maximize / close strip.",
                "Hiding the strip frees vertical space; drag the empty middle of the top bar to move the window.",
                ui::m3_tooltip(
                    ui::switch(
                        app.settings.show_titlebar,
                        Some(Message::ToggleShowTitlebar(!app.settings.show_titlebar)),
                    ),
                    format!("Window control bar · {titlebar_status}"),
                    tooltip::Position::Top,
                ),
            ),
            ui::divider(),
            ui::setting_row(
                "GPU preference",
                "Choose integrated (low power) or discrete GPU (applies on restart).",
                "On hybrid NVIDIA laptops, iGPU pins Vulkan to the Intel/AMD ICD so the dGPU stays asleep.",
                pick_list(
                    &GPU_OPTS[..],
                    Some(GpuOption(app.settings.gpu_preference)),
                    Message::SetGpuPreference,
                )
                .text_size(13)
                .padding([8, 12])
                .style(theme::pick_style)
                .menu_style(theme::pick_menu_style)
                .into(),
            ),
            ui::divider(),
            ui::setting_row(
                "Display backend",
                "Select native Wayland, X11 / XWayland, or Auto (applies on restart).",
                "Auto prefers native Wayland when available and falls back to X11.",
                pick_list(
                    &DISP_OPTS[..],
                    Some(DisplayOption(app.settings.display_backend)),
                    Message::SetDisplayBackend,
                )
                .text_size(13)
                .padding([8, 12])
                .style(theme::pick_style)
                .menu_style(theme::pick_menu_style)
                .into(),
            ),
            ui::divider(),
            ui::setting_row(
                "Animations & smooth scroll",
                "Enable Material 3 motion curves, press ripples, and smooth scroll glides.",
                "Animations automatically pause while power-profiles-daemon reports Power Saver.",
                ui::m3_tooltip(
                    ui::switch(
                        app.settings.enable_animations,
                        Some(Message::ToggleAnimations(!app.settings.enable_animations)),
                    ),
                    format!("Animations · {anim_status}"),
                    tooltip::Position::Top,
                ),
            ),
        ]
        .spacing(12)
        .into(),
    );

    let tray_label = if !app.settings.enable_tray {
        "Off"
    } else if app.tray_available {
        "Connected"
    } else {
        "Unavailable"
    };
    let rpc_label = match app.discord_rpc_status {
        DiscordRpcStatus::Connected => "Connected",
        DiscordRpcStatus::WaitingForDiscord => "Waiting for Discord",
        DiscordRpcStatus::Rejected => "Invalid app ID",
        DiscordRpcStatus::Disabled => "Off",
    };
    let rg_status_label = if !app.settings.auto_replay_gain {
        "Off".to_owned()
    } else if let Some(ver) = app.rsgain_version.as_deref() {
        format!("Ready · {ver}")
    } else {
        "rsgain not found".to_owned()
    };
    let rg_scanning = app.scan.as_ref().is_some_and(|s| s.phase == "replaygain");
    let rg_btn_label = if rg_scanning {
        "Scanning…"
    } else {
        "Scan now"
    };
    let rg_tip = match app.rsgain_version.as_deref() {
        Some(ver) => format!(
            "Scans your library with {ver} (-18 LUFS, album gain, skipping already-tagged tracks)."
        ),
        None => "Scans your library with rsgain (install `rsgain` and ensure it is on PATH)."
            .to_owned(),
    };
    let rg_button = ui::m3_tooltip(
        ui::surface_button(None, rg_btn_label, rg_scanning, Some(Message::ScanReplayGain)),
        rg_tip,
        tooltip::Position::Top,
    );

    let mut audio_rows = column![
        ui::setting_row(
            "Direct ALSA volume sync",
            "How desktop volume sliders control your DAC in bit-perfect direct mode.",
            "PipeWire Virtual Bridge creates a temporary virtual sink so media keys and desktop sliders sync two-way with your DAC's hardware mixer.",
            pick_list(
                &BRIDGE_OPTS[..],
                Some(BridgeOption(app.settings.direct_volume_bridge)),
                Message::SetDirectBridge,
            )
            .text_size(13)
            .padding([8, 12])
            .style(theme::pick_style)
            .menu_style(theme::pick_menu_style)
            .into(),
        ),
        ui::divider(),
        ui::setting_row(
            "Auto-scan ReplayGain",
            "Tag newly added tracks with ReplayGain 2.0 loudness metadata via rsgain.",
            "Automatically analyzes new albums with rsgain (-18 LUFS) after library scans so ReplayGain playback stays consistent.",
            row![
                ui::m3_tooltip(
                    ui::switch(
                        app.settings.auto_replay_gain,
                        Some(Message::ToggleAutoReplayGain(!app.settings.auto_replay_gain)),
                    ),
                    format!("Auto-scan ReplayGain · {rg_status_label}"),
                    tooltip::Position::Top,
                ),
                rg_button,
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .into(),
        ),
        ui::divider(),
        ui::setting_row(
            "System tray icon",
            "Show a StatusNotifierItem tray icon with quick playback controls.",
            "Applies live. Required for background playback when closing the main window.",
            ui::m3_tooltip(
                ui::switch(
                    app.settings.enable_tray,
                    Some(Message::ToggleTray(!app.settings.enable_tray)),
                ),
                format!("System tray · {tray_label}"),
                tooltip::Position::Top,
            ),
        ),
        ui::divider(),
        ui::setting_row(
            "Minimize to tray on close",
            "Keep music playing in the background when you close the window.",
            "Use Ctrl+Q or the tray menu's Quit action to exit completely.",
            ui::switch(
                app.settings.minimize_to_tray == Some(true),
                Some(Message::ToggleMinimizeToTray(
                    app.settings.minimize_to_tray != Some(true),
                )),
            ),
        ),
        ui::divider(),
        ui::setting_row(
            "Discord Rich Presence",
            "Share the currently playing track and progress on your Discord profile.",
            "Connects locally over Discord IPC (applies live, off by default).",
            ui::m3_tooltip(
                ui::switch(
                    app.settings.enable_discord_rpc,
                    Some(Message::ToggleDiscordRpc(!app.settings.enable_discord_rpc)),
                ),
                format!("Discord Rich Presence · {rpc_label}"),
                tooltip::Position::Top,
            ),
        ),
    ]
    .spacing(12);
    if app.settings.enable_discord_rpc {
        audio_rows = audio_rows.push(ui::divider());
        audio_rows = audio_rows.push(ui::setting_row(
            "Discord album artwork",
            "Look up public album cover URLs for Rich Presence via enabled artwork APIs.",
            "Only sends artist and album titles to the artwork services enabled under Settings → Online.",
            ui::switch(
                app.settings.discord_fetch_artwork,
                Some(Message::ToggleDiscordArtwork(
                    !app.settings.discord_fetch_artwork,
                )),
            ),
        ));
    }
    let audio_sys = ui::section_card_labeled(
        Some("sliders"),
        "Audio & system",
        Some("Direct ALSA bridge behavior, ReplayGain scanning, tray, and Discord integration."),
        audio_rows.into(),
    );

    vec![appearance, graphics, audio_sys]
}
