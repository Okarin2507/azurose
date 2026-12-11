// Runs the seek benchmark outside Flutter: `SPIKE_SEEK_FILE=<flac> cargo test --release -- --nocapture`.
#[test]
fn bench_seek_runs() {
    let Ok(path) = std::env::var("SPIKE_SEEK_FILE") else { return };
    let ao = std::env::var("SPIKE_AO").unwrap_or_else(|_| "pipewire,pulse,alsa".into());
    let ms = rust_lib_azurose_spike::api::player::bench_seek(path, 20, ao).expect("bench");
    eprintln!("seek ms: {ms:?}");
}
