//! Engine-wide events.
use super::super::types::{NoticeCode, NoticeKind, NoticeParam, UndoKind};

#[derive(Debug, Clone)]
pub enum Event {
    Notice {
        kind: NoticeKind,
        text: String,
        /// Stable code for localization (GAP-E6); `None` for notices that carry no code.
        code: Option<NoticeCode>,
        /// Named parameters for the coded message (GAP-E6), substituted by the host.
        params: Vec<NoticeParam>,
    },
    /// The single undo slot now holds `token`; the UI may offer Undo until it expires.
    ///
    /// `expires_at_ms` is the monotonic engine clock (the same one `Transport::Position`
    /// uses), so a late subscriber can tell how much of the window is left.
    UndoAvailable {
        kind: UndoKind,
        token: u64,
        expires_at_ms: u64,
    },
    /// `token` can no longer be undone: it expired, a newer undoable edit replaced it, or an
    /// Undo command named a slot that is gone. The UI withdraws the matching button.
    UndoExpired {
        token: u64,
    },
    ShutdownComplete,
}
