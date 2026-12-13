//! Custom playlists, smart playlists and the liked list (the collections payload).
//!
//! Collections are one bounded, small payload (unlike the library), so the whole collection set
//! crosses in one query instead of pages. Unknown JSON keys are deliberately not exposed: the UI
//! reads collections but never writes them back wholesale, so a save cannot drop a newer build's
//! data.

use azurose_engine::protocol::command::{collections, Command};

use crate::api::engine::{engine, send_or_closed, BridgeError};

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
