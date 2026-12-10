//! The app's modal dialogs: the confirm dialog (missing files, deleting a playlist or smart
//! playlist) and the background-play prompt asked on the first close. Both use the same frame: a
//! header strip, the body, and a footer with Cancel and a primary button.

use std::path::PathBuf;

use iced::widget::{
    column, container, mouse_area, opaque, row, scrollable, space, text, text_input,
};
use iced::{Alignment, Background, Element, Length, Padding};

use crate::features::library::fit;
use crate::ui::smooth_scroll::smooth;
use crate::{App, Message, theme, ui};

/// What a confirmed WARNING dialog does.
#[derive(Debug, Clone)]
pub enum ConfirmAction {
    /// Scan these roots again and drop the tracks whose files are gone.
    PruneMissing(Vec<PathBuf>),
    /// Delete a playlist and its unreferenced cover files.
    DeletePlaylist(i64),
    DeleteSmartPlaylist(i64),
    /// Delete the `(name, artist)` albums from `library.json`.
    DeleteAlbums(Vec<(String, String)>),
    /// Replace all collections (playlists, favorites, smart playlists) from a `.zip` backup.
    ReplaceCollectionsZip(PathBuf),
}

#[derive(Debug, Clone)]
pub struct ConfirmDialog {
    pub title: &'static str,
    /// A label introducing the target, e.g. "Target:" for one named item or "Targets:" for a count.
    pub target_label: &'static str,
    pub target: String,
    pub target_orange: bool,
    pub detail: Option<String>,
    pub note: &'static str,
    pub confirm: &'static str,
    pub action: ConfirmAction,
}

fn cancel_button<'a>(label: &'a str, msg: Message) -> Element<'a, Message> {
    ui::text_button(label, None, Some(msg))
}

pub fn ok_button<'a>(label: &'a str, msg: Message) -> Element<'a, Message> {
    ui::filled_button(None, label, Some(msg))
}

/// Chrome specification for [`modal_frame_sized`].
pub struct ModalChrome<'a> {
    pub title: &'a str,
    pub width: f32,
    pub header_right: Option<Element<'a, Message>>,
}

/// The shared modal: `chrome.width` px card centered over a dark backdrop. A click on the backdrop sends `dismiss`.
pub fn modal_frame_sized<'a>(
    chrome: ModalChrome<'a>,
    body: Element<'a, Message>,
    footer: Element<'a, Message>,
    dismiss: Option<Message>,
) -> Element<'a, Message> {
    let mut head_row = row![].spacing(8).align_y(Alignment::Center);
    head_row = head_row.push(
        text(chrome.title)
            .size(20.0)
            .font(theme::bold())
            .color(theme::t().on_surface),
    );
    if let Some(right) = chrome.header_right {
        head_row = head_row.push(space::horizontal()).push(right);
    }
    let head = container(head_row).padding([18, 24]).width(Length::Fill);
    let foot = container(footer).padding([14, 24]).width(Length::Fill);
    let inner = column![
        head,
        ui::divider(),
        container(body).padding(24).width(Length::Fill),
        ui::divider(),
        foot,
    ];
    let card = container(inner)
        .width(Length::Fixed(chrome.width))
        .style(|_t| {
            let t = theme::t();
            container::Style {
                background: Some(Background::Color(t.surface_container_high)),
                border: theme::rounded(t.radius.extra_large),
                text_color: Some(t.on_surface),
                shadow: iced::Shadow {
                    color: theme::with_alpha(t.shadow, 0.5),
                    offset: iced::Vector::new(0.0, 12.0),
                    blur_radius: 32.0,
                },
                ..Default::default()
            }
        });
    let card = crate::motion::enter(
        "modal-card",
        crate::motion::dialog_card(theme::t().surface_container_high),
        card,
    );
    let backdrop = crate::motion::enter(
        "modal",
        crate::motion::dialog_scrim(theme::with_alpha(theme::t().scrim, 0.5)),
        container(opaque(card))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    );
    match dismiss {
        Some(msg) => opaque(mouse_area(backdrop).on_press(msg)),
        None => opaque(backdrop),
    }
}

/// The shared modal: 448 px card centered over a dark backdrop.
pub fn modal_frame<'a>(
    title: &'a str,
    body: Element<'a, Message>,
    footer: Element<'a, Message>,
    dismiss: Option<Message>,
) -> Element<'a, Message> {
    modal_frame_sized(
        ModalChrome {
            title,
            width: 448.0,
            header_right: None,
        },
        body,
        footer,
        dismiss,
    )
}

/// Confirmation dialog with the target, optional detail block, optional note, Cancel and confirm button.
pub fn confirm_view(d: &ConfirmDialog) -> Element<'_, Message> {
    let target_color = if d.target_orange {
        theme::t().error
    } else {
        theme::t().on_surface
    };
    let mut body = column![
        row![
            text(d.target_label)
                .size(14)
                .color(theme::t().on_surface_variant),
            text(d.target.as_str())
                .size(14)
                .font(theme::bold())
                .color(target_color),
        ]
        .spacing(6)
        .wrap(),
    ]
    .spacing(6);
    if let Some(detail) = &d.detail {
        body = body.push(
            container(
                row![
                    container(space::horizontal())
                        .width(2)
                        .height(16)
                        .style(theme::fill_style(theme::t().error)),
                    text(detail.as_str()).size(14).color(theme::t().on_surface),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([2, 0]),
        );
    }
    body = body.push(text(d.note).size(14).color(theme::t().on_surface_variant));
    let confirm_btn = if d.target_orange {
        ui::danger_button(d.confirm, true, Some(Message::ConfirmAccept))
    } else {
        ok_button(d.confirm, Message::ConfirmAccept)
    };
    let footer = row![
        space::horizontal(),
        cancel_button("Cancel", Message::ConfirmCancel),
        confirm_btn,
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into();
    modal_frame(d.title, body.into(), footer, Some(Message::ConfirmCancel))
}

/// Blocking overlay shown while deleting albums from `library.json`.
pub fn deleting_overlay(turn: f32) -> Element<'static, Message> {
    let content = column![
        ui::circular_progress(48.0, turn, theme::t().media_primary),
        text("Deleting items…")
            .size(13)
            .font(theme::bold())
            .color(theme::t().on_media),
    ]
    .spacing(16)
    .align_x(Alignment::Center);
    opaque(
        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(|_t| container::Style {
                background: Some(Background::Color(theme::with_alpha(theme::t().scrim, 0.72))),
                ..Default::default()
            }),
    )
}

/// Background play: asked on the first close while "minimize to tray" was never chosen.
pub fn background_prompt(remember: bool) -> Element<'static, Message> {
    let check = ui::checkbox(
        remember,
        "Remember my choice",
        Message::BackgroundRemember(!remember),
    );
    let body = column![
        text("Keep music playing in the background?")
            .size(14)
            .color(theme::t().on_surface),
        text(
            "If you choose Minimize, the player will stay active in your system tray when closed. You can toggle this \
             setting anytime from the tray icon right-click menu.",
        )
        .size(13)
        .color(theme::t().on_surface_variant),
        column![ui::divider(), check].spacing(10),
    ]
    .spacing(14)
    .into();
    let footer = row![
        space::horizontal(),
        cancel_button("Quit", Message::BackgroundChoice(false)),
        ok_button("Minimize", Message::BackgroundChoice(true)),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into();
    modal_frame("Background play", body, footer, None)
}

/// A new playlist entry: asks for the name of a new playlist.
pub fn create_playlist_modal<'a>(app: &'a App) -> Element<'a, Message> {
    let body = text_input("Playlist name…", &app.new_playlist_name)
        .id(app.create_input_id.clone())
        .on_input(Message::NewPlaylistNameChanged)
        .on_submit(Message::CreatePlaylist)
        .size(14)
        .padding([10, 14])
        .width(Length::Fill)
        .style(theme::input_style)
        .into();
    let footer = row![
        space::horizontal(),
        cancel_button("Cancel", Message::ToggleCreatePlaylist(false)),
        ok_button("Create", Message::CreatePlaylist),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into();
    modal_frame(
        "New playlist",
        body,
        footer,
        Some(Message::ToggleCreatePlaylist(false)),
    )
}

/// Modal for importing a public Spotify or YouTube Music playlist and matching against local tracks.
pub fn remote_import_modal<'a>(
    m: &'a crate::app::types::RemoteImportModal,
) -> Element<'a, Message> {
    let field_label = |label: &'static str| {
        text(label)
            .size(12.0)
            .font(theme::bold())
            .color(theme::t().on_surface_variant)
    };
    let url_input = text_input(
        "https://open.spotify.com/playlist/... or https://music.youtube.com/playlist?list=...",
        &m.url,
    )
    .id(m.input_id.clone())
    .size(13)
    .padding([9, 12])
    .width(Length::Fill)
    .style(theme::input_style);
    let url_input = if m.fetching {
        url_input
    } else {
        url_input
            .on_input(Message::RemotePlaylistUrlChanged)
            .on_submit(Message::FetchRemotePlaylist)
    };

    let fetch_btn = ui::tonal_button(
        None,
        if m.fetching { "Fetching…" } else { "Fetch" },
        (!m.fetching && !m.url.trim().is_empty()).then_some(Message::FetchRemotePlaylist),
    );

    let mut body = column![
        field_label("Playlist URL (public Spotify or YouTube Music)"),
        row![url_input, fetch_btn]
            .spacing(8)
            .align_y(Alignment::Center),
    ]
    .spacing(8);

    if let Some(err) = &m.error {
        body = body.push(text(err.as_str()).size(12).color(theme::t().error));
    }

    let can_import = !m.fetching && !m.matched.is_empty();
    let total = m.matched.len() + m.unmatched.len();
    if let Some(source) = m.source {
        let name_input = text_input("Playlist name…", &m.name)
            .size(13)
            .padding([8, 12])
            .width(Length::Fill)
            .style(theme::input_style);
        let name_input = if m.fetching {
            name_input
        } else if can_import {
            name_input
                .on_input(Message::RemotePlaylistNameChanged)
                .on_submit(Message::CommitRemotePlaylistImport)
        } else {
            name_input.on_input(Message::RemotePlaylistNameChanged)
        };
        body = body.push(
            column![
                row![
                    field_label("Playlist name"),
                    space::horizontal(),
                    text(format!(
                        "{} · {} of {} matched",
                        source.label(),
                        m.matched.len(),
                        total
                    ))
                    .size(12.0)
                    .font(theme::bold())
                    .color(if m.matched.is_empty() {
                        theme::t().error
                    } else {
                        theme::t().primary
                    }),
                ]
                .align_y(Alignment::Center),
                name_input,
            ]
            .spacing(6),
        );
        if source == azurose_linux::RemotePlaylistSource::Spotify && total >= 100 {
            body = body.push(
                text("Spotify public embeds include up to the first 100 tracks.")
                    .size(12)
                    .color(theme::t().on_surface_variant),
            );
        }

        const PREVIEW_MATCHED_CAP: usize = 120;
        const PREVIEW_UNMATCHED_CAP: usize = 60;
        let mut preview = column![].spacing(4);
        for item in m.matched.iter().take(PREVIEW_MATCHED_CAP) {
            preview = preview.push(
                row![
                    crate::ui::icons::icon("check", 14.0, theme::t().primary),
                    text(fit(&item.local_title, 240.0, 12.0).into_owned())
                        .size(12)
                        .color(theme::t().on_surface)
                        .wrapping(iced::widget::text::Wrapping::None),
                    text("·").size(12).color(theme::t().on_surface_variant),
                    text(fit(&item.local_artist, 180.0, 12.0).into_owned())
                        .size(12)
                        .color(theme::t().on_surface_variant)
                        .wrapping(iced::widget::text::Wrapping::None),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }
        if m.matched.len() > PREVIEW_MATCHED_CAP {
            preview = preview.push(
                text(format!(
                    "+{} more matched tracks",
                    m.matched.len() - PREVIEW_MATCHED_CAP
                ))
                .size(12)
                .color(theme::t().primary),
            );
        }
        for item in m.unmatched.iter().take(PREVIEW_UNMATCHED_CAP) {
            preview = preview.push(
                row![
                    crate::ui::icons::icon("x", 14.0, theme::t().on_surface_muted),
                    text(fit(&item.title, 240.0, 12.0).into_owned())
                        .size(12)
                        .color(theme::t().on_surface_variant)
                        .wrapping(iced::widget::text::Wrapping::None),
                    text("·").size(12).color(theme::t().on_surface_variant),
                    text(fit(&item.artist, 180.0, 12.0).into_owned())
                        .size(12)
                        .color(theme::t().on_surface_variant)
                        .wrapping(iced::widget::text::Wrapping::None),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }
        if m.unmatched.len() > PREVIEW_UNMATCHED_CAP {
            preview = preview.push(
                text(format!(
                    "+{} more unmatched tracks",
                    m.unmatched.len() - PREVIEW_UNMATCHED_CAP
                ))
                .size(12)
                .color(theme::t().on_surface_variant),
            );
        }
        body = body.push(
            container(smooth(
                scrollable(container(preview).padding(Padding::from([8, 10])))
                    .height(Length::Fixed(190.0))
                    .style(theme::scroll_style),
            ))
            .width(Length::Fill)
            .style(|_t| container::Style {
                background: Some(Background::Color(theme::t().surface_container_low)),
                border: theme::rounded(theme::t().radius.medium),
                ..Default::default()
            }),
        );
    } else if !m.fetching && m.error.is_none() {
        body = body.push(
            text("Paste any public Spotify or YouTube Music playlist link. Tracks found in your local library will be added to a new playlist.")
                .size(13)
                .color(theme::t().on_surface_variant),
        );
    }

    let import_btn = ui::filled_button(
        None,
        "Import playlist",
        can_import.then_some(Message::CommitRemotePlaylistImport),
    );

    let footer = row![
        space::horizontal(),
        cancel_button("Cancel", Message::CloseRemotePlaylistImport),
        import_btn,
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into();

    modal_frame_sized(
        ModalChrome {
            title: "Import playlist",
            width: 560.0,
            header_right: None,
        },
        body.into(),
        footer,
        (!m.fetching).then_some(Message::CloseRemotePlaylistImport),
    )
}
