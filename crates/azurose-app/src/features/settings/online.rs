//! Settings → Online: YouTube Music, Album Artwork APIs, Artist Pictures, and Lyrics Providers.

use iced::widget::{column, row, tooltip};
use iced::{Alignment, Element};

use super::{discogs_token_row, key_row};
use crate::media::artist_art::{ArtistKey, ArtistSource};
use crate::{App, Message, ui};

/// A service toggle whose tooltip reports whether it is ready (`None`: no API key required).
fn source_toggle<'a>(
    label: &'a str,
    subtitle: &'a str,
    tooltip_detail: &'a str,
    on: bool,
    source: ArtistSource,
    status: Option<&str>,
) -> Element<'a, Message> {
    let toggle = ui::switch(on, Some(Message::ToggleArtistSource(source, !on)));
    let control: Element<'a, Message> = match status {
        Some(state) => ui::m3_tooltip(
            toggle,
            format!("{label} · {state}"),
            tooltip::Position::Top,
        ),
        None => toggle,
    };
    ui::setting_row(label, subtitle, tooltip_detail, control)
}

fn artwork_apis_section(app: &App) -> Element<'_, Message> {
    let discogs_has_token =
        azurose_linux::artwork_lookup::ArtworkProviders::from_settings(&app.settings)
            .discogs_ready();
    let discogs_label = if !app.settings.artwork_discogs {
        "Off"
    } else if discogs_has_token {
        "Ready"
    } else {
        "Token required"
    };
    let mut rows = column![
        ui::setting_row(
            "iTunes",
            "High-resolution official album covers via Apple iTunes Search (no key needed).",
            "Queries Apple iTunes Search API for album and track artwork (no API key required).",
            ui::switch(
                app.settings.artwork_itunes,
                Some(Message::ToggleArtworkItunes(!app.settings.artwork_itunes)),
            ),
        ),
        ui::divider(),
        ui::setting_row(
            "Deezer",
            "Album and track cover search via Deezer Public API (no key needed).",
            "Queries Deezer Public API for album and track artwork (no API key required).",
            ui::switch(
                app.settings.artwork_deezer,
                Some(Message::ToggleArtworkDeezer(!app.settings.artwork_deezer)),
            ),
        ),
        ui::divider(),
        ui::setting_row(
            "MusicBrainz",
            "Community release artwork via MusicBrainz & Cover Art Archive.",
            "Matches album release groups using album metadata tags (no API key required).",
            ui::switch(
                app.settings.artwork_musicbrainz,
                Some(Message::ToggleArtworkMusicbrainz(
                    !app.settings.artwork_musicbrainz,
                )),
            ),
        ),
        ui::divider(),
        ui::setting_row(
            "Discogs",
            "CD, vinyl, and soundtrack covers from Discogs (free Personal Access Token).",
            "Queries Discogs Database Search for physical and OST releases.",
            ui::m3_tooltip(
                ui::switch(
                    app.settings.artwork_discogs,
                    Some(Message::ToggleArtworkDiscogs(!app.settings.artwork_discogs)),
                ),
                format!("Discogs · {discogs_label}"),
                tooltip::Position::Top,
            ),
        ),
    ]
    .spacing(12);
    if app.settings.artwork_discogs {
        rows = rows.push(discogs_token_row(app));
    }
    rows = rows.push(ui::divider());
    rows = rows.push(
        row![ui::m3_tooltip(
            ui::surface_button(None, "Resync local covers", false, Some(Message::ResyncCovers)),
            "Re-extracts embedded and folder album covers across your library without removing tracks.",
            tooltip::Position::Top,
        )]
        .spacing(8)
        .align_y(Alignment::Center),
    );
    ui::section_card_labeled(
        Some("image"),
        "Online album artwork",
        Some("Used by the Tag Editor's online cover picker and Discord Rich Presence artwork."),
        rows.into(),
    )
}

fn artist_pictures_section(app: &App) -> Element<'_, Message> {
    let s = &app.settings;
    let needs = |on: bool, has: bool, what: &'static str| {
        if !on {
            "Off"
        } else if has {
            "Ready"
        } else {
            what
        }
    };
    let sources = azurose_linux::artwork_lookup::ArtistSources::from_settings(s);
    let audiodb = if !s.artist_theaudiodb {
        "Off"
    } else if sources.theaudiodb_own_key() {
        "Own key"
    } else {
        "Free shared key"
    };
    let built_in = azurose_linux::artwork_lookup::fanart_builtin_key();
    let personal = sources.fanart_has_personal_key();
    let fanart = if s.artist_fanart && built_in {
        if personal {
            "Built-in + personal key"
        } else {
            "Built-in key"
        }
    } else {
        needs(s.artist_fanart, sources.fanart_ready(), "Key required")
    };
    let discogs = needs(s.artist_discogs, sources.discogs_ready(), "Token required");

    let mut rows = column![
        source_toggle(
            "NetEase",
            "Queried first. Strong on CJK, anime/game OSTs, seiyuu, and indie composers.",
            "Asked first with an explicit empty placeholder when no portrait exists (no API key required).",
            s.artist_netease,
            ArtistSource::Netease,
            None,
        ),
        ui::divider(),
        source_toggle(
            "TheAudioDB",
            "Community artist portraits & MusicBrainz IDs (works with free shared key).",
            "Community-curated artist photos and logos, with MusicBrainz ids that fanart.tv uses (30 lookups/min on free key).",
            s.artist_theaudiodb,
            ArtistSource::TheAudioDb,
            Some(audiodb),
        ),
    ]
    .spacing(12);
    if s.artist_theaudiodb {
        rows = rows.push(key_row(
            app,
            "TheAudioDB key",
            "Optional supporter key (leave blank to use the free shared key).",
            "Optional key from theaudiodb.com. Sent only to theaudiodb.com.",
            "Optional — empty uses the free key",
            &s.theaudiodb_key,
            |v| Message::ArtistKeyChanged(ArtistKey::TheAudioDb, v),
        ));
    }
    rows = rows.push(ui::divider());
    rows = rows.push(source_toggle(
        "fanart.tv",
        "Curated HD artist portraits and logos for mainstream & international artists.",
        "Official builds bundle Azurose's project key; adding your own free key (fanart.tv → Profile → API Key) makes newer art available sooner.",
        s.artist_fanart,
        ArtistSource::Fanart,
        Some(fanart),
    ));
    if s.artist_fanart {
        rows = rows.push(key_row(
            app,
            "fanart.tv personal key",
            "Optional personal API key for faster access to newly uploaded artwork.",
            "Stored locally in native-settings.json and sent only to webservice.fanart.tv.",
            if built_in {
                "Optional — personal API key"
            } else {
                "Personal API key…"
            },
            &s.fanart_key,
            |v| Message::ArtistKeyChanged(ArtistKey::Fanart, v),
        ));
    }
    rows = rows.push(ui::divider());
    rows = rows.push(source_toggle(
        "Discogs",
        "Community artist portraits strong on composers and indie labels.",
        "Shares the Discogs Personal Access Token configured above.",
        s.artist_discogs,
        ArtistSource::Discogs,
        Some(discogs),
    ));
    if s.artist_discogs && !s.artwork_discogs {
        rows = rows.push(discogs_token_row(app));
    }
    rows = rows.push(ui::divider());
    rows = rows.push(source_toggle(
        "Deezer",
        "Broad fallback when earlier services have no portrait (no key needed).",
        "Fallback source when earlier services return no photo; may return an album cover for soundtrack labels.",
        s.artist_deezer,
        ArtistSource::Deezer,
        None,
    ));
    rows = rows.push(ui::divider());
    rows = rows.push(
        row![ui::m3_tooltip(
            ui::surface_button(
                None,
                "Refresh artist pictures",
                false,
                Some(Message::RefreshArtistPictures),
            ),
            "Clears auto-fetched artist pictures and cached misses, then refetches on your next Artists visit. Custom user-picked portraits are kept.",
            tooltip::Position::Top,
        )]
        .spacing(8)
        .align_y(Alignment::Center),
    );
    ui::section_card_labeled(
        Some("user"),
        "Artist pictures",
        Some("Queried in top-to-bottom priority order when browsing the Artists tab."),
        rows.into(),
    )
}

fn lyrics_providers_section(app: &App) -> Element<'_, Message> {
    let s = &app.settings;
    let rows = column![
        ui::setting_row(
            "LRCLIB",
            "Open synced (.lrc) and plain lyrics database (fast, no key needed).",
            "Strong coverage for international and Japanese tracks with accurate synced timestamps.",
            ui::switch(
                s.lyrics_lrclib,
                Some(Message::ToggleLyricsLrclib(!s.lyrics_lrclib)),
            ),
        ),
        ui::divider(),
        ui::setting_row(
            "NetEase",
            "Synced lyrics catalog strong on CJK, anime, and game soundtracks.",
            "NetEase Cloud Music lyrics catalog with synced timestamps (no API key required).",
            ui::switch(
                s.lyrics_netease,
                Some(Message::ToggleLyricsNetease(!s.lyrics_netease)),
            ),
        ),
        ui::divider(),
        ui::setting_row(
            "KuGou",
            "Broad synced lyrics coverage for CJK and global releases.",
            "KuGou Music synced lyrics catalog (no API key required).",
            ui::switch(
                s.lyrics_kugou,
                Some(Message::ToggleLyricsKugou(!s.lyrics_kugou)),
            ),
        ),
        ui::divider(),
        ui::setting_row(
            "Lyrics.ovh",
            "Plain-text fallback for Western songs when synced providers miss.",
            "Plain-text lyrics fallback (no API key required).",
            ui::switch(s.lyrics_ovh, Some(Message::ToggleLyricsOvh(!s.lyrics_ovh))),
        ),
        ui::divider(),
        row![ui::m3_tooltip(
            ui::surface_button(
                Some("download"),
                if app.lyrics_batch.as_ref().is_some_and(|b| b.running) {
                    "Fetching lyrics…"
                } else {
                    "Batch fetch lyrics"
                },
                app.lyrics_batch.is_some(),
                Some(Message::OpenLyricsBatchModal),
            ),
            "Fetch synced or plain lyrics for multiple folders or audio files using the enabled providers.",
            tooltip::Position::Top,
        )]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(12);
    ui::section_card_labeled(
        Some("note"),
        "Lyrics providers",
        Some("Used by the per-track lyric picker, batch fetcher, and YouTube Music fallback."),
        rows.into(),
    )
}

#[cfg(feature = "youtube-music")]
fn ytm_section(app: &App) -> Option<Element<'_, Message>> {
    use azurose_core::{YtmQuality, YtmVideoMaxHeight};
    use iced::widget::{text, text_input};
    use iced::Length;
    use crate::theme;

    let ytm_on = app.settings.ytm_enabled;
    let mut rows = column![ui::setting_row(
        "Enable YouTube Music",
        "Add the YouTube tab for streaming audio, official music videos, and timed lyrics.",
        "Streams via Innertube / yt-dlp + libmpv. YouTube Music plays stay strictly separate from local collections and native-stats.",
        ui::switch(ytm_on, Some(Message::ToggleYtmEnabled(!ytm_on))),
    )]
    .spacing(12);

    if ytm_on {
        let tool_text = match &app.ytm_tool_status {
            None => "Checking yt-dlp and JS runtime on PATH…".to_owned(),
            Some((Some(yt), Some(js))) => {
                let short_js = js.split('(').next().unwrap_or(js).trim();
                format!("Ready · yt-dlp {yt} · {short_js}")
            }
            Some((Some(yt), None)) => {
                format!("yt-dlp {yt} found, but deno/node/bun JS runtime is missing")
            }
            Some((None, _)) => "yt-dlp not found on PATH (install yt-dlp + deno/node)".to_owned(),
        };
        let tool_ok = app
            .ytm_tool_status
            .as_ref()
            .is_some_and(|(yt, js)| yt.is_some() && js.is_some());
        let tool_col = if app.ytm_tool_status.is_none() || tool_ok {
            theme::t().on_surface_variant
        } else {
            theme::t().error
        };
        rows = rows.push(ui::divider());
        rows = rows.push(ui::setting_row(
            "Stream extractor",
            "Uses yt-dlp and a JS runtime (deno, node, or bun) for fallback & Premium formats.",
            "Direct Innertube streaming runs first; yt-dlp + a JS runtime handle Premium 256 kbps and browser cookie import.",
            row![
                text(tool_text).size(12).color(tool_col),
                ui::m3_tooltip(
                    ui::surface_button(None, "Recheck", false, Some(Message::ProbeYtmTools)),
                    "Re-scan PATH and user bin directories for yt-dlp and JS runtimes",
                    tooltip::Position::Top,
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
        ));

        let quality_segments = YtmQuality::ALL
            .iter()
            .map(|&q| {
                (
                    q.label().to_owned(),
                    app.settings.ytm_quality == q,
                    Some(Message::SetYtmQuality(q)),
                )
            })
            .collect();
        rows = rows.push(ui::divider());
        rows = rows.push(ui::setting_row(
            "Stream audio quality",
            "Low (~48–70k), Normal (~128–160k), or High (up to 256k with Premium).",
            "Selects target YouTube Music audio bitrate (High reaches 256 kbps AAC/Opus when signed in with Premium).",
            ui::segmented_buttons(quality_segments, false),
        ));

        let video_segments = YtmVideoMaxHeight::ALL
            .iter()
            .map(|&h| {
                (
                    h.label().to_owned(),
                    app.settings.ytm_video_max_height == h,
                    Some(Message::SetYtmVideoMaxHeight(h)),
                )
            })
            .collect();
        rows = rows.push(ui::divider());
        rows = rows.push(ui::setting_row(
            "Music video quality",
            "Maximum resolution for Video mode in Full-Screen Now Playing.",
            "H.264 is preferred with VA-API hardware decoding when available.",
            ui::segmented_buttons(video_segments, false),
        ));

        rows = rows.push(ui::divider());
        rows = rows.push(ui::setting_row(
            "Autoplay Radio",
            "Automatically queue related songs when a YouTube Music queue ends.",
            "Triggers when Repeat is off and 1 or fewer tracks remain in the queue.",
            ui::switch(
                app.settings.ytm_autoplay_radio,
                Some(Message::ToggleYtmAutoplayRadio(
                    !app.settings.ytm_autoplay_radio,
                )),
            ),
        ));

        rows = rows.push(ui::divider());
        rows = rows.push(ui::setting_row(
            "Discord YouTube Music button",
            "Show a \"Listen on YouTube Music\" link button in Discord Rich Presence.",
            "Visible only while Discord Rich Presence is enabled and playing a YouTube Music track.",
            ui::switch(
                app.settings.ytm_discord_button,
                Some(Message::ToggleYtmDiscordButton(
                    !app.settings.ytm_discord_button,
                )),
            ),
        ));

        let account_desc = if app.ytm_auth_importing {
            "Importing YouTube Music cookies…".to_owned()
        } else if let Some(reason) = &app.ytm_auth.needs_reauth {
            format!("Session expired ({reason}). Continuing in Guest mode.")
        } else if app.ytm_auth.signed_in {
            let hint = app.ytm_auth.account_hint.as_deref().unwrap_or("Signed in");
            format!("Signed in ({hint}) · Personalized Home, Library & Premium streams enabled.")
        } else {
            "Guest mode (~160 kbps max). Connect your browser session for personalized Home, Library, Likes, and 256 kbps Premium streams.".to_owned()
        };

        let busy = app.ytm_auth_importing;
        let connect = app.ytm_connect_browser();
        let mut account_btns_row = row![].spacing(8).align_y(Alignment::Center);
        if let Some(source) = connect {
            let verb = if app.ytm_auth.signed_in || app.ytm_auth.needs_reauth.is_some() {
                "Reconnect with"
            } else {
                "Connect with"
            };
            account_btns_row = account_btns_row.push(ui::m3_tooltip(
                ui::filled_button(
                    Some("user"),
                    format!("{verb} {}", source.label()),
                    (!busy).then(|| Message::ImportYtmCookiesBrowser(source.clone())),
                ),
                "Reads your music.youtube.com session from this browser via yt-dlp. Sign in to YouTube Music there first; Chromium browsers may ask to unlock your desktop keyring.",
                tooltip::Position::Top,
            ));
        }
        account_btns_row = account_btns_row.push(ui::text_button(
            "Manual options",
            Some(if app.ytm_manual_cookies_open {
                "chevronup"
            } else {
                "chevrondown"
            }),
            Some(Message::ToggleYtmManualCookies),
        ));
        if app.ytm_auth.signed_in || app.ytm_auth.needs_reauth.is_some() {
            account_btns_row = account_btns_row.push(ui::m3_tooltip(
                ui::danger_button("Sign out", false, Some(Message::SignOutYtm)),
                "Deletes your saved YouTube Music cookies from this machine and returns to Guest mode.",
                tooltip::Position::Top,
            ));
        }
        let account_btns = account_btns_row.wrap().vertical_spacing(8);

        let browser_picker: Option<Element<'_, Message>> = match app.ytm_browsers.as_deref() {
            None if app.ytm_browsers_detecting => Some(
                text("Looking for browsers…")
                    .size(12)
                    .color(theme::t().on_surface_variant)
                    .into(),
            ),
            None => None,
            Some(d) => {
                let mut picker = row![
                    text("Browser")
                        .size(12)
                        .color(theme::t().on_surface_variant),
                    ytm_browser_dropdown(app, d, connect),
                ]
                .spacing(4)
                .align_y(Alignment::Center);
                if d.sources.is_empty() {
                    picker = picker.push(
                        text("No supported browser profile found. Sign in to YouTube Music in one, then Rescan, or use Manual options.")
                            .size(12)
                            .color(theme::t().on_surface_variant),
                    );
                }
                Some(picker.wrap().vertical_spacing(4).into())
            }
        };

        let mut account_col = column![
            ui::m3_tooltip(
                text("Account & Premium cookies")
                    .size(14)
                    .font(crate::theme::bold())
                    .color(theme::t().on_surface),
                "Cookies unlock personalized Home, Library, Likes, and up to 256 kbps Premium streams. Stored locally with 0600 permissions and sent only to music.youtube.com.",
                tooltip::Position::Top,
            ),
            text(account_desc).size(12).color(
                if app.ytm_auth.needs_reauth.is_some() {
                    theme::t().error
                } else {
                    theme::t().on_surface_variant
                }
            ),
            account_btns,
        ]
        .spacing(8);

        if let Some(picker) = browser_picker {
            account_col = account_col.push(picker);
        }

        if app.ytm_manual_cookies_open {
            account_col = account_col.push(
                row![
                    ui::m3_tooltip(
                        ui::surface_button(
                            None,
                            "Import cookies.txt",
                            busy,
                            (!busy).then_some(Message::PickYtmCookiesFile),
                        ),
                        "Choose a Netscape-format cookies.txt exported from music.youtube.com. Stored locally with 0600 permissions.",
                        tooltip::Position::Top,
                    ),
                    ui::m3_tooltip(
                        ui::surface_button(
                            None,
                            if app.ytm_cookie_paste_open {
                                "Hide paste box"
                            } else {
                                "Paste Cookie header"
                            },
                            false,
                            Some(Message::ToggleYtmCookiePaste),
                        ),
                        "Paste the Cookie: request header from DevTools → Network on music.youtube.com (must include SAPISID or __Secure-3PAPISID).",
                        tooltip::Position::Top,
                    ),
                ]
                .spacing(8)
                .wrap()
                .vertical_spacing(8),
            );
        }

        if app.ytm_cookie_paste_open {
            let can_save = !app.ytm_cookie_paste_buf.as_str().trim().is_empty();
            account_col = account_col.push(
                row![
                    text_input(
                        "Paste Cookie: header value (requires SAPISID / __Secure-3PAPISID)…",
                        app.ytm_cookie_paste_buf.as_str(),
                    )
                    .secure(true)
                    .style(theme::input_style)
                    .on_input(|s| {
                        Message::YtmCookiePasteChanged(crate::controller::RedactedString::new(s))
                    })
                    .on_submit(Message::SubmitYtmCookiePaste)
                    .size(13)
                    .padding([8, 12])
                    .width(Length::Fill),
                    ui::filled_button(
                        Some("check"),
                        "Save",
                        can_save.then_some(Message::SubmitYtmCookiePaste),
                    ),
                    ui::text_button("Cancel", None, Some(Message::ToggleYtmCookiePaste)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        rows = rows.push(ui::divider());
        rows = rows.push(account_col);
    }

    Some(ui::section_card_labeled(
        Some("play"),
        "YouTube Music",
        Some("Optional streaming integration with music videos, timed lyrics, and browser cookie import."),
        rows.into(),
    ))
}

#[cfg(feature = "youtube-music")]
const BROWSER_MENU_W: f32 = 300.0;
#[cfg(feature = "youtube-music")]
const BROWSER_MENU_MAX_H: f32 = 360.0;

#[cfg(feature = "youtube-music")]
fn ytm_browser_dropdown<'a>(
    app: &'a App,
    d: &'a azurose_core::BrowserDetection,
    connect: Option<&'a azurose_core::YtmBrowserSource>,
) -> Element<'a, Message> {
    use iced::widget::{button, container, scrollable, text};
    use iced::{Background, Length, Padding, Shadow, Vector};
    use crate::theme;

    let label_of = |i: usize, source: &azurose_core::YtmBrowserSource| {
        if d.default_index == Some(i) {
            format!("{} · default", source.label())
        } else {
            source.label()
        }
    };
    let anchor_label = d
        .sources
        .iter()
        .enumerate()
        .find(|(_, s)| connect == Some(*s))
        .map_or_else(|| "Choose browser".to_owned(), |(i, s)| label_of(i, s));
    let anchor = ui::text_button(
        anchor_label,
        Some(if app.ytm_browser_menu_open {
            "chevronup"
        } else {
            "chevrondown"
        }),
        Some(Message::ToggleYtmBrowserMenu),
    );
    if !app.ytm_browser_menu_open {
        return crate::ui::dropdown::dropdown(anchor, None, Message::CloseYtmBrowserMenu);
    }

    let t = theme::t();
    let heading = |label: &'static str| {
        container(
            text(label)
                .size(12)
                .font(crate::theme::bold())
                .color(t.on_surface_variant),
        )
        .padding([6, 12])
    };
    let mut list = column![heading("Found on this computer")].spacing(2);
    if d.sources.is_empty() {
        list = list.push(
            container(text("None").size(13).color(t.disabled_content())).padding([8, 12]),
        );
    }
    for (i, source) in d.sources.iter().enumerate() {
        let selected = connect == Some(source);
        let mut line = row![text(label_of(i, source)).size(13).width(Length::Fill)]
            .spacing(8)
            .align_y(Alignment::Center);
        if selected {
            line = line.push(ui::icons::icon("check", 16.0, t.on_secondary_container));
        }
        list = list.push(
            button(line)
                .width(Length::Fill)
                .padding([8, 12])
                .style(ui::nav_item_style(selected))
                .on_press(Message::PickYtmBrowser(i)),
        );
    }
    let missing: Vec<_> = azurose_core::YtmBrowser::ALL
        .iter()
        .filter(|b| !d.sources.iter().any(|s| s.browser == **b))
        .collect();
    if !missing.is_empty() {
        list = list.push(heading("Not installed"));
        for browser in missing {
            list = list.push(
                container(
                    row![
                        text(browser.label())
                            .size(13)
                            .color(t.disabled_content())
                            .width(Length::Fill),
                        text("not installed").size(11).color(t.disabled_content()),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8, 12]),
            );
        }
    }

    let footer = row![
        text("Sign in to YouTube Music there first.")
            .size(11)
            .color(t.on_surface_variant)
            .width(Length::Fill),
        ui::text_button(
            "Rescan",
            None,
            (!app.ytm_browsers_detecting).then_some(Message::DetectYtmBrowsers),
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let popup = container(
        column![
            container(
                scrollable(list.padding(Padding::from([0, 6]).right(14.0)))
                    .height(Length::Shrink)
                    .style(theme::scroll_style),
            )
            .max_height(BROWSER_MENU_MAX_H),
            container(footer).padding([0, 6]),
        ]
        .spacing(6),
    )
    .padding([8, 6])
    .width(BROWSER_MENU_W)
    .style(|_t| {
        let t = theme::t();
        container::Style {
            background: Some(Background::Color(t.surface_container_high)),
            border: theme::rounded(t.radius.large),
            shadow: Shadow {
                color: theme::with_alpha(t.shadow, 0.5),
                offset: Vector::new(0.0, 8.0),
                blur_radius: 24.0,
            },
            ..Default::default()
        }
    });
    crate::ui::dropdown::dropdown(anchor, Some(popup.into()), Message::CloseYtmBrowserMenu)
}

#[cfg(not(feature = "youtube-music"))]
fn ytm_section(_app: &App) -> Option<Element<'_, Message>> {
    None
}

pub(super) fn view_online(app: &App) -> Vec<Element<'_, Message>> {
    let mut cards = Vec::with_capacity(4);
    if let Some(ytm_card) = ytm_section(app) {
        cards.push(ytm_card);
    }
    cards.push(artwork_apis_section(app));
    cards.push(artist_pictures_section(app));
    cards.push(lyrics_providers_section(app));
    cards
}
