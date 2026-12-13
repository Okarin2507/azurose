//! Engine-wide notices, shutdown and the undo journal.

use azurose_engine::protocol::event::engine as engine_events;
use flutter_rust_bridge::frb;

pub use azurose_engine::protocol::types::NoticeKind;
use crate::api::engine::UndoKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineEventKind {
    Notice,
    ShutdownComplete,
    /// A new undo slot is open; `undo` carries its token and expiry.
    UndoAvailable,
    /// The token can no longer be undone; withdraw the matching button.
    UndoExpired,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineEventDto {
    pub kind: EngineEventKind,
    pub notice: Option<NoticeDto>,
    pub undo: Option<UndoAvailableDto>,
    /// `UndoExpired`: the token the UI must withdraw.
    pub expired_token: Option<u64>,
}

impl From<engine_events::Event> for EngineEventDto {
    fn from(event: engine_events::Event) -> Self {
        use engine_events::Event as E;
        match event {
            E::Notice { kind, text } => Self {
                kind: EngineEventKind::Notice,
                notice: Some(NoticeDto { kind, text }),
                undo: None,
                expired_token: None,
            },
            E::UndoAvailable {
                kind,
                token,
                expires_at_ms,
            } => Self {
                kind: EngineEventKind::UndoAvailable,
                notice: None,
                undo: Some(UndoAvailableDto {
                    kind,
                    token,
                    expires_at_ms,
                }),
                expired_token: None,
            },
            E::UndoExpired { token } => Self {
                kind: EngineEventKind::UndoExpired,
                notice: None,
                undo: None,
                expired_token: Some(token),
            },
            E::ShutdownComplete => Self {
                kind: EngineEventKind::ShutdownComplete,
                notice: None,
                undo: None,
                expired_token: None,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoticeDto {
    pub kind: NoticeKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UndoAvailableDto {
    /// What was edited: remove from queue, clear queue, move in queue or delete playlist.
    pub kind: UndoKind,
    /// Pass this to `undo(token)`; it is never reused.
    pub token: u64,
    /// The monotonic engine clock (ms) at which the slot expires.
    pub expires_at_ms: u64,
}

#[frb(mirror(NoticeKind))]
pub enum _NoticeKind {
    Info,
    Success,
    Warn,
    Error,
}
