//! Listening-history imports/exports and the merged-store handoff.
//!
//! Split from [`super::listens`] to keep files under the 600-line rule.

use std::collections::HashMap;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use azurose_core::listens::import::{self, ParsedFile};
use azurose_core::listens::{Listen, ListenSource, ListenStore, MergeReport, norm_key};
use azurose_online::{LocalTrackRef, RemoteTrack, match_remote_tracks_many};

use super::ListenMsg;
use crate::coordinator::Coordinator;
use crate::listen_writer::ListenWriterMsg;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{ImportFileReport, NoticeCode, NoticeKind, NoticeParam};

pub(crate) struct ListenImportDone {
    pub(crate) files: Vec<ImportFileReport>,
    /// The snapshot with the import merged in (built off the coordinator).
    pub(crate) merged: ListenStore,
    pub(crate) report: MergeReport,
    pub(crate) matched: usize,
    /// `ListenState::epoch` when the import started; a clear since then discards it.
    pub(crate) epoch: u64,
}

fn parse_files(paths: &[PathBuf]) -> (Vec<ImportFileReport>, Vec<Listen>) {
    let mut files = Vec::new();
    let mut all = Vec::new();
    for path in paths {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        match import::parse_path(path) {
            Ok(ParsedFile {
                format,
                listens,
                skipped,
            }) => {
                files.push(ImportFileReport {
                    name,
                    format: Some(format.label().to_owned()),
                    listens: listens.len(),
                    skipped,
                    error: None,
                });
                all.extend(listens);
            }
            Err(e) => files.push(ImportFileReport {
                name,
                format: None,
                listens: 0,
                skipped: 0,
                error: Some(e.to_string()),
            }),
        }
    }
    (files, all)
}

/// Sets `id` on listens that match a library track; returns how many were newly linked.
pub(crate) fn link_to_library(listens: &mut [Listen], local: &[LocalTrackRef]) -> usize {
    if local.is_empty() {
        return 0;
    }
    let mut keys: HashMap<(String, String, String), usize> = HashMap::new();
    let mut remote: Vec<RemoteTrack> = Vec::new();
    let mut slot: Vec<Option<usize>> = Vec::with_capacity(listens.len());
    for l in listens.iter() {
        if l.id.is_some() {
            slot.push(None);
            continue;
        }
        let key = (norm_key(&l.artist), norm_key(&l.title), norm_key(&l.album));
        let idx = *keys.entry(key).or_insert_with(|| {
            remote.push(RemoteTrack {
                title: l.title.clone(),
                artist: l.artist.clone(),
                album: l.album.clone(),
                duration_s: (l.dur > 0).then(|| f64::from(l.dur) / 1000.0),
                video_id: None,
            });
            remote.len() - 1
        });
        slot.push(Some(idx));
    }
    let hits = match_remote_tracks_many(&remote, local);
    let mut linked = 0;
    for (l, s) in listens.iter_mut().zip(slot) {
        if let Some(id) = s.and_then(|i| hits[i].as_ref()) {
            l.id = Some(id.clone());
            linked += 1;
        }
    }
    linked
}

fn write_export(listens: &ListenStore, dest: &Path, csv: bool) -> Result<usize, String> {
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "listens".to_owned());
    let tmp = dest.with_file_name(format!(".{name}.tmp"));
    let res = (|| -> std::io::Result<usize> {
        let mut w = BufWriter::new(std::fs::File::create(&tmp)?);
        let n = if csv {
            import::export_csv(listens.iter(), &mut w)?
        } else {
            import::export_jsonl(listens.iter(), &mut w)?
        };
        w.flush()?;
        drop(w);
        std::fs::rename(&tmp, dest)?;
        Ok(n)
    })();
    res.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

impl Coordinator {
    pub(crate) fn start_import_listens(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        if self.listens.import_buffer.is_some() {
            self.notice_coded(
                NoticeKind::Warn,
                "Listens import busy · another import is running",
                Some(NoticeCode::ListensImportFailed),
                vec![NoticeParam::new("error", "another import is running")],
            );
            return;
        }
        self.listens.import_buffer = Some(Vec::new());
        let local: Vec<LocalTrackRef> = self
            .albums
            .iter()
            .flat_map(|a| {
                a.tracks.iter().map(|t| LocalTrackRef {
                    id: t.id.clone(),
                    title: t.title.clone(),
                    artist: t.artist.clone(),
                    album: t.album.clone(),
                    duration_s: t.duration,
                })
            })
            .collect();
        let snapshot = Arc::clone(&self.listens.store);
        let epoch = self.listens.epoch;
        let tx = self.listens.msg_tx.clone();
        tokio::task::spawn_blocking(move || {
            let (files, mut listens) = parse_files(&paths);
            let matched = link_to_library(&mut listens, &local);
            let mut merged = ListenStore::clone(&snapshot);
            drop(snapshot);
            let report = merged.merge(listens);
            let _ = tx.send(ListenMsg::ImportDone(ListenImportDone {
                files,
                merged,
                report,
                matched,
                epoch,
            }));
        });
    }

    /// Moves the listens that landed during an import into the live store.
    fn drain_import_buffer(&mut self) -> Vec<i32> {
        let buffered = self
            .listens
            .import_buffer
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default();
        if buffered.is_empty() {
            return Vec::new();
        }
        let store = Arc::make_mut(&mut self.listens.store);
        buffered.into_iter().map(|l| store.push_local(l)).collect()
    }
    pub(crate) fn handle_listen_import_done(&mut self, done: ListenImportDone) {
        let ListenImportDone {
            files,
            merged,
            report,
            matched,
            epoch,
        } = done;
        let failed = files.iter().filter(|f| f.error.is_some()).count();
        // Taken on every completion path, so a later import is never refused as "busy".
        let buffered = self.listens.import_buffer.take().unwrap_or_default();
        if epoch != self.listens.epoch {
            // The history was cleared while the import ran: do not bring it back.
            self.notice_coded(
                NoticeKind::Warn,
                "Listens import discarded · history was cleared during the import",
                Some(NoticeCode::ListensImportFailed),
                vec![NoticeParam::new(
                    "error",
                    "history was cleared during the import",
                )],
            );
            self.emit(EventKind::History(
                event::history::Event::ListenImportDone {
                    files,
                    added: 0,
                    duplicates: 0,
                    matched: 0,
                },
            ));
            // Listens finished during the import are already on disk (appended when they
            // ended): replay them into the live store so a later year save keeps them.
            if !buffered.is_empty() {
                let store = Arc::make_mut(&mut self.listens.store);
                for l in buffered {
                    store.push_local(l);
                }
                self.emit_listens_changed();
                self.check_recap_due();
            }
            return;
        }
        let mut store = merged;
        let mut years = report.years.clone();
        years.extend(buffered.into_iter().map(|l| store.push_local(l)));
        years.sort_unstable();
        years.dedup();
        self.listens.store = Arc::new(store);
        if !years.is_empty() {
            let _ = self.listen_tx.send(ListenWriterMsg::SaveYears(
                Arc::clone(&self.listens.store),
                years,
            ));
        }
        self.emit_listens_changed();
        let (kind, text, code, params) = if report.added == 0 && failed == files.len() {
            (
                NoticeKind::Error,
                "Listens import failed · no file could be read".to_owned(),
                NoticeCode::ListensImportFailed,
                vec![NoticeParam::new("error", "no file could be read")],
            )
        } else {
            (
                if failed > 0 {
                    NoticeKind::Warn
                } else {
                    NoticeKind::Success
                },
                format!(
                    "Listens imported · {} added, {} duplicates",
                    report.added, report.duplicates
                ),
                NoticeCode::ListensImported,
                vec![
                    NoticeParam::new("added", report.added.to_string()),
                    NoticeParam::new("duplicates", report.duplicates.to_string()),
                    NoticeParam::new("matched", matched.to_string()),
                ],
            )
        };
        self.notice_coded(kind, text, Some(code), params);
        self.emit(EventKind::History(
            event::history::Event::ListenImportDone {
                files,
                added: report.added,
                duplicates: report.duplicates,
                matched,
            },
        ));
        self.check_recap_due();
    }

    pub(crate) fn export_listens(&self, dest: PathBuf, csv: bool) {
        let store = Arc::clone(&self.listens.store);
        let tx = self.listens.msg_tx.clone();
        tokio::task::spawn_blocking(move || {
            let (kind, text, code, params) = match write_export(&store, &dest, csv) {
                Ok(n) => (
                    NoticeKind::Success,
                    format!("Listens exported · {n} listens"),
                    Some(NoticeCode::ListensExported),
                    vec![NoticeParam::new("count", n.to_string())],
                ),
                Err(e) => (
                    NoticeKind::Error,
                    format!("Export failed · {e}"),
                    Some(NoticeCode::ExportFailed),
                    vec![NoticeParam::new("error", e.to_string())],
                ),
            };
            let _ = tx.send(ListenMsg::Notice {
                kind,
                text,
                code,
                params,
            });
        });
    }

    pub(crate) fn clear_listens(&mut self, source: Option<ListenSource>) {
        // Whatever an in-flight import would bring back is stale after this.
        self.listens.epoch = self.listens.epoch.wrapping_add(1);
        self.listens.last_due = None;
        let buffered_years = self.drain_import_buffer();
        match source {
            None => {
                Arc::make_mut(&mut self.listens.store).clear_memory();
                let _ = self.listen_tx.send(ListenWriterMsg::Clear);
            }
            Some(src) => {
                let mut years = Arc::make_mut(&mut self.listens.store).remove_source(src);
                years.extend(buffered_years);
                years.sort_unstable();
                years.dedup();
                if !years.is_empty() {
                    let _ = self.listen_tx.send(ListenWriterMsg::SaveYears(
                        Arc::clone(&self.listens.store),
                        years,
                    ));
                }
            }
        }
        self.emit_listens_changed();
    }
}
