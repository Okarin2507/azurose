//! Settings → Library: music source folders, watching/scanning, and listening stats.

use iced::widget::{column, container, row, space, text, tooltip};
use iced::{Alignment, Background, Element, Length};

use super::MAX_SETTINGS_WIDTH;
use crate::{App, Message, theme, ui};

pub(super) fn view_library(app: &App) -> Vec<Element<'_, Message>> {
    let mut folders_col = column![].spacing(6);
    if app.settings.library_folders.is_empty() {
        folders_col = folders_col.push(
            container(
                text("No music folders configured yet. Add a folder to index your local library.")
                    .size(12.5)
                    .color(theme::t().on_surface_variant),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .style(|_t| container::Style {
                background: Some(Background::Color(theme::t().surface_container)),
                border: theme::rounded(theme::t().radius.small),
                ..Default::default()
            }),
        );
    } else {
        let card_w = (app.window_size.width - 80.0).min(MAX_SETTINGS_WIDTH);
        let path_budget = (card_w - 200.0).max(120.0);
        for f in &app.settings.library_folders {
            let shown = crate::features::library::fit(f, path_budget, 12.5);
            let cut = shown.len() != f.len();
            let path = text(shown.into_owned())
                .size(12.5)
                .color(theme::t().on_surface)
                .wrapping(iced::widget::text::Wrapping::None);
            let path: Element<'_, Message> = if cut {
                ui::m3_tooltip(path, f.clone(), tooltip::Position::Top)
            } else {
                path.into()
            };
            folders_col = folders_col.push(
                container(
                    row![
                        ui::icons::icon("folderplus", 15.0, theme::t().primary),
                        path,
                        space::horizontal(),
                        ui::m3_tooltip(
                            ui::text_button(
                                "Remove",
                                None,
                                Some(Message::RemoveLibraryFolder(f.clone())),
                            ),
                            "Stop watching this folder (audio files on disk are never deleted)",
                            tooltip::Position::Top,
                        ),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([6, 14])
                .style(|_t| container::Style {
                    background: Some(Background::Color(theme::t().surface_container)),
                    border: theme::rounded(theme::t().radius.small),
                    ..Default::default()
                }),
            );
        }
    }

    let library = ui::section_card_labeled(
        Some("folderplus"),
        "Library sources",
        Some("Local audio folders indexed by the parallel scanner and live folder watcher."),
        column![
            ui::setting_row(
                "Auto-watch music folders",
                "Detect added, edited, or moved audio files automatically in the background.",
                "Uses a 4-second debounced filesystem watcher; missing files always ask before pruning.",
                ui::switch(
                    app.settings.watch_folders,
                    Some(Message::ToggleWatchFolders(!app.settings.watch_folders)),
                ),
            ),
            ui::divider(),
            ui::setting_row(
                "Scan on startup",
                "Run a full library scan every time Azurose opens.",
                "Off by default to keep startup instant on large libraries; F5 Rescan and the folder watcher remain available.",
                ui::switch(
                    app.settings.scan_on_startup,
                    Some(Message::ToggleStartupScan(!app.settings.scan_on_startup)),
                ),
            ),
            ui::divider(),
            row![
                ui::m3_tooltip(
                    ui::filled_button(Some("plus"), "Add folders", Some(Message::PickFolders)),
                    "Choose one or more directories containing audio files",
                    tooltip::Position::Top,
                ),
                ui::m3_tooltip(
                    ui::tonal_button(Some("plus"), "Add files", Some(Message::PickFiles)),
                    "Import individual audio files into your library",
                    tooltip::Position::Top,
                ),
                ui::m3_tooltip(
                    ui::surface_button(None, "Rescan all", false, Some(Message::RescanLibrary)),
                    "Re-scan all configured folders now (F5)",
                    tooltip::Position::Top,
                ),
            ]
            .spacing(8)
            .wrap()
            .vertical_spacing(8),
            folders_col,
        ]
        .spacing(12)
        .into(),
    );

    let listening_on = app.settings.listening_stats;
    let listening = ui::section_card_labeled(
        Some("music"),
        "Listening stats & recap",
        Some("Private, strictly local listening log stored in ~/.azurose/listens/."),
        column![
            ui::setting_row(
                "Track listening history",
                "Log finished plays locally to power the Stats tab and monthly/yearly recaps.",
                "Turning this off pauses logging and hides the Stats tab; your existing history files are preserved.",
                ui::switch(
                    app.settings.listening_stats,
                    Some(Message::ToggleListeningStats(!app.settings.listening_stats)),
                ),
            ),
            ui::divider(),
            ui::setting_row(
                "Show monthly & yearly recap",
                "Present your monthly card and yearly story automatically when due.",
                "Requires Track listening history to be enabled.",
                ui::switch(
                    app.settings.recap_popups,
                    listening_on.then_some(Message::ToggleRecapPopups(!app.settings.recap_popups)),
                ),
            ),
        ]
        .spacing(12)
        .into(),
    );

    vec![library, listening]
}
