//! The in-order listening-history disk writer.
//!
//! The persist worker coalesces to the latest message per type, which would drop listen appends,
//! so history writes have their own worker that handles every message in order. Port of
//! `legacy/desktop-iced/src/controller/listens.rs:43-71`.

use std::sync::Arc;
use std::time::Duration;

use azurose_core::listens::{Listen, ListenStore};
use tokio::sync::{mpsc, oneshot};
use tracing::warn;

use crate::coordinator::Coordinator;

#[allow(dead_code)] // TODO(step2b): Append/SaveYears/Clear are sent by the listens handler.
pub(crate) enum ListenWriterMsg {
    Append(Listen),
    SaveYears(Arc<ListenStore>, Vec<i32>),
    Clear,
    Flush(oneshot::Sender<()>),
}

pub(crate) fn spawn_listen_writer() -> mpsc::UnboundedSender<ListenWriterMsg> {
    let (tx, mut rx) = mpsc::unbounded_channel::<ListenWriterMsg>();
    tokio::task::spawn_blocking(move || {
        let dir = ListenStore::dir();
        while let Some(msg) = rx.blocking_recv() {
            match msg {
                ListenWriterMsg::Append(l) => {
                    if let Err(e) = ListenStore::append_to_disk(&dir, &l) {
                        warn!(error = %e, "Appending a listen failed");
                    }
                }
                ListenWriterMsg::SaveYears(store, years) => {
                    if let Err(e) = store.save_years(&dir, &years) {
                        warn!(error = %e, "Saving listen history failed");
                    }
                }
                ListenWriterMsg::Clear => {
                    if let Err(e) = ListenStore::clear(&dir) {
                        warn!(error = %e, "Clearing listen history failed");
                    }
                }
                ListenWriterMsg::Flush(done) => {
                    let _ = done.send(());
                }
            }
        }
    });
    tx
}

impl Coordinator {
    pub(crate) async fn flush_listens(&mut self) {
        // TODO(step2b): append listens buffered before the history loaded
        // (`legacy listens.rs:320-323`) once the listens handler owns `listens_pending`.
        let (done_tx, done_rx) = oneshot::channel();
        if self.listen_tx.send(ListenWriterMsg::Flush(done_tx)).is_ok() {
            let _ = tokio::time::timeout(Duration::from_secs(2), done_rx).await;
        }
    }
}
