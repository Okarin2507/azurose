//! Right-click and "⋯" action menus.

use std::collections::HashSet;

use azurose_core::{PlayableTrack, Track};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Shell, Widget, overlay};
use iced::widget::{column, container, mouse_area, opaque, row, scrollable, space, text};
use iced::{
    Alignment, Background, Color, Element, Event, Length, Padding, Point, Rectangle, Shadow, Size,
    Vector, mouse,
};

use crate::features::library::{DetailCtx, fit};
use crate::motion::button;
use crate::ui::icons;
use crate::ui::smooth_scroll::smooth;
use crate::{AlbumKey, App, Message, PlaylistView, theme, ui};

const MENU_WIDTH: f32 = 240.0;

#[derive(Debug, Clone)]
pub enum ContextMenuKind {
    Track {
        track: Box<Track>,
        album_artist: String,
        album_year: i32,
        removable_playlist: Option<i64>,
    },
    Album(AlbumKey),
    Playlist {
        view: PlaylistView,
        tracks: Vec<Track>,
    },
    DetailMore(DetailCtx),
    YtmTrack(Box<azurose_core::YtmTrack>),
}

#[derive(Debug, Clone)]
pub struct ContextMenu {
    pub pos: Point,
    pub kind: ContextMenuKind,
}

/// Wraps any element so a right-click over its bounds publishes `on_right_click(cursor_pos)`
/// without polling cursor position globally.
pub fn trigger<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    on_right_click: impl Fn(Point) -> Message + 'a,
) -> Element<'a, Message> {
    Element::new(ContextTrigger {
        content: content.into(),
        on_right_click: Some(Box::new(on_right_click)),
        on_left_click: None,
    })
}

/// Wraps a left-clickable control (such as a "⋯" button) so clicking it publishes `on_left_click(cursor_pos)`.
pub fn left_trigger<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    on_left_click: impl Fn(Point) -> Message + 'a,
) -> Element<'a, Message> {
    Element::new(ContextTrigger {
        content: content.into(),
        on_right_click: None,
        on_left_click: Some(Box::new(on_left_click)),
    })
}

struct ContextTrigger<'a, Message> {
    content: Element<'a, Message>,
    on_right_click: Option<Box<dyn Fn(Point) -> Message + 'a>>,
    on_left_click: Option<Box<dyn Fn(Point) -> Message + 'a>>,
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for ContextTrigger<'_, Message> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Some(on_left) = &self.on_left_click
            && let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event
            && cursor.is_over(layout.bounds())
        {
            let pos = cursor
                .position()
                .unwrap_or_else(|| layout.bounds().position());
            shell.publish(on_left(pos));
            shell.capture_event();
            return;
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        if shell.is_event_captured() {
            return;
        }
        if let Some(on_right) = &self.on_right_click
            && let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) = event
            && cursor.is_over(layout.bounds())
        {
            let pos = cursor
                .position()
                .unwrap_or_else(|| layout.bounds().position());
            shell.publish(on_right(pos));
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

struct Entry<'a> {
    kind: EntryKind<'a>,
}

enum EntryKind<'a> {
    Separator,
    Caption(&'a str),
    Action {
        icon: &'static str,
        icon_color: Color,
        label: String,
        danger: bool,
        msg: Message,
    },
    PlaylistRow {
        label: String,
        checked: bool,
        msg: Message,
    },
}

fn action<'a>(
    icon: &'static str,
    icon_color: Color,
    label: impl Into<String>,
    danger: bool,
    msg: Message,
) -> Entry<'a> {
    Entry {
        kind: EntryKind::Action {
            icon,
            icon_color,
            label: label.into(),
            danger,
            msg,
        },
    }
}

fn push_queue_actions<'a>(
    entries: &mut Vec<Entry<'a>>,
    tracks: &[Track],
    dim: Color,
    enqueue_label: &str,
) {
    let playable: Vec<PlayableTrack> = tracks.iter().cloned().map(PlayableTrack::from).collect();
    entries.push(action(
        "playnext",
        dim,
        "Play next",
        false,
        Message::PlayNextTracks(playable.clone()),
    ));
    entries.push(action(
        "listmusic",
        dim,
        enqueue_label,
        false,
        Message::EnqueueTracks(playable),
    ));
}

fn push_like_all_action<'a>(entries: &mut Vec<Entry<'a>>, app: &App, tracks: &[Track], dim: Color) {
    let track_ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
    let all_liked = !track_ids.is_empty() && track_ids.iter().all(|id| app.liked_set.contains(id));
    entries.push(action(
        if all_liked { "heartfilled" } else { "heart" },
        if all_liked { theme::t().tertiary } else { dim },
        if all_liked {
            "Unlike all tracks"
        } else {
            "Like all tracks"
        },
        false,
        Message::ToggleLikeTracks(track_ids),
    ));
}

fn push_custom_playlist_actions<'a>(entries: &mut Vec<Entry<'a>>, app: &App, id: i64, dim: Color) {
    let has_cover = app
        .collections
        .playlists
        .iter()
        .find(|p| p.id == id)
        .is_some_and(|p| p.cover_art.is_some());
    entries.push(action(
        "upload",
        dim,
        "Change cover",
        false,
        Message::PickPlaylistCover(id),
    ));
    if has_cover {
        entries.push(action(
            "trash",
            theme::t().error,
            "Remove cover",
            true,
            Message::RemovePlaylistCover(id),
        ));
    }
    entries.push(action(
        "download",
        dim,
        "Export M3U8",
        false,
        Message::ExportPlaylistM3u8(PlaylistView::Custom(id)),
    ));
    entries.push(action(
        "download",
        dim,
        "Export ZIP",
        false,
        Message::ExportPlaylistZip(id),
    ));
    entries.push(action(
        "trash",
        theme::t().error,
        "Delete playlist",
        true,
        Message::DeletePlaylist(id),
    ));
}

fn push_smart_playlist_actions<'a>(entries: &mut Vec<Entry<'a>>, app: &App, id: i64, dim: Color) {
    if let Some(sp) = app
        .collections
        .smart
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .find(|s| s.id == id)
    {
        entries.push(action(
            "filter",
            theme::t().primary,
            "Edit rules",
            false,
            Message::EditSmartPlaylist(sp.clone()),
        ));
        entries.push(action(
            "download",
            dim,
            "Export M3U8",
            false,
            Message::ExportPlaylistM3u8(PlaylistView::Smart(id)),
        ));
        entries.push(action(
            "trash",
            theme::t().error,
            "Delete smart playlist",
            true,
            Message::DeleteSmartPlaylist(id),
        ));
    }
}

fn push_liked_actions<'a>(entries: &mut Vec<Entry<'a>>, dim: Color) {
    entries.push(action(
        "download",
        dim,
        "Export M3U8",
        false,
        Message::ExportPlaylistM3u8(PlaylistView::Liked),
    ));
}

fn push_playlist_entries<'a>(
    entries: &mut Vec<Entry<'a>>,
    app: &App,
    tracks: &[Track],
    with_sep: bool,
) {
    if with_sep {
        entries.push(Entry {
            kind: EntryKind::Separator,
        });
        entries.push(Entry {
            kind: EntryKind::Caption("Add to playlist"),
        });
    }
    if app.collections.playlists.is_empty() {
        entries.push(Entry {
            kind: EntryKind::Caption("No playlists yet"),
        });
        return;
    }
    let track_ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
    for p in &app.collections.playlists {
        let set: HashSet<&str> = p.track_ids.iter().map(String::as_str).collect();
        let all = !track_ids.is_empty() && track_ids.iter().all(|id| set.contains(id.as_str()));
        entries.push(Entry {
            kind: EntryKind::PlaylistRow {
                label: p.name.clone(),
                checked: all,
                msg: Message::TogglePlaylistTracks {
                    playlist_id: p.id,
                    track_ids: track_ids.clone(),
                },
            },
        });
    }
}

/// Clamps the floating menu origin `(x, y)` and returns `(x, y, max_h)` inside `window`.
fn clamp_menu_position(pos: Point, window: Size, est_h: f32) -> (f32, f32, f32) {
    let max_h = (window.height - 32.0).max(180.0);
    let clamped_h = est_h.min(max_h);
    let x = pos
        .x
        .clamp(8.0, (window.width - MENU_WIDTH - 12.0).max(8.0));
    let y = pos
        .y
        .clamp(8.0, (window.height - clamped_h - 12.0).max(8.0));
    (x, y, max_h)
}

/// Builds the context menu overlay clamped inside `app.window_size`.
pub fn view<'a>(app: &'a App, menu: &'a ContextMenu) -> Element<'a, Message> {
    let dim = theme::t().on_surface_variant;
    let mut entries: Vec<Entry<'a>> = Vec::new();
    let (title, title_color) = match &menu.kind {
        ContextMenuKind::Track {
            track,
            album_artist,
            album_year,
            removable_playlist,
        } => {
            let liked = app.liked_set.contains(&track.id);
            entries.push(action(
                if liked { "heartfilled" } else { "heart" },
                if liked { theme::t().tertiary } else { dim },
                if liked {
                    "Remove favorite"
                } else {
                    "Add to favorites"
                },
                false,
                Message::ToggleLike(track.id.clone()),
            ));
            entries.push(action(
                "pencil",
                dim,
                "Edit tags",
                false,
                Message::OpenTagEditor((**track).clone(), album_artist.clone(), *album_year),
            ));
            push_queue_actions(
                &mut entries,
                std::slice::from_ref(track.as_ref()),
                dim,
                "Add to queue",
            );
            if let Some(pid) = removable_playlist {
                entries.push(action(
                    "trash",
                    theme::t().error,
                    "Remove from playlist",
                    true,
                    Message::RemoveTrackFromPlaylist {
                        playlist_id: *pid,
                        track_id: track.id.clone(),
                    },
                ));
            }
            push_playlist_entries(
                &mut entries,
                app,
                std::slice::from_ref(track.as_ref()),
                true,
            );
            ("Actions", theme::t().primary)
        }
        ContextMenuKind::Album(key) => {
            let tracks = app
                .find_album(key)
                .map(|a| a.tracks.clone())
                .unwrap_or_default();
            push_queue_actions(&mut entries, &tracks, dim, "Add all to queue");
            push_like_all_action(&mut entries, app, &tracks, dim);
            entries.push(action(
                "pencil",
                dim,
                "Edit album tags",
                false,
                Message::OpenAlbumTagEditor(key.clone()),
            ));
            entries.push(action(
                "trash",
                theme::t().error,
                "Delete album",
                true,
                Message::DeleteAlbum(key.clone(), false),
            ));
            push_playlist_entries(&mut entries, app, &tracks, true);
            ("Album actions", theme::t().primary)
        }
        ContextMenuKind::Playlist { view, tracks } => {
            push_queue_actions(&mut entries, tracks, dim, "Add all to queue");
            match view {
                PlaylistView::Custom(id) => {
                    push_like_all_action(&mut entries, app, tracks, dim);
                    push_custom_playlist_actions(&mut entries, app, *id, dim);
                    push_playlist_entries(&mut entries, app, tracks, true);
                    ("Playlist actions", theme::t().primary)
                }
                PlaylistView::Liked => {
                    push_liked_actions(&mut entries, dim);
                    push_playlist_entries(&mut entries, app, tracks, true);
                    ("Favorite actions", theme::t().tertiary)
                }
                PlaylistView::Smart(id) => {
                    push_smart_playlist_actions(&mut entries, app, *id, dim);
                    push_playlist_entries(&mut entries, app, tracks, true);
                    ("Smart playlist actions", theme::t().secondary)
                }
            }
        }
        ContextMenuKind::DetailMore(ctx) => match ctx {
            DetailCtx::Album(key) => {
                let tracks = app
                    .find_album(key)
                    .map(|a| a.tracks.clone())
                    .unwrap_or_default();
                push_queue_actions(&mut entries, &tracks, dim, "Add all to queue");
                entries.push(action(
                    "pencil",
                    dim,
                    "Edit album tags",
                    false,
                    Message::OpenAlbumTagEditor(key.clone()),
                ));
                entries.push(action(
                    "trash",
                    theme::t().error,
                    "Delete album",
                    true,
                    Message::DeleteAlbum(key.clone(), true),
                ));
                ("Album actions", theme::t().primary)
            }
            DetailCtx::Artist(key) => {
                let tracks: Vec<Track> = app
                    .find_artist(key)
                    .map(|artist| {
                        artist
                            .album_indices
                            .iter()
                            .filter_map(|&idx| app.albums.get(idx))
                            .flat_map(|a| a.tracks.iter().cloned())
                            .collect()
                    })
                    .unwrap_or_default();
                push_queue_actions(&mut entries, &tracks, dim, "Add all to queue");
                push_like_all_action(&mut entries, app, &tracks, dim);
                entries.push(action(
                    "image",
                    dim,
                    "Change artist image",
                    false,
                    Message::PickArtistCover(key.clone()),
                ));
                if app.artist_art.is_custom(key) {
                    entries.push(action(
                        "x",
                        theme::t().error,
                        "Reset artist image",
                        true,
                        Message::ResetArtistCover(key.clone()),
                    ));
                }
                push_playlist_entries(&mut entries, app, &tracks, true);
                ("Artist actions", theme::t().primary)
            }
            DetailCtx::Playlist(PlaylistView::Custom(id)) => {
                push_custom_playlist_actions(&mut entries, app, *id, dim);
                ("Playlist actions", theme::t().primary)
            }
            DetailCtx::Playlist(PlaylistView::Smart(id)) => {
                push_smart_playlist_actions(&mut entries, app, *id, dim);
                ("Smart playlist actions", theme::t().secondary)
            }
            DetailCtx::Playlist(PlaylistView::Liked) => {
                push_liked_actions(&mut entries, dim);
                ("Favorite actions", theme::t().tertiary)
            }
        },
        ContextMenuKind::YtmTrack(track) => {
            let owned = (**track).clone();
            entries.push(action(
                "play",
                theme::t().primary,
                "Play",
                false,
                Message::Ytm(crate::YtmMsg::PlayTracks(
                    std::sync::Arc::from([owned.clone()]),
                    0,
                )),
            ));
            entries.push(action(
                "playnext",
                dim,
                "Play next",
                false,
                Message::Ytm(crate::YtmMsg::PlayNext(owned.clone())),
            ));
            entries.push(action(
                "listplus",
                dim,
                "Add to queue",
                false,
                Message::Ytm(crate::YtmMsg::Enqueue(owned.clone())),
            ));
            entries.push(action(
                "music",
                theme::t().secondary,
                "Start radio",
                false,
                Message::Ytm(crate::YtmMsg::StartRadio(owned.clone())),
            ));
            if let Some(album_id) = &owned.album_browse_id {
                entries.push(action(
                    "disc",
                    dim,
                    "Go to album",
                    false,
                    Message::Ytm(crate::YtmMsg::OpenCollection {
                        browse_id: album_id.clone(),
                        title_hint: owned.album.clone(),
                    }),
                ));
            }
            if let Some(artist_id) = &owned.artist_browse_id {
                entries.push(action(
                    "user",
                    dim,
                    "Go to artist",
                    false,
                    Message::Ytm(crate::YtmMsg::OpenArtist {
                        browse_id: artist_id.clone(),
                        name_hint: owned.artist.clone(),
                    }),
                ));
            }
            entries.push(Entry {
                kind: EntryKind::Separator,
            });
            entries.push(action(
                "maximize2",
                dim,
                "Open in browser",
                false,
                Message::Ytm(crate::YtmMsg::OpenInBrowser(owned.video_id.clone())),
            ));
            entries.push(action(
                "note",
                dim,
                "Copy link",
                false,
                Message::Ytm(crate::YtmMsg::CopyLink(owned.video_id)),
            ));
            ("YouTube Music", theme::t().primary)
        }
    };

    let mut est_h: f32 = 36.0;
    let mut rows: Vec<Element<'a, Message>> = Vec::with_capacity(entries.len());
    for e in entries {
        match e.kind {
            EntryKind::Separator => {
                est_h += 9.0;
                rows.push(ui::divider());
                rows.push(space::vertical().height(4).into());
            }
            EntryKind::Caption(c) => {
                est_h += 24.0;
                rows.push(
                    container(
                        text(c)
                            .size(11.0)
                            .font(theme::bold())
                            .color(theme::t().on_surface_variant),
                    )
                    .padding([4, 12])
                    .into(),
                );
            }
            EntryKind::Action {
                icon,
                icon_color,
                label,
                danger,
                msg,
            } => {
                est_h += 34.0;
                rows.push(menu_button(
                    row![
                        icons::icon(
                            icon,
                            16.0,
                            if danger { theme::t().error } else { icon_color },
                        ),
                        text(label).size(13).color(if danger {
                            theme::t().error
                        } else {
                            theme::t().on_surface
                        }),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .into(),
                    danger,
                    msg,
                ));
            }
            EntryKind::PlaylistRow {
                label,
                checked,
                msg,
            } => {
                est_h += 32.0;
                let mut content = row![].spacing(8).align_y(Alignment::Center);
                content = content.push(
                    text(fit(&label, 170.0, 13.0).into_owned())
                        .size(13)
                        .color(theme::t().on_surface)
                        .width(Length::Fill),
                );
                if checked {
                    content = content.push(icons::icon("check", 16.0, theme::t().primary));
                }
                rows.push(menu_button(content.into(), false, msg));
            }
        }
    }

    let (x, y, max_h) = clamp_menu_position(menu.pos, app.window_size, est_h);

    let header = column![
        container(
            text(title)
                .size(12.0)
                .font(theme::bold())
                .color(title_color),
        )
        .padding([8, 12])
        .width(Length::Fill),
        ui::divider(),
    ];

    let list = smooth(
        scrollable(column(rows).spacing(1))
            .height(Length::Shrink)
            .style(theme::scroll_style),
    );
    let card = opaque(
        container(column![header, list].spacing(4))
            .padding(4)
            .width(Length::Fixed(MENU_WIDTH))
            .max_height(max_h)
            .style(|_t| {
                let t = theme::t();
                container::Style {
                    background: Some(Background::Color(t.surface_container_high)),
                    border: theme::rounded(t.radius.medium),
                    shadow: Shadow {
                        color: theme::with_alpha(t.shadow, 0.5),
                        offset: Vector::new(0.0, 8.0),
                        blur_radius: 24.0,
                    },
                    ..Default::default()
                }
            }),
    );

    let card = crate::motion::enter("context-menu", crate::motion::MENU_OPEN, card);
    let placed = container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding {
            top: y,
            left: x,
            right: 0.0,
            bottom: 0.0,
        });

    opaque(
        mouse_area(placed)
            .on_press(Message::CloseContextMenu)
            .on_right_press(Message::CloseContextMenu),
    )
}

fn menu_button<'a>(
    content: Element<'a, Message>,
    danger: bool,
    msg: Message,
) -> Element<'a, Message> {
    button(content)
        .width(Length::Fill)
        .padding([7, 12])
        .style(move |_t, st| {
            let t = theme::t();
            let hover = matches!(st, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if hover {
                    if danger {
                        theme::with_alpha(t.error, 0.12)
                    } else {
                        theme::with_alpha(t.on_surface, 0.08)
                    }
                } else {
                    Color::TRANSPARENT
                })),
                text_color: t.on_surface,
                border: theme::rounded(t.radius.small),
                ..Default::default()
            }
        })
        .on_press(msg)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_position_clamps_near_edges_and_small_windows() {
        let win = Size::new(800.0, 600.0);
        let (x, y, max_h) = clamp_menu_position(Point::new(790.0, 590.0), win, 300.0);
        assert_eq!(max_h, 568.0);
        assert_eq!(x, 800.0 - MENU_WIDTH - 12.0);
        assert_eq!(y, 600.0 - 300.0 - 12.0);

        let (x_tl, y_tl, _) = clamp_menu_position(Point::new(-20.0, -5.0), win, 200.0);
        assert_eq!((x_tl, y_tl), (8.0, 8.0));

        // Tiny window falls back cleanly to minimum floor 8.0 and 180.0 max height.
        let tiny = Size::new(100.0, 120.0);
        let (xt, yt, max_ht) = clamp_menu_position(Point::new(90.0, 90.0), tiny, 400.0);
        assert_eq!(max_ht, 180.0);
        assert_eq!((xt, yt), (8.0, 8.0));
    }
}
