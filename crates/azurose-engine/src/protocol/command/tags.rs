//! Tag writing commands.

use std::path::PathBuf;

use azurose_core::TagEdit;

#[derive(Debug, Clone)]
pub enum Command {
    Save {
        paths: Vec<PathBuf>,
        album_key: Option<String>,
        edit: TagEdit,
    },
}
