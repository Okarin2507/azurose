use iced::widget::text::Wrapping;
use iced::widget::{column, container, row, scrollable, space, text, tooltip};
use iced::{Alignment, Background, Color, Element, Length};

use crate::features::library as pages;
use crate::media::lyrics_fetch::{BatchItemOutcome, LyricSaveMode, LyricsBatchState};
use crate::motion::button;
use crate::overlays::dialogs;
use crate::ui::smooth_scroll::smooth;
use crate::{App, Message, theme, ui};

fn chip_badge<'a>(label: impl Into<String>, color: Color) -> Element<'a, Message> {
    ui::badge(label, theme::with_alpha(color, 0.14), color)
}

pub(crate) fn lyrics_batch_modal<'a>(
    app: &'a App,
    state: &'a LyricsBatchState,
) -> Element<'a, Message> {
    let idle = !state.running;
    let providers_ok = state.any_provider();
    let can_start = idle && !state.targets.is_empty() && providers_ok;

    let target_actions = row![
        ui::filled_button(
            Some("plus"),
            "Add folders",
            idle.then_some(Message::LyricsBatchPickFolders),
        ),
        ui::tonal_button(
            Some("plus"),
            "Add files",
            idle.then_some(Message::LyricsBatchPickFiles),
        ),
        ui::outlined_button(
            None,
            "Use library folders",
            false,
            (idle && !app.settings.library_folders.is_empty())
                .then_some(Message::LyricsBatchAddAllLibraryFolders),
        ),
        ui::text_button(
            "Clear",
            None,
            (idle && !state.targets.is_empty()).then_some(Message::LyricsBatchClearTargets),
        ),
    ]
    .spacing(8)
    .wrap()
    .vertical_spacing(6);

    let targets_list: Element<'_, Message> = if state.targets.is_empty() {
        let mut quick = column![
            text("No folders or files selected")
                .size(12)
                .font(theme::bold())
                .color(theme::t().on_surface_variant),
        ]
        .spacing(6);
        if app.settings.library_folders.is_empty() {
            quick = quick.push(
                text("Use Add folders or Add files above to batch-fetch lyrics.")
                    .size(12)
                    .color(theme::t().on_surface_variant),
            );
        } else {
            let mut folder_btns = column![].spacing(4);
            for folder in &app.settings.library_folders {
                folder_btns = folder_btns.push(ui::m3_tooltip(
                    button(
                        row![
                            chip_badge("LIB", theme::t().secondary),
                            text(pages::fit(folder, 490.0, 12.0).into_owned())
                                .size(12)
                                .color(theme::t().on_surface)
                                .wrapping(Wrapping::None),
                            space::horizontal(),
                            text("+ Add")
                                .size(12.0)
                                .font(theme::bold())
                                .color(theme::t().primary),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([6, 10])
                    .width(Length::Fill)
                    .style(ui::nav_item_style(false))
                    .on_press_maybe(
                        idle.then(|| Message::LyricsBatchAddLibraryFolder(folder.clone())),
                    ),
                    folder.clone(),
                    tooltip::Position::Top,
                ));
            }
            quick = quick.push(folder_btns);
        }
        smooth(
            scrollable(quick)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(5)
                        .scroller_width(5)
                        .spacing(4),
                ))
                .height(Length::Fixed(96.0))
                .style(theme::scroll_style),
        )
    } else {
        let rows: Vec<Element<'_, Message>> = state
            .targets
            .iter()
            .enumerate()
            .map(|(idx, t)| {
                let p_str = t.path.to_string_lossy().into_owned();
                let mut r = row![
                    chip_badge(
                        if t.is_dir { "Folder" } else { "File" },
                        if t.is_dir {
                            theme::t().secondary
                        } else {
                            theme::t().primary
                        },
                    ),
                    text(pages::fit_owned(p_str, 520.0, 12.0))
                        .size(12)
                        .color(theme::t().on_surface)
                        .width(Length::Fill)
                        .wrapping(Wrapping::None),
                ]
                .spacing(8)
                .align_y(Alignment::Center);
                if idle {
                    r = r.push(ui::m3_tooltip(
                        ui::icon_button_sized(
                            "x",
                            14.0,
                            28.0,
                            false,
                            None,
                            Some(Message::LyricsBatchRemoveTarget(idx)),
                        ),
                        "Remove this target",
                        tooltip::Position::Top,
                    ));
                }
                container(r)
                    .padding([6, 10])
                    .width(Length::Fill)
                    .style(|_t| container::Style {
                        background: Some(Background::Color(theme::t().surface_container)),
                        border: theme::rounded(theme::t().radius.small),
                        ..Default::default()
                    })
                    .into()
            })
            .collect();
        smooth(
            scrollable(column(rows).spacing(4))
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(5)
                        .scroller_width(5)
                        .spacing(4),
                ))
                .height(Length::Fixed(96.0))
                .style(theme::scroll_style),
        )
    };

    let targets_box = container(column![target_actions, targets_list].spacing(10))
        .padding(12)
        .width(Length::Fill)
        .style(|_t| container::Style {
            background: Some(Background::Color(theme::t().surface_container_low)),
            border: theme::rounded(theme::t().radius.medium),
            ..Default::default()
        });

    let save_mode_row = row![
        text("Save target")
            .size(12)
            .font(theme::bold())
            .color(theme::t().on_surface_variant)
            .width(Length::Fixed(124.0)),
        ui::segmented_buttons(
            vec![
                (
                    "Sidecar .lrc".to_owned(),
                    state.save_mode == LyricSaveMode::SidecarLrc,
                    idle.then_some(Message::LyricsBatchSetSaveMode(LyricSaveMode::SidecarLrc)),
                ),
                (
                    "Embed tag".to_owned(),
                    state.save_mode == LyricSaveMode::EmbedTag,
                    idle.then_some(Message::LyricsBatchSetSaveMode(LyricSaveMode::EmbedTag)),
                ),
                (
                    "Both".to_owned(),
                    state.save_mode == LyricSaveMode::Both,
                    idle.then_some(Message::LyricsBatchSetSaveMode(LyricSaveMode::Both)),
                ),
            ],
            false,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let providers_row = row![
        text("Providers")
            .size(12)
            .font(theme::bold())
            .color(theme::t().on_surface_variant)
            .width(Length::Fixed(124.0)),
        row![
            ui::m3_tooltip(
                ui::filter_chip(
                    "LRCLIB",
                    state.use_lrclib,
                    idle.then_some(Message::LyricsBatchToggleLrclib(!state.use_lrclib)),
                ),
                "Search LRCLIB (lrclib.net) for lyrics",
                tooltip::Position::Top,
            ),
            ui::m3_tooltip(
                ui::filter_chip(
                    "NetEase (OST/anime)",
                    state.use_netease,
                    idle.then_some(Message::LyricsBatchToggleNetease(!state.use_netease)),
                ),
                "Search NetEase for lyrics — strong for OST and anime soundtracks",
                tooltip::Position::Top,
            ),
            ui::m3_tooltip(
                ui::filter_chip(
                    "KuGou",
                    state.use_kugou,
                    idle.then_some(Message::LyricsBatchToggleKugou(!state.use_kugou)),
                ),
                "Search KuGou for lyrics",
                tooltip::Position::Top,
            ),
            ui::m3_tooltip(
                ui::filter_chip(
                    "Lyrics.ovh",
                    state.use_lyrics_ovh,
                    idle.then_some(Message::LyricsBatchToggleLyricsOvh(!state.use_lyrics_ovh)),
                ),
                "Search Lyrics.ovh for lyrics",
                tooltip::Position::Top,
            ),
        ]
        .spacing(8)
        .wrap()
        .vertical_spacing(6),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let skip_row = ui::m3_tooltip(
        row![
            text("Skip existing")
                .size(12)
                .font(theme::bold())
                .color(theme::t().on_surface_variant)
                .width(Length::Fixed(124.0)),
            ui::switch(
                state.skip_existing,
                idle.then_some(Message::LyricsBatchToggleSkipExisting(!state.skip_existing)),
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        "Skip tracks that already have .lrc or embedded lyrics",
        tooltip::Position::Top,
    );

    let options_box = container(column![save_mode_row, providers_row, skip_row].spacing(10))
        .padding(12)
        .width(Length::Fill)
        .style(|_t| container::Style {
            background: Some(Background::Color(theme::t().surface_container_low)),
            border: theme::rounded(theme::t().radius.medium),
            ..Default::default()
        });

    let mut body_col = column![targets_box, options_box].spacing(12);

    if state.running || state.finished {
        let total = state.discovered_total;
        let done = state.processed.min(total);
        let frac = if total == 0 {
            if state.running { 0.5 } else { 0.0 }
        } else {
            (done as f32 / total as f32).clamp(0.0, 1.0)
        };
        let bar_color = if state.cancelled {
            theme::t().tertiary
        } else if state.finished {
            theme::t().secondary
        } else {
            theme::t().primary
        };
        let status_label = if state.running {
            if state.phase == "discovering" {
                "Discovering audio files…".to_owned()
            } else if state.current_track.is_empty() {
                format!("Fetching {done} / {total}")
            } else {
                let fetching = format!("Fetching {done} / {total}");
                format!(
                    "{fetching} · {}",
                    pages::fit(&state.current_track, 360.0, 12.0)
                )
            }
        } else if state.cancelled {
            format!("Cancelled · {done} of {total} processed")
        } else {
            format!("Complete · {done} of {total} tracks")
        };

        let bar = ui::linear_progress(frac, Some(bar_color));

        let counters = row![
            chip_badge("Synced", theme::t().primary),
            text(state.found_synced.to_string())
                .size(12)
                .font(theme::bold())
                .color(theme::t().on_surface),
            chip_badge("Plain", theme::t().secondary),
            text(state.found_plain.to_string())
                .size(12)
                .font(theme::bold())
                .color(theme::t().on_surface),
            chip_badge("Skipped", theme::t().on_surface_variant),
            text(state.skipped.to_string())
                .size(12)
                .font(theme::bold())
                .color(theme::t().on_surface_variant),
            chip_badge("Miss", theme::t().on_surface_variant),
            text(state.not_found.to_string())
                .size(12)
                .font(theme::bold())
                .color(theme::t().on_surface_variant),
            chip_badge("Err", theme::t().error),
            text(state.failed.to_string())
                .size(12)
                .font(theme::bold())
                .color(theme::t().error),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let log_entries: Vec<Element<'_, Message>> = if state.log.is_empty() {
            vec![
                text(if state.running {
                    "Waiting for tracks…"
                } else {
                    "No tracks processed"
                })
                .size(12)
                .color(theme::t().on_surface_variant)
                .into(),
            ]
        } else {
            state
                .log
                .iter()
                .rev()
                .map(|entry| {
                    let (chip_txt, chip_col, suffix): (String, _, String) = match &entry.outcome {
                        BatchItemOutcome::Synced(src) => {
                            (format!("Synced · {src}"), theme::t().primary, String::new())
                        }
                        BatchItemOutcome::Plain(src) => (
                            format!("Plain · {src}"),
                            theme::t().secondary,
                            String::new(),
                        ),
                        BatchItemOutcome::Skipped => (
                            "Skipped".to_owned(),
                            theme::t().on_surface_variant,
                            String::new(),
                        ),
                        BatchItemOutcome::NotFound => (
                            "Miss".to_owned(),
                            theme::t().on_surface_variant,
                            String::new(),
                        ),
                        BatchItemOutcome::Failed(err) => {
                            ("Err".to_owned(), theme::t().error, format!(" ({err})"))
                        }
                    };
                    row![
                        chip_badge(chip_txt, chip_col),
                        text(format!(
                            "{}{}",
                            pages::fit(&entry.track_label, 420.0, 12.0),
                            suffix
                        ))
                        .size(12)
                        .color(theme::t().on_surface)
                        .wrapping(Wrapping::None),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into()
                })
                .collect()
        };

        let log_box = container(smooth(
            scrollable(column(log_entries).spacing(4))
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(5)
                        .scroller_width(5)
                        .spacing(4),
                ))
                .height(Length::Fixed(128.0))
                .style(theme::scroll_style),
        ))
        .padding(8)
        .width(Length::Fill)
        .style(|_t| container::Style {
            background: Some(Background::Color(theme::t().surface)),
            border: theme::rounded(theme::t().radius.small),
            ..Default::default()
        });

        body_col = body_col.push(
            container(
                column![
                    text(status_label)
                        .size(12)
                        .font(theme::bold())
                        .color(theme::t().on_surface)
                        .wrapping(Wrapping::None),
                    bar,
                    counters,
                    log_box,
                ]
                .spacing(8),
            )
            .padding(12)
            .width(Length::Fill)
            .style(|_t| container::Style {
                background: Some(Background::Color(theme::t().surface_container_low)),
                border: theme::rounded(theme::t().radius.medium),
                ..Default::default()
            }),
        );
    }

    let (hdr_txt, hdr_col) = if state.running {
        ("Running", theme::t().primary)
    } else if state.cancelled {
        ("Cancelled", theme::t().tertiary)
    } else if state.finished {
        ("Complete", theme::t().secondary)
    } else {
        ("Ready", theme::t().on_surface_variant)
    };

    let footer: Element<'_, Message> = if state.running {
        row![
            text("Fetching in background…")
                .size(12)
                .font(theme::bold())
                .color(theme::t().primary),
            space::horizontal(),
            ui::m3_tooltip(
                ui::outlined_button(
                    Some("minus"),
                    "Minimize",
                    false,
                    Some(Message::MinimizeLyricsBatchModal),
                ),
                "Hides this window to a compact progress popup at the bottom right while continuing in the background.",
                tooltip::Position::Top,
            ),
            ui::danger_button("Cancel fetch", true, Some(Message::LyricsBatchCancel)),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    } else {
        let hint: Element<'_, Message> = if state.targets.is_empty() {
            text("Add folders or files to begin")
                .size(12)
                .color(theme::t().on_surface_variant)
                .into()
        } else if !providers_ok {
            text("Enable at least one provider")
                .size(12)
                .color(theme::t().error)
                .into()
        } else {
            text(format!("{} target(s) queued", state.targets.len()))
                .size(12)
                .color(theme::t().on_surface_variant)
                .into()
        };
        row![
            hint,
            space::horizontal(),
            ui::text_button("Close", None, Some(Message::CloseLyricsBatchModal)),
            ui::filled_button(
                None,
                "Start fetch",
                can_start.then_some(Message::LyricsBatchStart),
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
    };

    dialogs::modal_frame_sized(
        dialogs::ModalChrome {
            title: "Batch lyrics fetch",
            width: (app.window_size.width - 48.0).clamp(440.0, 720.0),
            header_right: Some(
                text(hdr_txt)
                    .size(12)
                    .font(theme::bold())
                    .color(hdr_col)
                    .into(),
            ),
        },
        body_col.width(Length::Fill).into(),
        footer,
        Some(if state.running {
            Message::MinimizeLyricsBatchModal
        } else {
            Message::CloseLyricsBatchModal
        }),
    )
}
