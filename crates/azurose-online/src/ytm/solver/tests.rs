use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use super::*;

#[test]
fn embedded_solver_solves_n_and_signature_without_a_subprocess() {
    let cancel = AtomicBool::new(false);
    let base: Arc<str> = Arc::from(FAKE_PLAYER_JS);
    let unsigned = SignatureCipher {
        url: "https://www.youtube.com/watch?v=yt-dlp-wins".to_owned(),
        s: String::new(),
        sp: "sig".to_owned(),
    };
    let input = SignatureCipher {
        url: "https://r1.googlevideo.com/videoplayback?n=abc&itag=251".to_owned(),
        s: "ABC".to_owned(),
        sp: "sig".to_owned(),
    };
    let id = decipher::player_id(&base);
    let solved = solve_cipher(&id, Arc::clone(&base), &input, &cancel).expect("solves");
    assert_eq!(
        solved,
        "https://r1.googlevideo.com/videoplayback?n=Tcba&itag=251&sig=ABC-S"
    );

    let untouched =
        solve_cipher(&id, Arc::clone(&base), &unsigned, &cancel).expect("no requests -> untouched URL");
    assert_eq!(untouched, unsigned.url);
    assert_eq!(decipher::extract_signature_timestamp(FAKE_PLAYER_JS), Some(12345));

    // Pre-cancelled requests return SOLVER_CANCELLED immediately.
    let cancelled = AtomicBool::new(true);
    let err = solve_cipher(&id, base, &input, &cancelled).expect_err("cancelled");
    assert_eq!(err, SOLVER_CANCELLED);
}
