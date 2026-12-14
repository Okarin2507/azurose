//! Library maintenance the O5/O9 overlays send (WP5.6): prune missing files, remove albums,
//! and set or reset one album's cover from a local image.
//!
//! Kept out of `api/library.rs` for the §3.8 size limits; the functions are plain projections of
//! the engine commands, with the same error mapping.

use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::library;

use crate::api::engine::BridgeError;

/// Prunes the missing tracks the user confirmed in the O9 Review dialog (GAP-E5).
///
/// `roots` are the roots the engine reported in `MissingTracks`; the engine rescans them and
/// drops the entries whose files are gone. Playlist memberships go with them (the dialog warns).
pub fn prune_missing(roots: Vec<String>) -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::PruneMissing {
            roots: roots.into_iter().map(std::path::PathBuf::from).collect(),
        }),
    )
}

/// One album a destructive command addresses, by its two identity halves.
pub struct AlbumRefDto {
    pub name: String,
    pub artist: String,
}

/// Removes albums from the library (`Library::DeleteAlbums`, §8.3 "Remove from library").
///
/// The engine purges the album entries and their cached covers; the audio files are not touched.
/// The UI confirms first and cannot undo (a rescan adds the albums back).
pub fn delete_albums(albums: Vec<AlbumRefDto>) -> Result<(), BridgeError> {
    crate::api::engine::send_or_closed(
        &crate::api::engine::engine()?,
        Command::Library(library::Command::DeleteAlbums(
            albums
                .into_iter()
                .map(|album| (album.name, album.artist))
                .collect(),
        )),
    )
}

