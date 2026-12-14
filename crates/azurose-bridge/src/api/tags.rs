//! The tag editor (WP5.6, O5): one `Tags::Save` command with the fields the user changed.
//!
//! Only non-null fields are written, so an untouched field keeps the file's own value
//! (UX_SPEC §4.11). The outcome arrives as `Tags::Saved { failed }`; the dialog lists failures
//! under its fields, never in a toast.

use azurose_core::TagEdit;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::tags;

use crate::api::engine::{BridgeError, engine, send_or_closed};

/// The tag fields the editor can change; `None` means "keep what the file has".
///
/// `cover_image` is a local image path (the O5 cover picker writes it into every target);
/// `remove_cover` strips the embedded art; `lyrics` replaces the embedded lyrics text.
pub struct TagEditDto {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub year: Option<u32>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub cover_image: Option<String>,
    pub remove_cover: bool,
    pub lyrics: Option<String>,
}

impl TagEditDto {
    pub(crate) fn into_edit(self) -> TagEdit {
        TagEdit {
            title: self.title,
            artist: self.artist,
            album: self.album,
            album_artist: self.album_artist,
            year: self.year,
            track: self.track,
            disc: self.disc,
            cover_image: self.cover_image.map(std::path::PathBuf::from),
            remove_cover: self.remove_cover,
            lyrics: self.lyrics,
            replay_gain: None,
        }
    }
}

/// Writes [edit] into every file in [paths] (`Tags::Save`), for one track or a whole album.
///
/// `album_key` lets the engine refresh that album's cached cover when the edit changed it; it
/// may be null for a track outside an album. The result arrives as `Tags::Saved`.
pub fn save_tags(
    paths: Vec<String>,
    album_key: Option<String>,
    edit: TagEditDto,
) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Tags(tags::Command::Save {
            paths: paths.into_iter().map(std::path::PathBuf::from).collect(),
            album_key,
            edit: edit.into_edit(),
        }),
    )
}
