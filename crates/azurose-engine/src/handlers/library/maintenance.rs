//! Album ordering/purge and the post-scan id remap.
//!
//! Split from [`super::library`] to keep files under the 600-line rule.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use azurose_core::scanner::PrunePolicy;
use azurose_core::{LibraryStore, ScanResult, with_album_track_order};

use super::{ScanJob, ScanKind};
use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeCode, NoticeKind, NoticeParam};

impl Coordinator {
    pub(crate) async fn set_album_order(
        &mut self,
        name: String,
        artist: String,
        track_ids: Vec<String>,
    ) {
        if self.is_scan_or_rg_busy() {
            let msg = if self.replaygain.cancel.is_some() {
                "ReplayGain in progress · reorder again when it finishes"
            } else {
                "Scan in progress · reorder again when it finishes"
            };
            self.notice(NoticeKind::Warn, msg);
            self.emit_library_changed();
            return;
        }
        let (n, a, ids) = (name.clone(), artist.clone(), track_ids.clone());
        let res =
            tokio::task::spawn_blocking(move || LibraryStore::set_album_track_order(&n, &a, &ids))
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
        match res {
            Ok(true) => {
                let updated = Arc::from(with_album_track_order(
                    &self.albums,
                    &name,
                    &artist,
                    &track_ids,
                ));
                self.set_albums(updated);
                self.emit_library_changed();
            }
            Ok(false) => {
                // Revert the optimistic UI reorder when the target album wasn't found.
                self.emit_library_changed();
            }
            Err(err) => {
                self.notice(NoticeKind::Error, format!("Reorder failed · {err}"));
                self.emit_library_changed();
            }
        }
    }

    pub(crate) async fn delete_albums(&mut self, targets: Vec<(String, String)>) {
        if targets.is_empty() {
            self.emit(EventKind::Library(
                event::library::Event::AlbumsDeleteFinished,
            ));
            return;
        }
        if self.is_scan_or_rg_busy() {
            let msg = if self.replaygain.cancel.is_some() {
                "ReplayGain in progress · delete again when it finishes"
            } else {
                "Scan in progress · delete again when it finishes"
            };
            self.notice(NoticeKind::Warn, msg);
            self.emit(EventKind::Library(
                event::library::Event::AlbumsDeleteFinished,
            ));
            return;
        }
        let target_set: HashSet<(&str, &str)> = targets
            .iter()
            .map(|(n, a)| (n.as_str(), a.as_str()))
            .collect();
        let del_ids: HashSet<String> = self
            .albums
            .iter()
            .filter(|a| target_set.contains(&(a.name.as_str(), a.artist.as_str())))
            .flat_map(|a| a.tracks.iter().map(|t| t.id.clone()))
            .collect();

        self.flush_persist().await;
        let extra_pinned = self
            .playlists
            .live_covers
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let targets_owned = targets.clone();
        let res = tokio::task::spawn_blocking(move || {
            LibraryStore::delete_albums(&targets_owned, &extra_pinned)
        })
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r.map_err(|e| e.to_string()));
        if let Err(err) = res {
            self.notice(NoticeKind::Error, format!("Purge failed · {err}"));
            self.emit(EventKind::Library(
                event::library::Event::AlbumsDeleteFinished,
            ));
            return;
        }

        let (q_changed, cur_removed) = self.queue.remove_tracks_by_id(&del_ids);
        // A snapshot that holds a purged track must not be restored; a slot that does not hold
        // any of them stays usable.
        self.drop_undo_for_removed_ids(&del_ids);
        if cur_removed {
            self.crossfade
                .cancel(&mut *self.backend, self.shared_vol, self.shared_muted);
            self.emit_queue();
            self.save_queue_async();
            self.stop_to_idle().await;
        } else if q_changed {
            self.cancel_crossfade_if_target_missing();
            self.emit_queue();
            self.save_queue_async();
            self.sync_mpv_next();
            self.sync_mpris();
        }

        // The queue was reconciled above; skip the duplicate full-track scan inside reload.
        self.reload_library(false).await;
        self.emit(EventKind::Library(
            event::library::Event::AlbumsDeleteFinished,
        ));
        let msg = if targets.len() == 1 {
            format!("Data purged · {}", targets[0].0)
        } else {
            format!("Data purged · {} albums", targets.len())
        };
        self.notice(NoticeKind::Info, msg);
    }

    pub(super) fn report_scan(&self, job: &ScanJob, r: &ScanResult) {
        match job.kind {
            ScanKind::Startup => {
                if r.changed() {
                    self.notice_coded(
                        NoticeKind::Success,
                        format!("Library synced · {}", super::scan::scan_summary(r)),
                        Some(NoticeCode::ScanFinished),
                        vec![NoticeParam::new(
                            "summary",
                            super::scan::scan_summary(r),
                        )],
                    );
                }
                if r.missing_tracks > 0 {
                    self.notice_coded(
                        NoticeKind::Warn,
                        format!(
                            "Missing files · {} track(s) in an offline folder — press F5 to remove",
                            r.missing_tracks
                        ),
                        Some(NoticeCode::MissingTracks),
                        vec![NoticeParam::new("count", r.missing_tracks.to_string())],
                    );
                }
            }
            ScanKind::Manual => {
                // What a PruneMissing confirmation would still remove. Desktop keeps its
                // rule (safe-missing count). On a feed host the Safe scan already pruned
                // the safe-missing tracks; what is left are the suspect ones (ejected
                // card, revoked permission, empty configured folder), so those are the
                // count — otherwise an ejected card's tracks could never be removed.
                let feed_host = self.external_feed_expected();
                let prompt_count = if feed_host {
                    r.suspect_tracks
                } else {
                    r.missing_tracks
                };
                if r.changed() {
                    self.notice_coded(
                        NoticeKind::Success,
                        format!("Scan complete · {}", super::scan::scan_summary(r)),
                        Some(NoticeCode::ScanFinished),
                        vec![NoticeParam::new(
                            "summary",
                            super::scan::scan_summary(r),
                        )],
                    );
                } else if prompt_count == 0 && r.missing_tracks == 0 && !r.cancelled {
                    self.notice_coded(
                        NoticeKind::Info,
                        "Scan complete · no changes",
                        Some(NoticeCode::ScanFinished),
                        vec![NoticeParam::new("summary", "no changes")],
                    );
                }
                if job.prune != PrunePolicy::ForceAll && prompt_count > 0 {
                    // On a feed host the scan roots are often just the configured folders
                    // (or empty) — the decisive evidence came from the feed's volume roots,
                    // so carry those too, or the confirmation would scan nothing. The
                    // PruneMissing scan never walks them with the folder walker (see
                    // `start_scan_paths`): the feed decides them.
                    let mut roots = job.roots.clone();
                    if let Some(feed) = &self.library.external_feed {
                        for volume in feed.volume_roots() {
                            let path = PathBuf::from(&volume.root);
                            if !roots.contains(&path) {
                                roots.push(path);
                            }
                        }
                    }
                    self.emit(EventKind::Library(event::library::Event::MissingTracks {
                        count: prompt_count,
                        roots,
                    }));
                }
            }
            ScanKind::Watch => {
                if r.changed() {
                    self.notice_coded(
                        NoticeKind::Success,
                        format!("Library updated · {}", super::scan::scan_summary(r)),
                        Some(NoticeCode::ScanFinished),
                        vec![NoticeParam::new(
                            "summary",
                            super::scan::scan_summary(r),
                        )],
                    );
                }
            }
            ScanKind::CoverResync => {
                self.notice_coded(
                    NoticeKind::Success,
                    format!("Covers resynced · {} album(s)", r.covers),
                    Some(NoticeCode::ScanFinished),
                    vec![NoticeParam::new("covers", r.covers.to_string())],
                );
            }
        }
    }

    /// Rewrites foreign/case-different ids in collections and stats after a scan (WP2.7 remap).
    /// Core exposes the ready functions; listens are remapped by the listens handler when its
    /// store is replaced (the store is append-only, so there is no in-place mutation here).
    pub(super) async fn remap_stored_ids_after_scan(&mut self) {
        use azurose_core::playlist_io::TrackPathMapper;
        use azurose_core::{
            remap_stored_collections, remap_stored_stats, saved_backup_source_roots,
        };

        let roots = saved_backup_source_roots(&self.settings);
        let albums = Arc::clone(&self.albums);
        let collections = (*self.collections).clone();
        let stats = (*self.stats).clone();
        let remapped = tokio::task::spawn_blocking(move || {
            let mapper = TrackPathMapper::from_albums(&albums, &roots);
            let mut collections = collections;
            let mut stats = stats;
            let c = remap_stored_collections(&mut collections, &mapper);
            let s = remap_stored_stats(&mut stats, &mapper);
            (collections, stats, c, s)
        })
        .await;
        if let Ok((collections, stats, c, s)) = remapped {
            if c > 0 {
                self.collections = Arc::new(collections);
                self.persist_collections();
            }
            if s > 0 {
                self.stats = Arc::new(stats);
                let data = Arc::clone(&self.stats);
                self.emit(EventKind::Collections(
                    event::collections::Event::StatsUpdated,
                ));
                let _ = self
                    .persist_tx
                    .send(crate::persist::PersistMsg::Stats(data));
            }
        }
    }
}
