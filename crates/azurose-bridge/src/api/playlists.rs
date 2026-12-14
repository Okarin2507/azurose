//! Custom playlists, smart playlists and the liked list (the collections payload).
//!
//! Collections are one bounded, small payload (unlike the library), so the whole collection set
//! crosses in one query instead of pages. Unknown JSON keys are deliberately not exposed: the UI
//! reads collections but never writes them back wholesale, so a save cannot drop a newer build's
//! data.

use azurose_engine::protocol::command::{collections, playlists as playlists_command, Command};
use azurose_engine::protocol::types::PlaylistExportTarget;
use flutter_rust_bridge::frb;

use crate::api::engine::{BridgeError, BridgeErrorCode, engine, send_or_closed};

pub use azurose_core::ZipArchiveSummary;
pub use azurose_engine::protocol::query::{
    LinkImportSource, MatchedRemoteTrack, RemotePlaylistPreview, UnmatchedRemoteTrack,
};

/// Which playlist a bridge export call writes (a fieldless mirror of the engine's
/// `PlaylistExportTarget`, which the bridge API cannot expose directly because FRB would
/// require `freezed` for a variant with fields).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistExportKind {
    Liked,
    Custom,
    Smart,
}

/// All custom playlists, smart playlists and the liked list, plus the generation.
pub async fn collections() -> Result<CollectionsSnapshotDto, BridgeError> {
    let snapshot = engine()?.collections().await?;
    Ok(CollectionsSnapshotDto {
        generation: snapshot.generation,
        data: CollectionsDataDto {
            liked: snapshot.data.liked,
            playlists: snapshot
                .data
                .playlists
                .into_iter()
                .map(|playlist| PlaylistDataDto {
                    id: playlist.id,
                    name: playlist.name,
                    cover_art: playlist.cover_art,
                    track_ids: playlist.track_ids,
                })
                .collect(),
            smart: snapshot.data.smart.map(|smart| {
                smart
                    .into_iter()
                    .map(|playlist| SmartPlaylistDataDto {
                        id: playlist.id,
                        name: playlist.name,
                        match_all: playlist.match_all,
                        rules: playlist
                            .rules
                            .into_iter()
                            .map(|rule| SmartRuleDto {
                                field: rule.field,
                                op: rule.op,
                                value: rule.value,
                            })
                            .collect(),
                        sort: playlist.sort,
                        limit: playlist.limit,
                    })
                    .collect()
            }),
            imported_from: snapshot.data.imported_from,
        },
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollectionsSnapshotDto {
    pub generation: u64,
    pub data: CollectionsDataDto,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollectionsDataDto {
    pub liked: Vec<String>,
    pub playlists: Vec<PlaylistDataDto>,
    /// `None` when the file predates smart playlists.
    pub smart: Option<Vec<SmartPlaylistDataDto>>,
    pub imported_from: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistDataDto {
    pub id: i64,
    pub name: String,
    pub cover_art: Option<String>,
    pub track_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmartPlaylistDataDto {
    pub id: i64,
    pub name: String,
    pub match_all: bool,
    pub rules: Vec<SmartRuleDto>,
    pub sort: String,
    pub limit: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmartRuleDto {
    pub field: String,
    pub op: String,
    pub value: String,
}



/// Inspects a backup / single-playlist ZIP before importing it (GAP-B5, UX-D14).
///
/// Reads and validates the archive metadata on a blocking thread and returns the summary the
/// import dialog follows: a single-playlist export imports with no choice, a full backup
/// offers Merge/Replace. Pure file work: no engine state is touched, so it also works before
/// `init` completes.
pub async fn inspect_backup_zip(path: String) -> Result<ZipArchiveSummary, BridgeError> {
    let result = tokio::task::spawn_blocking(move || {
        azurose_core::inspect_backup_zip_file(std::path::Path::new(&path))
    })
    .await
    .map_err(|err| {
        BridgeError::new(
            BridgeErrorCode::Internal,
            format!("backup inspection task failed: {err}"),
        )
    })?;
    result.map_err(|err| BridgeError::invalid(err.to_string()))
}

/// Fetches one public Spotify / YouTube Music playlist link and matches its tracks against the
/// local library (GAP-B4): the structured preview (name, matched and unmatched items) the import
/// dialog shows before creating anything. The URL is validated before any network work.
pub async fn preview_playlist_link_import(url: String) -> Result<RemotePlaylistPreview, BridgeError> {
    Ok(engine()?.preview_playlist_link_import(url).await?)
}

/// Creates the playlist a link-import preview matched (GAP-B4). The engine validates the ids
/// and emits `Collections::Updated` like every collections edit.
pub fn create_playlist_from_link_import(
    name: String,
    track_ids: Vec<String>,
) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Playlists(playlists_command::Command::CreatePlaylistFromLinkImport {
            name,
            track_ids,
        }),
    )
}

/// Creates a custom playlist from track ids already in the app's hands (WP5.4
/// "Save queue as playlist"). The engine validates and dedupes the ids and
/// emits `Collections::Updated` like every collections edit.
pub fn create_playlist_with_tracks(
    name: String,
    track_ids: Vec<String>,
) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Collections(collections::Command::CreatePlaylistWithTracks {
            name,
            track_ids,
        }),
    )
}

/// Deletes one custom playlist; the engine opens a GAP-E4 undo slot.
pub fn delete_playlist(id: i64) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Collections(collections::Command::DeletePlaylist(id)),
    )
}

/// Deletes one smart playlist; the engine opens the same undo slot.
pub fn delete_smart_playlist(id: i64) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Collections(collections::Command::DeleteSmartPlaylist(id)),
    )
}

/// Adds the given tracks to one playlist (`Collections::AddTracksToPlaylist`), the O3
/// add-to-playlist picker's multi-track path.
pub fn add_tracks_to_playlist(
    playlist_id: i64,
    track_ids: Vec<String>,
) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Collections(collections::Command::AddTracksToPlaylist {
            playlist_id,
            track_ids,
        }),
    )
}

/// Toggles the given tracks in one playlist (the O3 picker's single-track path): tracks already
/// in it are removed, the rest are added.
pub fn toggle_playlist_tracks(
    playlist_id: i64,
    track_ids: Vec<String>,
) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Collections(collections::Command::TogglePlaylistTracks {
            playlist_id,
            track_ids,
        }),
    )
}

/// Removes one track from one playlist (`Collections::RemoveTrackFromPlaylist`).
pub fn remove_track_from_playlist(
    playlist_id: i64,
    track_id: String,
) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Collections(collections::Command::RemoveTrackFromPlaylist {
            playlist_id,
            track_id,
        }),
    )
}

/// Reorders one custom playlist (`Collections::SetPlaylistOrder`): `track_ids` is the list as
/// shown after the drag, and the engine keeps every id the new order omitted.
pub fn set_playlist_order(playlist_id: i64, track_ids: Vec<String>) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Collections(collections::Command::SetPlaylistOrder {
            playlist_id,
            track_ids,
        }),
    )
}

/// Reorders Favorites (`Collections::SetLikedOrder`): `track_ids` is the list as shown.
pub fn set_liked_order(track_ids: Vec<String>) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Collections(collections::Command::SetLikedOrder(track_ids)),
    )
}

/// Sets a custom playlist's cover from a local image (`Collections::SetPlaylistCover`).
pub fn set_playlist_cover(playlist_id: i64, image_path: String) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Collections(collections::Command::SetPlaylistCover {
            playlist_id,
            image_path: image_path.into(),
        }),
    )
}

/// Removes a custom playlist's cover (`Collections::RemovePlaylistCover`).
pub fn remove_playlist_cover(playlist_id: i64) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Collections(collections::Command::RemovePlaylistCover(playlist_id)),
    )
}

/// Exports one playlist (Favorites, custom or smart) as an M3U8 file (`Playlists::ExportPlaylistM3u8`).
///
/// [playlist_id] is ignored for [`PlaylistExportKind::Liked`].
pub fn export_playlist_m3u8(
    kind: PlaylistExportKind,
    playlist_id: i64,
    dest: String,
) -> Result<(), BridgeError> {
    let target = match kind {
        PlaylistExportKind::Liked => PlaylistExportTarget::Liked,
        PlaylistExportKind::Custom => PlaylistExportTarget::Custom(playlist_id),
        PlaylistExportKind::Smart => PlaylistExportTarget::Smart(playlist_id),
    };
    send_or_closed(
        &engine()?,
        Command::Playlists(playlists_command::Command::ExportPlaylistM3u8 {
            target,
            dest: dest.into(),
        }),
    )
}

/// Exports one custom playlist as a ZIP (`Playlists::ExportPlaylistZip`).
pub fn export_playlist_zip(playlist_id: i64, dest: String) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Playlists(playlists_command::Command::ExportPlaylistZip {
            playlist_id,
            dest: dest.into(),
        }),
    )
}

/// Toggles the given tracks in Favorites (`Collections::ToggleLikeTracks`), the full player's
/// heart and the catalogue's "Add to favorites".
pub fn toggle_like_tracks(track_ids: Vec<String>) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Collections(collections::Command::ToggleLikeTracks(track_ids)),
    )
}

/// Creates a custom playlist (`Collections::CreatePlaylist`, the S5 "New playlist" action).
pub fn create_playlist(name: String) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Collections(collections::Command::CreatePlaylist(name)),
    )
}

/// Renames a custom playlist (`Collections::RenamePlaylist`).
pub fn rename_playlist(id: i64, name: String) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Collections(collections::Command::RenamePlaylist { id, name }),
    )
}

/// Saves a smart playlist (O7/S7): id 0 creates, an existing id updates in place
/// (`Collections::SaveSmartPlaylist`).
pub fn save_smart_playlist(playlist: SmartPlaylistDataDto) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Collections(collections::Command::SaveSmartPlaylist(
            azurose_core::SmartPlaylistData {
                id: playlist.id,
                name: playlist.name,
                match_all: playlist.match_all,
                rules: playlist
                    .rules
                    .into_iter()
                    .map(|rule| azurose_core::SmartRule {
                        field: rule.field,
                        op: rule.op,
                        value: rule.value,
                    })
                    .collect(),
                sort: playlist.sort,
                limit: playlist.limit,
                extra: serde_json::Map::new(),
            },
        )),
    )
}

/// Writes a full backup ZIP (playlists, favorites, stats, settings and listens) to `dest`
/// (`Playlists::ExportCollectionsZip`, the settings screen's backup action).
pub fn export_collections_zip(dest: String) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Playlists(playlists_command::Command::ExportCollectionsZip {
            dest: dest.into(),
        }),
    )
}

/// Imports a backup ZIP (`Playlists::ImportCollectionsZip`).
///
/// `replace` false merges what is missing; true replaces every collection and the UI must
/// confirm first (UX_SPEC §6.2 group 9). Until the ZIP kind is inspectable from Dart
/// (GAP-B5), the settings screen merges every ZIP and never offers replace.
pub fn import_collections_zip(path: String, replace: bool) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Playlists(playlists_command::Command::ImportCollectionsZip {
            path: path.into(),
            replace,
        }),
    )
}

/// Imports one M3U/M3U8 playlist file (`Playlists::ImportPlaylistM3u`).
pub fn import_playlist_m3u(path: String) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::Playlists(playlists_command::Command::ImportPlaylistM3u {
            path: path.into(),
        }),
    )
}

// ---------------------------------------------------------------------------------------------
// Mirrored engine / core types
// ---------------------------------------------------------------------------------------------

#[frb(mirror(LinkImportSource))]
pub enum _LinkImportSource {
    Spotify,
    YouTubeMusic,
}

#[frb(mirror(MatchedRemoteTrack))]
pub struct _MatchedRemoteTrack {
    pub remote_title: String,
    pub remote_artist: String,
    /// `Track.id` of the local match: what the create command stores.
    pub local_track_id: String,
    pub local_title: String,
    pub local_artist: String,
}

#[frb(mirror(UnmatchedRemoteTrack))]
pub struct _UnmatchedRemoteTrack {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_s: Option<f64>,
}

#[frb(mirror(RemotePlaylistPreview))]
pub struct _RemotePlaylistPreview {
    pub source: LinkImportSource,
    /// The remote playlist's own name (the create dialog's default).
    pub name: String,
    pub matched: Vec<MatchedRemoteTrack>,
    pub unmatched: Vec<UnmatchedRemoteTrack>,
}

#[frb(mirror(ZipArchiveSummary))]
pub struct _ZipArchiveSummary {
    pub playlists: usize,
    pub liked: usize,
    pub smart: usize,
    pub stats_tracks: usize,
    pub listen_files: usize,
    pub has_collections: bool,
    pub has_stats: bool,
    pub has_settings: bool,
    pub is_single_playlist_export: bool,
}
