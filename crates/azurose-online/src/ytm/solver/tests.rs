use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use super::*;

/// A tiny synthetic `base.js` matching `yt_dlp_ejs`'s model shape for offline tests.
///
/// Its transform reverses `n` with a `T` prefix and appends `-S` to `s`.
pub(crate) const FAKE_PLAYER_JS: &str = r#"var _yt_player={signatureTimestamp:12345};
(function(g) {
"use strict";
var model;
Object.alr = function() { return "yes"; };
g.qL = function(a, b) {
  var q = a.indexOf("?") >= 0 ? a.slice(a.indexOf("?") + 1) : "";
  this.map = {};
  var pairs = q ? q.split("&") : [];
  for (var i = 0; i < pairs.length; i++) {
    var kv = pairs[i].split("=");
    if (kv.length) this.map[decodeURIComponent(kv[0])] = decodeURIComponent(kv[1] || "");
  }
};
g.qL.prototype.set = function(k, v) {
  if (v === undefined || v === null) delete this.map[k];
  else this.map[k] = String(v);
};
g.qL.prototype.get = function(k) {
  return Object.prototype.hasOwnProperty.call(this.map, k) ? this.map[k] : null;
};
g.qL.prototype.clone = function() { return this; };
g.qL.prototype.transform = function() {
  var n = this.get("n");
  if (n !== null) this.map["n"] = "T" + n.split("").reverse().join("");
  var s = this.get("s");
  if (s !== null) this.map["s"] = s + "-S";
};
model = function(a, b, c) {
  Object.alr("alr", "yes");
  var u = new g.qL(a, true);
  if (b) u.set(b, c);
  return u;
};
})(_yt_player);
"#;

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
    let err = solve_cipher(&id, Arc::clone(&base), &input, &cancelled).expect_err("cancelled");
    assert_eq!(err, SOLVER_CANCELLED);

    // Warm extracts a preprocessed snippet that solves subsequent requests without base_js.
    let fresh_id = format!("{id}-pre");
    let extracted = warm_player_with_cache(&fresh_id, Some(base), None, &cancel)
        .expect("warm extracts preprocessed player")
        .expect("first full install returns preprocessed snippet");
    assert!(!extracted.is_empty());

    let pre_id = format!("{id}-disk");
    let (solved_from_pre, re_extracted) = solve_cipher_with_cache(
        &pre_id,
        None,
        Some(Arc::from(extracted)),
        &input,
        &cancel,
    )
    .expect("solves directly from preprocessed snippet without base_js");
    assert_eq!(
        solved_from_pre,
        "https://r1.googlevideo.com/videoplayback?n=Tcba&itag=251&sig=ABC-S"
    );
    assert!(re_extracted.is_none());
}
