//! Playlist import/export: M3U/M3U8 files and full collection ZIP archives.
//!
//! Port of `legacy/desktop-iced/src/controller/playlists.rs` (the I/O half). The collection edits
//! live in [`super::collections`]. Core's backup API replaced the legacy `IngestedZipImport`
//! in P2; the staged `prepare_backup_import`/`PreparedImport` pipeline is used here instead.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use azurose_core::{
    Album, BackupImportOptions, CollectionsData, CoverPaths, M3uImportResult,
    PlayStats, PlaylistData, PlaylistIoError, PreparedImport, SmartPlaylists, Track, claim_next_id,
    export_backup_zip_file, export_m3u8_file, export_playlist_zip_file, import_m3u_file,
    prepare_backup_import, read_backup_zip,
};
use tokio::sync::mpsc;

use super::collections::{clear_pending_and_sync_live_covers, spawn_covers_gc};
use crate::coordinator::Coordinator;
use crate::protocol::command::playlists::Command as PlaylistsCommand;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeCode, NoticeKind, NoticeParam, PlaylistExportTarget};

mod notice;

use notice::{format_m3u_import_notice, format_zip_import_notice};

pub(crate) enum PlaylistIoDone {
    M3u(Result<M3uImportResult, PlaylistIoError>),
    Zip {
        replace: bool,
        result: Result<Box<PreparedImport>, (String, Vec<PathBuf>)>,
    },
    Notice {
        kind: NoticeKind,
        text: String,
        code: Option<NoticeCode>,
        params: Vec<NoticeParam>,
    },
}

struct ImportPanicGuard {
    tx: Option<mpsc::UnboundedSender<PlaylistIoDone>>,
    zip_replace: Option<bool>,
}

impl ImportPanicGuard {
    fn m3u(tx: mpsc::UnboundedSender<PlaylistIoDone>) -> Self {
        Self {
            tx: Some(tx),
            zip_replace: None,
        }
    }

    fn zip(tx: mpsc::UnboundedSender<PlaylistIoDone>, replace: bool) -> Self {
        Self {
            tx: Some(tx),
            zip_replace: Some(replace),
        }
    }

    fn send(mut self, done: PlaylistIoDone) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(done);
        }
    }
}

impl Drop for ImportPanicGuard {
    fn drop(&mut self) {
        let Some(tx) = self.tx.take() else {
            return;
        };
        let err = PlaylistIoError::Io(std::io::Error::other("import task panicked unexpectedly"));
        let done = match self.zip_replace {
            Some(replace) => PlaylistIoDone::Zip {
                replace,
                result: Err((err.to_string(), Vec::new())),
            },
            None => PlaylistIoDone::M3u(Err(err)),
        };
        let _ = tx.send(done);
    }
}

fn resolve_m3u_export_from(
    albums: &[Album],
    collections: &CollectionsData,
    stats: &PlayStats,
    target: PlaylistExportTarget,
    now_ms: i64,
) -> Result<(String, Vec<Track>), &'static str> {
    match target {
        PlaylistExportTarget::Liked => {
            let map = azurose_core::build_track_map(albums);
            let tracks = collections
                .liked
                .iter()
                .filter_map(|id| map.get(id.as_str()).map(|t| (*t).clone()))
                .collect();
            Ok(("Favorites".to_owned(), tracks))
        }
        PlaylistExportTarget::Custom(id) => {
            let Some(p) = collections.playlists.iter().find(|p| p.id == id) else {
                return Err("playlist not found");
            };
            let map = azurose_core::build_track_map(albums);
            let tracks = p
                .track_ids
                .iter()
                .filter_map(|tid| map.get(tid.as_str()).map(|t| (*t).clone()))
                .collect();
            Ok((p.name.clone(), tracks))
        }
        PlaylistExportTarget::Smart(id) => {
            let Some(sp) = collections
                .smart
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .find(|s| s.id == id)
            else {
                return Err("smart playlist not found");
            };
            let liked_set: HashSet<&str> = collections.liked.iter().map(String::as_str).collect();
            let tracks = SmartPlaylists::evaluate(
                sp,
                albums
                    .iter()
                    .flat_map(|a| a.tracks.iter().map(move |t| (t, a))),
                |tid| stats.get(tid),
                |tid| liked_set.contains(tid),
                now_ms,
            );
            Ok((sp.name.clone(), tracks))
        }
    }
}

impl Coordinator {
    pub(crate) fn handle_playlists_command(&mut self, cmd: PlaylistsCommand) {
        match cmd {
            PlaylistsCommand::ExportPlaylistM3u8 { target, dest } => {
                self.start_export_m3u8(target, dest)
            }
            PlaylistsCommand::ExportPlaylistZip { playlist_id, dest } => {
                self.start_export_playlist_zip(playlist_id, dest)
            }
            PlaylistsCommand::ExportCollectionsZip { dest } => {
                self.start_export_collections_zip(dest)
            }
            PlaylistsCommand::ImportPlaylistM3u { path } => self.start_import_m3u(path),
            PlaylistsCommand::ImportCollectionsZip { path, replace } => {
                self.start_import_zip(path, replace)
            }
            PlaylistsCommand::CreatePlaylistFromLinkImport { name, track_ids } => {
                self.create_playlist_from_link_import(name, track_ids)
            }
        }
    }

    /// Creates the playlist a link-import preview matched (GAP-B4). An empty match creates
    /// nothing (the iced dialog could not commit one either); otherwise the shared
    /// create-with-tracks path validates the ids, persists and emits `Collections::Updated`.
    pub(crate) fn create_playlist_from_link_import(&mut self, name: String, track_ids: Vec<String>) {
        if track_ids.is_empty() {
            self.notice_coded(
                NoticeKind::Error,
                "Import empty · no tracks matched your library",
                Some(NoticeCode::ImportEmpty),
                Vec::new(),
            );
            return;
        }
        self.create_playlist_with_tracks(&name, track_ids);
    }

    pub(crate) async fn handle_playlist_io_msg(&mut self, msg: Option<PlaylistIoDone>) {
        let Some(done) = msg else {
            self.playlists.io_rx = None;
            return;
        };
        self.handle_playlist_io_done(done).await;
    }

    pub(crate) fn start_export_m3u8(&self, target: PlaylistExportTarget, dest: PathBuf) {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let (name, tracks) = match resolve_m3u_export_from(
            &self.albums,
            &self.collections,
            &self.stats,
            target,
            now_ms,
        ) {
            Ok(v) => v,
            Err(reason) => {
                self.notice_coded(
                    NoticeKind::Error,
                    format!("Export failed · {reason}"),
                    Some(NoticeCode::ExportFailed),
                    vec![NoticeParam::new("error", reason)],
                );
                return;
            }
        };
        let tx = self.playlists.io_tx.clone();
        let count = tracks.len();
        tokio::task::spawn_blocking(move || {
            let (kind, text, code, params) = match export_m3u8_file(&dest, &name, &tracks) {
                Ok(()) => (
                    NoticeKind::Success,
                    format!("Exported M3U8 · {name} ({count} tracks)"),
                    Some(NoticeCode::PlaylistExported),
                    vec![
                        NoticeParam::new("name", name.clone()),
                        NoticeParam::new("count", count.to_string()),
                    ],
                ),
                Err(err) => (
                    NoticeKind::Error,
                    format!("Export failed · {err}"),
                    Some(NoticeCode::ExportFailed),
                    vec![NoticeParam::new("error", err.to_string())],
                ),
            };
            let _ = tx.send(PlaylistIoDone::Notice {
                kind,
                text,
                code,
                params,
            });
        });
    }

    pub(crate) fn start_export_playlist_zip(&self, playlist_id: i64, dest: PathBuf) {
        let Some(playlist) = self
            .collections
            .playlists
            .iter()
            .find(|p| p.id == playlist_id)
            .cloned()
        else {
            self.notice_coded(
                NoticeKind::Error,
                "Export failed · playlist not found".to_owned(),
                Some(NoticeCode::ExportFailed),
                vec![NoticeParam::new("error", "playlist not found")],
            );
            return;
        };
        let tx = self.playlists.io_tx.clone();
        let name = playlist.name.clone();
        let track_count = playlist.track_ids.len();
        tokio::task::spawn_blocking(move || {
            let (kind, text, code, params) = match export_playlist_zip_file(&dest, &playlist) {
                Ok(covers) => (
                    NoticeKind::Success,
                    format!("Exported ZIP · {name} ({track_count} tracks, {covers} covers)"),
                    Some(NoticeCode::PlaylistExported),
                    vec![
                        NoticeParam::new("name", name.clone()),
                        NoticeParam::new("count", track_count.to_string()),
                        NoticeParam::new("covers", covers.to_string()),
                    ],
                ),
                Err(err) => (
                    NoticeKind::Error,
                    format!("Export failed · {err}"),
                    Some(NoticeCode::ExportFailed),
                    vec![NoticeParam::new("error", err.to_string())],
                ),
            };
            let _ = tx.send(PlaylistIoDone::Notice {
                kind,
                text,
                code,
                params,
            });
        });
    }

    pub(crate) fn start_export_collections_zip(&self, dest: PathBuf) {
        let collections = self.collections.clone();
        let stats = self.stats.clone();
        let settings = self.settings.clone();
        let listens = std::sync::Arc::clone(&self.listens.store);
        let pl_count = collections.playlists.len();
        let liked_count = collections.liked.len();
        let tx = self.playlists.io_tx.clone();
        tokio::task::spawn_blocking(move || {
            let (kind, text, code, params) = match export_backup_zip_file(
                &dest,
                &collections,
                &stats,
                &settings,
                &listens,
            ) {
                Ok(covers) => (
                    NoticeKind::Success,
                    format!(
                        "Backup exported · {pl_count} playlists, {liked_count} favorites, {covers} covers"
                    ),
                    Some(NoticeCode::BackupExported),
                    vec![
                        NoticeParam::new("playlists", pl_count.to_string()),
                        NoticeParam::new("liked", liked_count.to_string()),
                        NoticeParam::new("covers", covers.to_string()),
                    ],
                ),
                Err(err) => (
                    NoticeKind::Error,
                    format!("Export failed · {err}"),
                    Some(NoticeCode::ExportFailed),
                    vec![NoticeParam::new("error", err.to_string())],
                ),
            };
            let _ = tx.send(PlaylistIoDone::Notice {
                kind,
                text,
                code,
                params,
            });
        });
    }

    pub(crate) fn start_import_m3u(&mut self, path: PathBuf) {
        if self.playlists.import_in_flight {
            self.notice_coded(
                NoticeKind::Info,
                "Import in progress · wait for the current import",
                Some(NoticeCode::ImportInProgress),
                Vec::new(),
            );
            return;
        }
        self.playlists.import_in_flight = true;
        let albums = std::sync::Arc::clone(&self.albums);
        let source_roots = self.settings.library_folders.clone();
        let guard = ImportPanicGuard::m3u(self.playlists.io_tx.clone());
        tokio::task::spawn_blocking(move || {
            let res = import_m3u_file(&path, &albums, &source_roots);
            guard.send(PlaylistIoDone::M3u(res));
        });
    }

    pub(crate) fn start_import_zip(&mut self, path: PathBuf, replace: bool) {
        if self.playlists.import_in_flight {
            self.notice_coded(
                NoticeKind::Info,
                "Import in progress · wait for the current import",
                Some(NoticeCode::ImportInProgress),
                Vec::new(),
            );
            return;
        }
        self.playlists.import_in_flight = true;
        let albums = std::sync::Arc::clone(&self.albums);
        let live_covers = std::sync::Arc::clone(&self.playlists.live_covers);
        let pending_covers = std::sync::Arc::clone(&self.playlists.pending_import_covers);
        let guard = ImportPanicGuard::zip(self.playlists.io_tx.clone(), replace);
        tokio::task::spawn_blocking(move || {
            let res = (|| -> Result<Box<PreparedImport>, (String, Vec<PathBuf>)> {
                let file = std::fs::File::open(&path)
                    .map_err(|e| (PlaylistIoError::Io(e).to_string(), Vec::new()))?;
                let bundle = read_backup_zip(file).map_err(|e| (e.to_string(), Vec::new()))?;
                let mut prepared = prepare_backup_import(
                    bundle,
                    &albums,
                    &BackupImportOptions {
                        replace,
                        source_root_override: None,
                    },
                )
                .map_err(|e| (e.to_string(), Vec::new()))?;
                if let Err(e) = prepared.write_covers(Some(&live_covers), Some(&pending_covers)) {
                    return Err((
                        e.to_string(),
                        prepared.pinned_paths().iter().cloned().collect(),
                    ));
                }
                Ok(Box::new(prepared))
            })();
            guard.send(PlaylistIoDone::Zip {
                replace,
                result: res,
            });
        });
    }

    pub(crate) async fn handle_playlist_io_done(&mut self, done: PlaylistIoDone) {
        match done {
            PlaylistIoDone::Notice {
                kind,
                text,
                code,
                params,
            } => {
                self.notice_coded(kind, text, code, params);
            }
            PlaylistIoDone::M3u(result) => {
                self.playlists.import_in_flight = false;
                match result {
                    Ok(res) => {
                        let mut used_ids: HashSet<i64> =
                            self.collections.playlists.iter().map(|p| p.id).collect();
                        let wanted = used_ids
                            .iter()
                            .copied()
                            .max()
                            .unwrap_or(0)
                            .saturating_add(1);
                        let id = claim_next_id(&mut used_ids, wanted);
                        Arc::make_mut(&mut self.collections)
                            .playlists
                            .push(PlaylistData {
                                id,
                                name: res.name.clone(),
                                cover_art: None,
                                track_ids: res.track_ids.clone(),
                                extra: Default::default(),
                            });
                        self.persist_collections();
                        let (kind, text, code, params) = format_m3u_import_notice(&res);
                        self.notice_coded(kind, text, Some(code), params);
                    }
                    Err(err) => {
                        let kind = if matches!(
                            err,
                            PlaylistIoError::EmptyPlaylist
                                | PlaylistIoError::NoMatchingTracks { .. }
                        ) {
                            NoticeKind::Warn
                        } else {
                            NoticeKind::Error
                        };
                        self.notice_coded(
                            kind,
                            format!("Import failed · {err}"),
                            Some(NoticeCode::ImportFailed),
                            vec![NoticeParam::new("error", err.to_string())],
                        );
                    }
                }
            }
            PlaylistIoDone::Zip {
                replace,
                result: Ok(mut prepared),
            } => {
                let _ = replace;
                self.playlists.import_in_flight = false;
                let collections_imported = prepared.has_collections();
                let stats_present = prepared.has_stats();
                if collections_imported {
                    // The restore replaces collections outside `persist_collections`; a playlist
                    // undo from before it no longer describes the live lists.
                    self.drop_playlist_undo();
                }
                let old_covers =
                    prepared.apply_collections(Arc::make_mut(&mut self.collections));
                let stats_changed = prepared.apply_stats(Arc::make_mut(&mut self.stats));
                let settings_changed = prepared.apply_settings(&mut self.settings);
                let pinned: Vec<PathBuf> = prepared.pinned_paths().iter().cloned().collect();
                let report = prepared.report(&self.collections, &self.stats);
                if settings_changed {
                    self.save_settings_async();
                    self.emit(EventKind::Settings(event::settings::Event::Saved(
                        Box::new(self.settings.clone()),
                    )));
                }
                if collections_imported {
                    self.ensure_smart_playlists();
                    clear_pending_and_sync_live_covers(
                        &self.collections,
                        &self.playlists.live_covers,
                        &self.playlists.pending_import_covers,
                        &self.playlists.undo_covers,
                    );
                    let data = Arc::clone(&self.collections);
                    self.emit(EventKind::Collections(event::collections::Event::Updated));
                    let _ = self
                        .persist_tx
                        .send(crate::persist::PersistMsg::Collections(data));
                } else {
                    clear_pending_and_sync_live_covers(
                        &self.collections,
                        &self.playlists.live_covers,
                        &self.playlists.pending_import_covers,
                        &self.playlists.undo_covers,
                    );
                }
                if stats_changed || stats_present {
                    let data = Arc::clone(&self.stats);
                    self.emit(EventKind::Collections(
                        event::collections::Event::StatsUpdated,
                    ));
                    let _ = self
                        .persist_tx
                        .send(crate::persist::PersistMsg::Stats(data));
                }
                if !pinned.is_empty() {
                    self.emit(EventKind::Library(
                        event::library::Event::CoversInvalidated(pinned),
                    ));
                }
                if !old_covers.is_empty() {
                    self.flush_persist().await;
                    spawn_covers_gc(
                        old_covers,
                        std::sync::Arc::clone(&self.playlists.live_covers),
                    );
                }
                let (kind, text, code, params) = format_zip_import_notice(&report);
                self.notice_coded(kind, text, Some(code), params);
            }
            PlaylistIoDone::Zip {
                result: Err((err, written_paths)),
                ..
            } => {
                self.playlists.import_in_flight = false;
                clear_pending_and_sync_live_covers(
                    &self.collections,
                    &self.playlists.live_covers,
                    &self.playlists.pending_import_covers,
                    &self.playlists.undo_covers,
                );
                if !written_paths.is_empty() {
                    let urls: Vec<String> = written_paths
                        .iter()
                        .map(|p| CoverPaths::to_file_url(p))
                        .collect();
                    self.flush_persist().await;
                    spawn_covers_gc(urls, std::sync::Arc::clone(&self.playlists.live_covers));
                }
                self.notice_coded(
                    NoticeKind::Error,
                    format!("Import failed · {err}"),
                    Some(NoticeCode::ImportFailed),
                    vec![NoticeParam::new("error", err.to_string())],
                );
            }
        }
    }

    /// Resets state when the coordinator shuts down with a playlist import in flight.
    pub(crate) fn shutdown_playlists(&mut self) {
        self.playlists.io_rx = None;
        self.playlists.import_in_flight = false;
    }
}

#[cfg(test)]
mod tests;
