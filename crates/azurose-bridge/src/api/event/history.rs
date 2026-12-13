//! Listening history, recaps and import events.

use flutter_rust_bridge::frb;

use azurose_engine::protocol::event::history as history_events;

use crate::api::stats::RecapPeriodDto;

pub use azurose_engine::protocol::types::ImportFileReport;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HistoryEventKind {
    #[default]
    ListensChanged,
    RecapDue,
    RecapReady,
    ListenImportDone,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HistoryEvent {
    pub kind: HistoryEventKind,
    pub listens_changed: Option<ListensChangedDto>,
    pub recap_due: Option<RecapPeriodDto>,
    pub recap_ready: Option<RecapReadyDto>,
    pub import_done: Option<ListenImportDoneDto>,
}

impl From<history_events::Event> for HistoryEvent {
    fn from(event: history_events::Event) -> Self {
        use history_events::Event as E;
        match event {
            E::ListensChanged { version, count } => Self {
                kind: HistoryEventKind::ListensChanged,
                listens_changed: Some(ListensChangedDto { version, count }),
                recap_due: None,
                recap_ready: None,
                import_done: None,
            },
            E::RecapDue(period) => Self {
                kind: HistoryEventKind::RecapDue,
                listens_changed: None,
                recap_due: Some(period.into()),
                recap_ready: None,
                import_done: None,
            },
            E::RecapReady { request, period } => Self {
                kind: HistoryEventKind::RecapReady,
                listens_changed: None,
                recap_due: None,
                recap_ready: Some(RecapReadyDto {
                    request,
                    period: period.into(),
                }),
                import_done: None,
            },
            E::ListenImportDone {
                files,
                added,
                duplicates,
                matched,
            } => Self {
                kind: HistoryEventKind::ListenImportDone,
                listens_changed: None,
                recap_due: None,
                recap_ready: None,
                import_done: Some(ListenImportDoneDto {
                    files,
                    added,
                    duplicates,
                    matched,
                }),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListensChangedDto {
    pub version: u64,
    pub count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecapReadyDto {
    pub request: u64,
    pub period: RecapPeriodDto,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenImportDoneDto {
    pub files: Vec<ImportFileReport>,
    pub added: usize,
    pub duplicates: usize,
    pub matched: usize,
}

#[frb(mirror(ImportFileReport))]
pub struct _ImportFileReport {
    pub name: String,
    pub format: Option<String>,
    pub listens: usize,
    pub skipped: usize,
    pub error: Option<String>,
}
