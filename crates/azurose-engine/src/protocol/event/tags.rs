//! Tag write events.

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum Event {
    Saved {
        first_path: Option<PathBuf>,
        written: usize,
        failed: Vec<String>,
    },
}
