//! Listening-history messages: recap requests, history import/export pickers, clear and
//! "recap seen". Everything forwards to the coordinator, which owns the history.

use azurose_linux::{pick_listen_export_file, pick_listen_history_files};
use iced::Task;

use super::{App, Message, StatsPicker, StatsPickerKind, current_year};
use crate::controller::{ControllerCommand, ImportFileReport, NoticeKind};

/// UI mirror of [`crate::controller::ControllerEvent::ListenImportDone`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenImportReport {
    pub files: Vec<ImportFileReport>,
    pub added: usize,
    pub duplicates: usize,
    /// Listens linked to a library track while importing.
    pub matched: usize,
}

impl App {
    pub(super) fn update_stats(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::RequestRecap(period) => {
                self.recap_request_seq = self.recap_request_seq.wrapping_add(1);
                let _ = self.cmd_tx.send(ControllerCommand::ComputeRecap {
                    request: self.recap_request_seq,
                    period,
                });
                Task::none()
            }
            Message::ImportListensPick => {
                Task::perform(pick_listen_history_files(), Message::ListensImportPicked)
            }
            Message::ListensImportPicked(Ok(paths)) => {
                if !paths.is_empty() {
                    let _ = self.cmd_tx.send(ControllerCommand::ImportListens { paths });
                }
                Task::none()
            }
            Message::ListensImportPicked(Err(err)) => self.toasts.push(NoticeKind::Error, err),
            Message::ExportListensPick { csv } => {
                let name = if csv {
                    "azurose-listens.csv"
                } else {
                    "azurose-listens.jsonl"
                };
                Task::perform(
                    pick_listen_export_file(name.to_owned(), csv),
                    move |result| Message::ListensExportPicked { csv, result },
                )
            }
            Message::ListensExportPicked {
                csv,
                result: Ok(Some(dest)),
            } => {
                let _ = self
                    .cmd_tx
                    .send(ControllerCommand::ExportListens { dest, csv });
                Task::none()
            }
            Message::ListensExportPicked {
                result: Ok(None), ..
            } => Task::none(),
            Message::ListensExportPicked {
                result: Err(err), ..
            } => self.toasts.push(NoticeKind::Error, err),
            Message::ClearListens(source) => {
                // Two clicks: the first arms (the page shows CONFIRM), the second clears.
                if self.stats_clear_armed != Some(source) {
                    self.stats_clear_armed = Some(source);
                    return Task::none();
                }
                self.stats_clear_armed = None;
                let _ = self.cmd_tx.send(ControllerCommand::ClearListens { source });
                Task::none()
            }
            Message::MarkRecapSeen(period) => {
                if self.recap_due == Some(period) {
                    self.recap_due = None;
                }
                let _ = self.cmd_tx.send(ControllerCommand::MarkRecapSeen(period));
                Task::none()
            }
            Message::StatsSetPeriod(period) => {
                self.stats_period = period;
                self.stats_clear_armed = None;
                self.request_stats_page()
            }
            Message::StatsSetSection(section) => {
                self.stats_section = section;
                // Re-selecting a section doubles as "cancel" for the CLEAR confirmation.
                self.stats_clear_armed = None;
                Task::none()
            }
            Message::StatsPickerToggle(kind) => {
                self.stats_picker = match (self.stats_picker, kind) {
                    (Some(StatsPicker::Month { .. }), StatsPickerKind::Month)
                    | (Some(StatsPicker::Year { .. }), StatsPickerKind::Year) => None,
                    _ => Some(StatsPicker::open(kind, self.stats_period, current_year())),
                };
                Task::none()
            }
            Message::StatsPickerShift(delta) => {
                if let Some(picker) = self.stats_picker {
                    self.stats_picker = Some(picker.shifted(delta, current_year()));
                }
                Task::none()
            }
            // The press already closed it (`App::update` closes the picker on other messages).
            Message::StatsPickerClose => Task::none(),
            _ => Task::none(),
        }
    }

    /// Ask for the Stats tab's summary of `stats_period` (on tab open, period change, or a
    /// history change while the tab is shown).
    pub(crate) fn request_stats_page(&mut self) -> Task<Message> {
        self.recap_request_seq = self.recap_request_seq.wrapping_add(1);
        self.stats_request = self.recap_request_seq;
        let _ = self.cmd_tx.send(ControllerCommand::ComputeRecap {
            request: self.stats_request,
            period: self.stats_period,
        });
        Task::none()
    }
}
