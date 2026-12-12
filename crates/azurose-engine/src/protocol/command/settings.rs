//! Settings commands.

use azurose_core::AppSettings;

#[derive(Debug, Clone)]
pub enum Command {
    /// Replace the persisted settings. Engine-owned fields stay authoritative.
    Update(Box<AppSettings>),
}
