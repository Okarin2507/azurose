//! Playlist deletion (WP5.16d split): both delete paths arm the GAP-E4 undo slot and emit the
//! coded `PlaylistDeleted` notice.

use std::sync::Arc;

use crate::coordinator::Coordinator;
use crate::protocol::types::{NoticeCode, NoticeKind, NoticeParam, UndoKind};
use crate::undo::UndoAction;

impl Coordinator {
    pub(crate) async fn delete_playlist(&mut self, id: i64) {
        let existing = self
            .collections
            .playlists
            .iter()
            .enumerate()
            .find(|(_, playlist)| playlist.id == id)
            .map(|(index, playlist)| (index, playlist.clone()));
        let Some((index, data)) = existing else {
            return;
        };
        Arc::make_mut(&mut self.collections)
            .playlists
            .retain(|playlist| playlist.id != id);
        self.persist_collections();
        // The cover is collected only when the undo slot goes away without an undo: restoring the
        // playlist needs the file (UX_SPEC §10.4, GAP-E4).
        let cover_gc = data.cover_art.clone();
        let deleted_name = data.name.clone();
        self.arm_undo(
            UndoKind::DeletePlaylist,
            UndoAction::Playlist {
                data,
                index,
                cover_gc,
            },
        )
        .await;
        self.notice_coded(
            NoticeKind::Success,
            format!("Deleted · {deleted_name}"),
            Some(NoticeCode::PlaylistDeleted),
            vec![
                NoticeParam::new("name", deleted_name),
                NoticeParam::new("id", id.to_string()),
            ],
        );
    }

    pub(crate) async fn delete_smart_playlist(&mut self, id: i64) {
        let existing = self.collections.smart.as_ref().and_then(|list| {
            list.iter()
                .enumerate()
                .find(|(_, playlist)| playlist.id == id)
                .map(|(index, playlist)| (index, playlist.clone()))
        });
        let Some((index, data)) = existing else {
            return;
        };
        if let Some(list) = &mut Arc::make_mut(&mut self.collections).smart {
            list.retain(|x| x.id != id);
        }
        self.persist_collections();
        let deleted_name = data.name.clone();
        self.arm_undo(
            UndoKind::DeletePlaylist,
            UndoAction::SmartPlaylist { data, index },
        )
        .await;
        self.notice_coded(
            NoticeKind::Success,
            format!("Deleted · {deleted_name}"),
            Some(NoticeCode::PlaylistDeleted),
            vec![
                NoticeParam::new("name", deleted_name),
                NoticeParam::new("id", id.to_string()),
            ],
        );
    }

}
