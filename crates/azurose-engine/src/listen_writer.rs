//! The in-order listening-history disk writer.
//!
//! The persist worker coalesces to the latest message per type, which would drop listen appends,
//! so history writes have their own worker that handles every message in order. Port of
//! `legacy/desktop-iced/src/controller/listens.rs:43-71`.

use std::sync::Arc;

use azurose_core::listens::{Listen, ListenStore};
use tokio::sync::{mpsc, oneshot};
use tracing::warn;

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
