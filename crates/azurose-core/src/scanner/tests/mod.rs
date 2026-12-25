//! Scanner integration tests, grouped by topic.

use std::fs;

use super::*;
use crate::library::{AlbumDto, TrackDto};
use crate::test_util::TestEnv;

mod codec;
mod covers;
mod directory;
mod feed_prune;
mod feed_scan;
mod prune_flow;
mod reparse;
mod roots;

fn quick() -> ScanOptions {
    ScanOptions {
        max_threads: Some(2),
        ..ScanOptions::default()
    }
}

fn album_with(paths: &[&str]) -> AlbumDto {
    AlbumDto {
        tracks: Some(
            paths
                .iter()
                .map(|p| TrackDto {
                    file_path: Some((*p).to_owned()),
                    ..TrackDto::default()
                })
                .collect(),
        ),
        ..AlbumDto::default()
    }
}

fn scan_one(source: &dyn TrackSource, options: ScanOptions) -> ScanResult {
    Scanner::scan_sources(&[source], options, None, None).unwrap()
}

fn saf(doc_id: &str, name: &str, env: &TestEnv) -> SafFile {
    let meta = fs::metadata(env.music.join(name)).unwrap();
    SafFile {
        document_id: doc_id.to_owned(),
        uri: format!("test://{name}"),
        mtime_ms: 1_700_000_000_000,
        size: meta.len() as i64,
    }
}
