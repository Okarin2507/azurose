//! Shared keyboard shortcut catalog and the Settings → Shortcuts view.
//!
//! Both the Settings page and the `?` overlay modal read from [`SHORTCUT_GROUPS`] so keybind
//! documentation never drifts out of sync.

use iced::widget::{column, row, space, text};
use iced::{Alignment, Element, Length};

use crate::{Message, theme, ui};

pub struct ShortcutEntry {
    pub keys: &'static [&'static str],
    pub action: &'static str,
    pub detail: &'static str,
}

pub struct ShortcutGroup {
    pub icon: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub entries: &'static [ShortcutEntry],
}

pub const SHORTCUT_GROUPS: &[ShortcutGroup] = &[
    ShortcutGroup {
        icon: "play",
        title: "Playback & volume",
        subtitle: "Global transport and volume controls (paused while typing in a text field).",
        entries: &[
            ShortcutEntry {
                keys: &["Space"],
                action: "Play / Pause",
                detail: "Toggle playback on the current track.",
            },
            ShortcutEntry {
                keys: &["←", "→"],
                action: "Previous / Next track",
                detail: "Previous restarts the current track after the first 3 seconds.",
            },
            ShortcutEntry {
                keys: &["Shift + ←", "Shift + →"],
                action: "Seek −10 s / +10 s",
                detail: "Hold to seek continuously across the track.",
            },
            ShortcutEntry {
                keys: &["Ctrl + S"],
                action: "Toggle shuffle",
                detail: "Shuffles the active album or playlist while keeping the current track first.",
            },
            ShortcutEntry {
                keys: &["Ctrl + R"],
                action: "Cycle repeat mode",
                detail: "Switches between Off, Repeat Queue, and Repeat One.",
            },
            ShortcutEntry {
                keys: &["M"],
                action: "Mute / Unmute",
                detail: "Silences output without losing your volume level.",
            },
            ShortcutEntry {
                keys: &["K / J", "↑ / ↓"],
                action: "Volume up / down",
                detail: "Steps volume smoothly; hold to keep adjusting.",
            },
        ],
    },
    ShortcutGroup {
        icon: "search",
        title: "Navigation & library",
        subtitle: "Jump straight to search, refresh your library, or dismiss overlays.",
        entries: &[
            ShortcutEntry {
                keys: &["/", "Ctrl + F"],
                action: "Focus search",
                detail: "Focuses library search (or YouTube Music search while on the YouTube tab).",
            },
            ShortcutEntry {
                keys: &["F5"],
                action: "Rescan library",
                detail: "Scans configured music folders for new or updated files.",
            },
            ShortcutEntry {
                keys: &["Esc"],
                action: "Close menu / go back",
                detail: "Closes the topmost dialog, popup, or view one layer at a time.",
            },
        ],
    },
    ShortcutGroup {
        icon: "maximize2",
        title: "Full-screen & music video",
        subtitle: "Immersive Now Playing controls and video layout shortcuts.",
        entries: &[
            ShortcutEntry {
                keys: &["F"],
                action: "Toggle full-screen player",
                detail: "Opens or closes the full-screen Now Playing view with synced lyrics.",
            },
            ShortcutEntry {
                keys: &["T", "Double-click video"],
                action: "Toggle lyrics & queue panel",
                detail: "Hides or shows the side panel in music-video mode so the video expands.",
            },
        ],
    },
    ShortcutGroup {
        icon: "miniplayer",
        title: "Window & help",
        subtitle: "Switch window modes, view shortcuts, or quit cleanly.",
        entries: &[
            ShortcutEntry {
                keys: &["Ctrl + M"],
                action: "Toggle mini player",
                detail: "Switches between the main window and the compact 400 × 122 mini player.",
            },
            ShortcutEntry {
                keys: &["?"],
                action: "Quick shortcuts overlay",
                detail: "Opens or closes the floating keyboard shortcut cheat sheet.",
            },
            ShortcutEntry {
                keys: &["Ctrl + Q"],
                action: "Quit Azurose",
                detail: "Flushes pending saves, restores audio defaults, and exits cleanly.",
            },
        ],
    },
];

/// Renders a horizontal sequence of styled keycaps separated by `" / "` when alternatives exist.
pub(crate) fn keycap_group<'a>(keys: &'static [&'static str]) -> Element<'a, Message> {
    let mut r = row![].spacing(6).align_y(Alignment::Center);
    for (i, key) in keys.iter().enumerate() {
        if i > 0 {
            r = r.push(
                text("or")
                    .size(11.0)
                    .color(theme::t().on_surface_muted),
            );
        }
        r = r.push(ui::keycap(*key));
    }
    r.into()
}

pub(super) fn view_shortcuts<'a>() -> Vec<Element<'a, Message>> {
    let t = theme::t();
    let mut cards = Vec::with_capacity(SHORTCUT_GROUPS.len() + 1);

    for group in SHORTCUT_GROUPS {
        let mut rows = column![].spacing(10);
        for (i, entry) in group.entries.iter().enumerate() {
            if i > 0 {
                rows = rows.push(ui::divider());
            }
            let copy = column![
                text(entry.action)
                    .size(14.0)
                    .font(theme::bold())
                    .color(t.on_surface),
                text(entry.detail)
                    .size(12.0)
                    .color(t.on_surface_variant)
                    .wrapping(iced::widget::text::Wrapping::Word),
            ]
            .spacing(2)
            .width(Length::Fill);

            rows = rows.push(
                row![copy, space::horizontal().width(12), keycap_group(entry.keys)]
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
            );
        }
        cards.push(ui::section_card_labeled(
            Some(group.icon),
            group.title,
            Some(group.subtitle),
            rows.into(),
        ));
    }

    cards.push(ui::section_card_labeled(
        Some("info"),
        "Media keys & MPRIS2",
        None,
        text("Hardware media keys, desktop panel widgets, and playerctl work automatically over MPRIS2 (org.mpris.MediaPlayer2.azurose) even when Azurose is minimized to the tray.")
            .size(12.5)
            .color(t.on_surface_variant)
            .wrapping(iced::widget::text::Wrapping::Word)
            .into(),
    ));

    cards
}
