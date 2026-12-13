//! Import/import-report notice wording (WP5.16d): the coded `(kind, text, code, params)`
//! tuples the playlist IO completion paths emit.

use azurose_core::{BackupImportReport, M3uImportResult};

use crate::protocol::types::{NoticeCode, NoticeKind, NoticeParam};

pub(super) fn format_m3u_import_notice(
    res: &M3uImportResult,
) -> (NoticeKind, String, NoticeCode, Vec<NoticeParam>) {
    let matched = res.exact + res.remapped + res.metadata;
    let mut details = vec![format!("{matched} matched")];
    if res.remapped > 0 {
        details.push(format!("{} remapped", res.remapped));
    }
    if res.metadata > 0 {
        details.push(format!("{} metadata", res.metadata));
    }
    if res.unmatched > 0 {
        details.push(format!("{} unmatched", res.unmatched));
    }
    let kind = if res.unmatched > 0 {
        NoticeKind::Warn
    } else {
        NoticeKind::Success
    };
    (
        kind,
        format!("Imported {} · {}", res.name, details.join(", ")),
        NoticeCode::PlaylistImported,
        vec![
            NoticeParam::new("name", res.name.clone()),
            NoticeParam::new("matched", matched.to_string()),
            NoticeParam::new("unmatched", res.unmatched.to_string()),
            NoticeParam::new("remapped", res.remapped.to_string()),
            NoticeParam::new("metadata", res.metadata.to_string()),
        ],
    )
}

pub(super) fn format_zip_import_notice(
    report: &BackupImportReport,
) -> (NoticeKind, String, NoticeCode, Vec<NoticeParam>) {
    let mut parts = Vec::new();
    if report.collections_imported {
        parts.push(format!("{} playlists", report.playlists_imported));
    }
    if report.liked_added > 0 {
        parts.push(format!("+{} favorites", report.liked_added));
    }
    if report.stats_imported {
        parts.push(format!("{} play stats", report.stats_track_count));
    }
    if report.covers_restored > 0 {
        parts.push(format!("{} covers", report.covers_restored));
    }
    if report.tracks_remapped > 0 {
        parts.push(format!("{} remapped", report.tracks_remapped));
    }
    if report.tracks_unmatched > 0 {
        parts.push(format!("{} unmatched", report.tracks_unmatched));
    }
    if report.settings_skipped {
        parts.push("settings skipped".to_owned());
    }
    if parts.is_empty() {
        parts.push("no changes".to_owned());
    }
    let kind = if report.tracks_unmatched > 0 {
        NoticeKind::Warn
    } else {
        NoticeKind::Success
    };
    (
        kind,
        format!("Archive imported · {}", parts.join(", ")),
        NoticeCode::BackupImported,
        vec![
            NoticeParam::new("playlists", report.playlists_imported.to_string()),
            NoticeParam::new("liked_added", report.liked_added.to_string()),
            NoticeParam::new("stats_tracks", report.stats_track_count.to_string()),
            NoticeParam::new("covers", report.covers_restored.to_string()),
            NoticeParam::new("remapped", report.tracks_remapped.to_string()),
            NoticeParam::new("unmatched", report.tracks_unmatched.to_string()),
        ],
    )
}
