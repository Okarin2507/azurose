//! Query requests answered inside the coordinator actor.
//!
//! Queue pages, recaps, collections and stats reads are small and must match `seq` exactly, so
//! they are answered by the same task that emits every event — like the snapshot. Library pages
//! never come through here: they read the published [`LibraryFeed`](super::LibraryFeed) instead.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use azurose_core::listens::RecapSummary;
use azurose_core::{CollectionsData, PlayStats};
use tokio::sync::oneshot;

use super::pages::window;
use crate::coordinator::Coordinator;
use crate::protocol::query::{Page, QueueItem, QueueSection};
use crate::protocol::types::{QueueRef, TrackRef};

/// One query the coordinator must answer itself.
pub(crate) enum QueryRequest {
    /// One page of a queue section, with `generation` = the queue revision.
    Queue {
        section: QueueSection,
        offset: u32,
        limit: u32,
        reply: oneshot::Sender<Page<QueueItem>>,
    },
    /// The summary computed for `HistoryCommand::ComputeRecap { request }`, if it is cached.
    Recap {
        request: u64,
        reply: oneshot::Sender<Option<RecapSummary>>,
    },
    /// The collections plus the generation the snapshot reports.
    Collections {
        reply: oneshot::Sender<(u64, Arc<CollectionsData>)>,
    },
    /// The play stats plus the generation the snapshot reports.
    Stats {
        reply: oneshot::Sender<(u64, Arc<PlayStats>)>,
    },
}

impl Coordinator {
    /// Answers one query; the caller awaits the reply on its own task.
    pub(crate) fn handle_query_request(&self, request: QueryRequest) {
        match request {
            QueryRequest::Queue {
                section,
                offset,
                limit,
                reply,
            } => {
                let page = self.queue_page(section, offset, limit);
                let _ = reply.send(page);
            }
            QueryRequest::Recap { request, reply } => {
                let _ = reply.send(self.listens.recaps.get(&request).cloned());
            }
            QueryRequest::Collections { reply } => {
                let _ = reply.send((
                    self.collections_generation.load(Ordering::Relaxed),
                    Arc::clone(&self.collections),
                ));
            }
            QueryRequest::Stats { reply } => {
                let _ = reply.send((
                    self.stats_generation.load(Ordering::Relaxed),
                    Arc::clone(&self.stats),
                ));
            }
        }
    }

    fn queue_page(&self, section: QueueSection, offset: u32, limit: u32) -> Page<QueueItem> {
        let tracks = match section {
            QueueSection::PlayNext => self.queue.play_next_tracks(),
            QueueSection::Source => self.queue.source_tracks(),
        };
        let items = window(tracks.len(), offset, limit)
            .map(|index| QueueItem {
                position: match section {
                    QueueSection::PlayNext => QueueRef::PlayNext(index as u32),
                    QueueSection::Source => QueueRef::Source(index as u32),
                },
                track: TrackRef::from(&tracks[index]),
            })
            .collect();
        Page {
            items,
            offset,
            total: tracks.len() as u32,
            generation: self.queue_revision,
        }
    }
}
