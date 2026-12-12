//! Modular Settings feature split into clear, focused panels:
//! - [`general`]: Appearance, Graphics & Display, Audio & System.
//! - [`library`]: Music folders, scanning, and Listening Stats & Recaps.
//! - [`online`]: YouTube Music, Online Artwork APIs, Artist Pictures, and Lyrics Providers.
//! - [`equalizer`]: 32-band Parametric EQ editor.
//! - [`shortcuts`]: Grouped Keyboard Shortcuts reference (shared with the `?` modal).

pub mod equalizer;
pub mod general;
pub mod library;
pub mod online;
pub mod shortcuts;

use iced::widget::{column, container, row, scrollable, text_input, tooltip};
use iced::{Alignment, Element, Length, Padding};

use crate::ui::smooth_scroll::smooth;
use crate::{App, Message, SettingsSection, theme, ui};

/// Id of the settings page's scrollable (used by the screenshot harness).
pub const SETTINGS_SCROLL: &str = "settings-page";

/// Content width budget used for centered settings cards and clamping long folder paths.
pub(super) const MAX_SETTINGS_WIDTH: f32 = 880.0;

/// Renders the active Settings section.
pub(crate) fn view_settings(app: &App) -> Element<'_, Message> {
    if app.settings_section == SettingsSection::Equalizer {
        return equalizer::eq_page(app);
    }

    let cards: Vec<Element<'_, Message>> = match app.settings_section {
        SettingsSection::General => general::view_general(app),
        SettingsSection::Library => library::view_library(app),
        SettingsSection::Online => online::view_online(app),
        SettingsSection::Shortcuts => shortcuts::view_shortcuts(),
        SettingsSection::Equalizer => unreachable!(),
    };

    let body = column(cards)
        .spacing(16)
        .max_width(MAX_SETTINGS_WIDTH)
        .width(Length::Fill);

    smooth(
        scrollable(
            container(body)
                .width(Length::Fill)
                .align_x(Alignment::Center)
                .padding(Padding::ZERO.right(10.0)),
        )
        .id(iced::widget::Id::new(SETTINGS_SCROLL))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::scroll_style),
    )
}

/// Shared masked API-key / token field with a Show/Hide toggle pill.
pub(super) fn key_row<'a>(
    app: &'a App,
    label: &'a str,
    subtitle: &'a str,
    tooltip_detail: &'a str,
    placeholder: &str,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    let shown = app.artwork_keys_visible;
    ui::setting_row(
        label,
        subtitle,
        tooltip_detail,
        row![
            text_input(placeholder, value)
                .secure(!shown)
                .size(13)
                .padding([8, 12])
                .width(Length::Fixed(260.0))
                .style(theme::input_style)
                .on_input(on_input)
                .on_submit(Message::ArtworkKeysCommit(0)),
            ui::m3_tooltip(
                ui::surface_button(
                    None,
                    if shown { "Hide" } else { "Show" },
                    shown,
                    Some(Message::ToggleArtworkKeysVisible),
                ),
                if shown {
                    "Mask saved API keys and tokens"
                } else {
                    "Reveal saved API keys and tokens"
                },
                tooltip::Position::Top,
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into(),
    )
}

pub(super) fn discogs_token_row(app: &App) -> Element<'_, Message> {
    key_row(
        app,
        "Discogs token",
        "Free Personal Access Token from Discogs Settings → Developers.",
        "Stored locally in native-settings.json and sent only to api.discogs.com.",
        "Personal access token…",
        &app.settings.discogs_token,
        Message::DiscogsTokenChanged,
    )
}
