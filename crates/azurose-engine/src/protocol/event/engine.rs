//! Engine-wide events.

use super::super::types::NoticeKind;

#[derive(Debug, Clone)]
pub enum Event {
    Notice { kind: NoticeKind, text: String },
    ShutdownComplete,
}
