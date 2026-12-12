//! Listening-history and recap events.

use azurose_core::listens::RecapPeriod;

use super::super::types::ImportFileReport;

#[derive(Debug, Clone)]
pub enum Event {
    /// The listening history changed (`version` is `ListenStore::version`, `count` its length).
    ListensChanged { version: u64, count: usize },
    /// A monthly or yearly recap should be offered now.
    RecapDue(RecapPeriod),
    /// The recap requested with `HistoryCommand::ComputeRecap` is ready. The summary itself is
    /// fetched with the recap query (WP3.5); the event only carries the request id.
    RecapReady { request: u64, period: RecapPeriod },
    ListenImportDone {
        files: Vec<ImportFileReport>,
        added: usize,
        duplicates: usize,
        matched: usize,
    },
}
