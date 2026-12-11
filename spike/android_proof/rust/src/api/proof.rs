//! frb surface (Dart) over the same engine singleton the Kotlin service drives.

use flutter_rust_bridge::frb;

use crate::engine::{self, TRACKS};
use crate::frb_generated::StreamSink;

pub struct ProofState {
    pub seq: u64,
    pub index: u32,
    pub title: String,
    pub playing: bool,
    pub backend_attached: bool,
    pub backend_attach_count: u32,
    pub instance: u64,
    pub pid: u32,
}

fn to_dart(s: &engine::State) -> ProofState {
    let e = engine::engine();
    ProofState {
        seq: s.seq,
        index: s.index,
        title: TRACKS[s.index as usize].1.to_owned(),
        playing: s.playing,
        backend_attached: s.backend_attached,
        backend_attach_count: s.backend_attach_count,
        instance: e.instance(),
        pid: std::process::id(),
    }
}

#[frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}

/// Current snapshot; a re-attached Flutter UI starts from this and then follows the stream.
#[frb(sync)]
pub fn proof_snapshot() -> ProofState {
    let e = engine::engine();
    engine::log(&format!("Dart attached; engine instance 0x{:x}", e.instance()));
    to_dart(&e.snapshot())
}

/// Replaces the previous Dart listener (a new FlutterEngine after the Activity was recreated).
pub fn proof_events(sink: StreamSink<ProofState>) {
    engine::engine().set_listener(Some(Box::new(move |s| {
        let _ = sink.add(to_dart(s));
    })));
}

pub fn proof_command(action: String) {
    engine::engine().act(&action);
}
