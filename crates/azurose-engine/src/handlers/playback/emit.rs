//! Protocol emission for the transport handler: queue, playback state and position ticks.

use std::time::Instant;

use crate::coordinator::Coordinator;
use crate::playback_policy::playback_tick_due;
use crate::protocol::event::{self as event, EventKind};

impl Coordinator {
    /// The queue changed. Lists are fetched with the paged query (WP3.5); this carries scalars.
    ///
    /// This is the single announcement every queue change goes through. A queue undo slot stays
    /// valid only while the current queue entry (the row, not the track id) does: any entry move
    /// (natural end, gapless/crossfade advance, Next/Previous/Jump, a play, open-file, radio)
    /// withdraws it here, even onto a duplicate of the same id. Changes that leave the current
    /// entry alone (repeat-one replay, retry, radio append, repeat toggle) keep the slot; explicit
    /// edits that do not move the entry drop it through `drop_queue_undo`.
    pub(crate) fn emit_queue(&mut self) {
        self.withdraw_queue_undo_if_current_changed();
        self.queue_revision += 1;
        self.emit(EventKind::Transport(
            event::transport::Event::QueueChanged {
                revision: self.queue_revision,
                play_next_len: self.queue.play_next_len() as u32,
                source_len: self.queue.source_len() as u32,
                play_next_pos: self.queue.play_next_pos() as u32,
                upcoming_source_start: self.queue.upcoming_source_start() as u32,
                source_cursor: Some(self.queue.source_cursor() as u32),
                source: Some(self.queue.source_summary()),
                current: self.queue.current_ref(),
                shuffle: self.queue.shuffle(),
                repeat: self.queue.repeat(),
                can_next: self.queue.can_go_next(),
                can_previous: self.queue.can_go_previous(),
            },
        ));
    }

    pub(crate) fn emit_playback(&mut self) {
        self.last_playback_emit = Some((
            Instant::now(),
            self.position_s.floor() as i64,
            self.is_playing,
            self.duration_s,
        ));
        self.emit(EventKind::Transport(
            event::transport::Event::PlaybackState {
                playing: self.is_playing,
                duration_s: self.duration_s,
                buffering: self.buffering,
            },
        ));
        self.emit_position();
    }

    pub(crate) fn emit_playback_tick(&mut self) {
        if !playback_tick_due(
            self.playback_tick_mode,
            self.last_playback_emit,
            Instant::now(),
            self.position_s,
            self.is_playing,
            self.duration_s,
        ) {
            return;
        }
        self.last_playback_emit = Some((
            Instant::now(),
            self.position_s.floor() as i64,
            self.is_playing,
            self.duration_s,
        ));
        self.emit_position();
    }

    fn emit_position(&self) {
        self.emit(EventKind::Transport(event::transport::Event::Position {
            position_s: self.position_s,
            rate: 1.0,
            at_mono_ms: self.started_at.elapsed().as_millis() as u64,
        }));
    }
}
