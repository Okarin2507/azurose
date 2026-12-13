//! Engine lifecycle commands.

#[derive(Debug, Clone)]
pub enum Command {
    Shutdown,
    /// Restores the state before the last undoable edit, if `token` still names the live slot.
    Undo { token: u64 },
}
