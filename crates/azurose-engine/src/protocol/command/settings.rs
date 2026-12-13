//! Settings commands.

use azurose_core::AppSettings;

#[derive(Debug, Clone)]
pub enum Command {
    /// Replace the persisted settings. Engine-owned fields stay authoritative.
    Update(Box<AppSettings>),
    /// Patch UI state (GAP-U1): `(key, JSON text)` stores the value, `(key, None)` deletes it.
    ///
    /// Every key must start with `ui.` (see `azurose_core::settings::is_ui_state_key`); entries
    /// that do not, or whose value is not valid JSON, are ignored by the engine — the bridge
    /// rejects them with `InvalidArgument` before they reach here. The patch lands in
    /// `Settings.extra` and is announced with `Settings::Saved` like every other save.
    UpdateUiState(Vec<(String, Option<String>)>),
}
