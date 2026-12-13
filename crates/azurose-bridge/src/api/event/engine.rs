//! Engine-wide notices and shutdown.

use flutter_rust_bridge::frb;

use azurose_engine::protocol::event::engine as engine_events;

pub use azurose_engine::protocol::types::NoticeKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineEventKind {
    Notice,
    ShutdownComplete,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineEventDto {
    pub kind: EngineEventKind,
    pub notice: Option<NoticeDto>,
}

impl From<engine_events::Event> for EngineEventDto {
    fn from(event: engine_events::Event) -> Self {
        use engine_events::Event as E;
        match event {
            E::Notice { kind, text } => Self {
                kind: EngineEventKind::Notice,
                notice: Some(NoticeDto { kind, text }),
            },
            E::ShutdownComplete => Self {
                kind: EngineEventKind::ShutdownComplete,
                notice: None,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoticeDto {
    pub kind: NoticeKind,
    pub text: String,
}

#[frb(mirror(NoticeKind))]
pub enum _NoticeKind {
    Info,
    Success,
    Warn,
    Error,
}
