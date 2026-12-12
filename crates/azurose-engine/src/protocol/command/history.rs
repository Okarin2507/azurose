//! Listening-history and recap commands.

use std::path::PathBuf;

use azurose_core::listens::{ListenSource, RecapPeriod};

#[derive(Debug, Clone)]
pub enum Command {
    /// Aggregate a period of the listening history off-thread; answered with
    /// `Event::History(HistoryEvent::RecapReady)` carrying the same `request`.
    ComputeRecap { request: u64, period: RecapPeriod },
    /// Parse provider history files, match them to the library and merge them in.
    ImportListens { paths: Vec<PathBuf> },
    /// Write the whole history to `dest` as CSV or JSON Lines.
    ExportListens { dest: PathBuf, csv: bool },
    /// `None` clears the whole history, `Some(src)` only the listens imported from `src`.
    ClearListens { source: Option<ListenSource> },
    /// The recap for `period` was shown (or dismissed): never offer it again automatically.
    MarkRecapSeen(RecapPeriod),
}
