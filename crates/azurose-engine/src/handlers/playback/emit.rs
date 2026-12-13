//! Protocol emission for the transport handler: queue, playback state and position ticks.

use std::time::Instant;

use crate::coordinator::Coordinator;
use crate::playback_policy::playback_tick_due;
use crate::protocol::event::{self as event, EventKind};

impl Coordinator {
    /// The queue changed. Lists are fetched with the paged query (WP3.5); this carries scalars.
    ///
    /// This is a pure announcement: automatic changes (track end/advance, crossfade completion,
    /// gapless advance, radio append, repeat toggle) must not withdraw an open undo slot. The
    /// explicit user-edit handlers call [`Coordinator::drop_queue_undo`] instead.
    pub(crate) fn emit_queue(&mut self) {
        self.queue_revision += 1;
        self.emit(EventKind::Transport(
            event::transport::Event::QueueChanged {
                revision: self.queue_revision,
                play_next_len: self.queue.play_next_len() as u32,
                source_len: self.queue.source_len() as u32,
                play_next_pos: self.queue.play_next_pos() as u32,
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
