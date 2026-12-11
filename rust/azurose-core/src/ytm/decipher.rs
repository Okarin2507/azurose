//! YouTube signature/`n` deciphering helpers: pure string, JSON and JS-program
//! construction ported from Kopuz `daemon/server/src/ytmusic/decipher/mod.rs`
//! (EUPL-1.2; the vendored solver scripts in `solver/` are yt-dlp `yt_dlp_ejs`,
//! Unlicense — see `solver/NOTICE`).
//!
//! No JavaScript is executed here and there is no async/engine code: Kotlin
//! runs the programs built by [`install_program`], [`fast_program`] and
//! [`standalone_program`] in the Android JS sandbox and hands the results
//! back to [`parse_responses`], [`solver_requests`] and [`deciphered_url`].
//! Unlike the Kopuz originals (which `print(...)` to stdout), every program
//! here ends with an IIFE call whose return value is the result string, so
//! the completion value of the evaluated script is the result — the Android
//! `androidx.javascriptengine` returns that value and has no `print`.

use serde_json::{Value, json};

const LIB: &str = include_str!("solver/lib.min.js");
const CORE: &str = include_str!("solver/core.min.js");

/// A `signatureCipher` format split into its playable parts: the base `url`
/// (still carrying the throttled `n` param when present), the scrambled
/// signature `s`, and the query param name it must be applied under (`sp`,
/// `sig` when the format omits it). Plain-`url` formats split to a cipher
/// with an empty `s` (see [`split_signature_cipher`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignatureCipher {
    pub url: String,
    pub s: String,
    pub sp: String,
}

impl SignatureCipher {
    /// Whether this cipher carries a signature to solve and append.
    pub fn has_signature(&self) -> bool {
        !self.s.is_empty()
    }

    /// Whether the base URL carries an `n` throttle param to solve.
    pub fn needs_n(&self) -> bool {
        query_param(&self.url, "n").is_some()
    }

    /// The solver requests for this cipher: an `n` request when the URL has
    /// one, then a `sig` request when it has a signature.
    pub fn solver_requests(&self) -> Vec<Value> {
        let sig = self.has_signature().then_some(self.s.as_str());
        solver_requests(&self.url, sig)
    }
}

/// Output marker emitted by [`fast_program`] when the isolate has no player
/// installed (or a different one). Not valid JSON, so it cannot be confused
/// with a solver result; the caller should run [`install_program`] and retry.
pub const CACHE_MISS: &str = "__KOPUZ_PLAYER_MISS__";

/// Split a format into `(url, signature, sig_param_name)`. `signature` is
/// `Some` only for `signatureCipher` formats (Kopuz `extract_cipher`).
pub fn extract_cipher(format: &Value) -> Result<(String, Option<String>, String), String> {
    if let Some(sc) = format.get("signatureCipher").and_then(Value::as_str) {
        let mut s = String::new();
        let mut url = String::new();
        let mut sp = String::from("sig");
        for kv in sc.split('&') {
            if let Some((k, v)) = kv.split_once('=') {
                let v = pct_decode(v);
                match k {
                    "s" => s = v,
                    "url" => url = v,
                    "sp" => sp = v,
                    _ => {}
                }
            }
        }
        if url.is_empty() {
            return Err("signatureCipher missing url".into());
        }
        Ok((url, Some(s), sp))
    } else if let Some(u) = format.get("url").and_then(Value::as_str) {
        Ok((u.to_string(), None, "sig".into()))
    } else {
        Err("format has neither signatureCipher nor url".into())
    }
}

/// Split a format's `signatureCipher` (or plain `url`) into a
/// [`SignatureCipher`]. Plain formats yield an empty `s` with `sp == "sig"`.
pub fn split_signature_cipher(format: &Value) -> Result<SignatureCipher, String> {
    let (url, sig, sp) = extract_cipher(format)?;
    Ok(SignatureCipher {
        url,
        s: sig.unwrap_or_default(),
        sp,
    })
}

/// The first percent-decoded value of query param `key` in `url`, if any.
pub fn query_param(url: &str, key: &str) -> Option<String> {
    url.split(['?', '&']).find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == key).then(|| pct_decode(v))
    })
}

/// Replace the first `key=old` occurrence with `key=new` (values raw/undecoded
/// in the URL). `n` and the solved `n` are URL-safe base64, so no
/// re-encoding is needed.
pub fn replace_query_value(url: &str, key: &str, old: &str, new: &str) -> String {
    url.replacen(&format!("{key}={old}"), &format!("{key}={new}"), 1)
}

/// Percent-decode `%XX` sequences and map `+` to a space (Kopuz `pct_decode`).
/// Invalid or trailing `%` sequences are passed through literally.
pub fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => match u8::from_str_radix(&s[i + 1..i + 3], 16) {
                Ok(h) => {
                    out.push(h);
                    i += 3;
                }
                Err(_) => {
                    out.push(b'%');
                    i += 1;
                }
            },
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Percent-encode every byte outside the unreserved set
/// `A-Za-z0-9-_.~` (Kopuz `pct_encode`).
pub fn pct_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// yt_dlp_ejs sets `globalThis.location = new URL(".../watch?v=yt-dlp-wins")`
/// as environment setup. Harmless in node/deno, but in a real WebView
/// `globalThis === window`, so it NAVIGATES (out to the browser). Rename the
/// write to a dummy property — the extraction passes the URL explicitly and
/// does not read `window.location`. Also applies the `PLAYER_FILTER` /
/// `KEEP_INHERITS` replacement below.
pub fn patched_core() -> String {
    CORE.replace("globalThis.location =", "globalThis.__kopuz_loc =")
        .replace(PLAYER_FILTER, KEEP_INHERITS)
}

/// `modifyPlayer`'s filter, which drops every top-level call in the player,
/// including its class inheritance calls such as `g.z(YD, g.Q)`. Players from
/// November 2026 build a kept `new YD` that needs them, and fail with
/// `a.addOnDisposeCallback is not a function`. Unfixed upstream as of 0.8.0
/// (yt-dlp/ejs#79); drop this once a refreshed solver carries the fix.
const PLAYER_FILTER: &str = r#"t.body=t.body.filter(e=>"ExpressionStatement"!==e.type||("AssignmentExpression"===e.expression.type||"Literal"===e.expression.type)),t.body}"#;

/// The same filter, also keeping top-level calls to the inheritance helper,
/// found by its shape (sets `X.prototype.constructor`) since its name changes
/// between players. Ported from yt-dlp/ejs#80.
const KEEP_INHERITS: &str = r#"t.body=function(){var k=function(x){return x&&"Identifier"===x.type?x.name:x&&"MemberExpression"===x.type&&!x.computed&&"Identifier"===x.property.type?k(x.object)+"."+x.property.name:null},h=null;for(var s of t.body){if("ExpressionStatement"!==s.type||"AssignmentExpression"!==s.expression.type||"="!==s.expression.operator||"FunctionExpression"!==s.expression.right.type||2!==s.expression.right.params.length)continue;if(s.expression.right.body.body.some(function(q){var l="ExpressionStatement"===q.type&&"AssignmentExpression"===q.expression.type&&q.expression.left;return l&&"MemberExpression"===l.type&&!l.computed&&"Identifier"===l.property.type&&"constructor"===l.property.name&&"MemberExpression"===l.object.type&&!l.object.computed&&"Identifier"===l.object.property.type&&"prototype"===l.object.property.name})&&(h=k(s.expression.left)))break}return t.body.filter(e=>"ExpressionStatement"!==e.type||("AssignmentExpression"===e.expression.type||null!==h&&"CallExpression"===e.expression.type&&k(e.expression.callee)===h||"Literal"===e.expression.type))}(),t.body}"#;

/// The vendored solver itself (`lib` + `jsc`), with no player attached. A
/// persistent engine runs this once at isolate boot (via
/// [`standalone_program`]'s prefix); the Android sandbox evaluates
/// [`solver_bootstrap`] + player extraction in one script.
pub fn solver_bootstrap() -> String {
    format!("{LIB}\nObject.assign(globalThis, lib);\n{}", patched_core())
}

/// Identity of a `base.js` revision, used to tell whether the copy installed
/// in the isolate is still the one being solved against.
pub fn player_id(base_js: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    base_js.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Extract `base.js`'s `n`/`sig` transforms once and park them on the
/// isolate's global. Preprocessing parses ~2.5 MB of obfuscated JS into an
/// AST and regenerates it, so this must not run per track. The program's
/// completion value is `"ok"` (the trailing IIFE returns it); it does not
/// depend on `print`.
pub fn install_program(base_js: &str, id: &str) -> Result<String, String> {
    let player_json =
        serde_json::to_string(base_js).map_err(|e| format!("encode player js: {e}"))?;
    let id_json = serde_json::to_string(id).map_err(|e| format!("encode player id: {e}"))?;
    Ok(format!(
        "(function(){{var o=jsc({{type:'player',player:{player_json},requests:[],output_preprocessed:true}});var r={{n:null,sig:null}};Function('_result',o.preprocessed_player)(r);globalThis.__kopuz_fns=r;globalThis.__kopuz_pid={id_json};return \"ok\";}})()"
    ))
}

/// Solve `requests` with the already-installed transforms. The completion
/// value is the same `responses` JSON shape `jsc` returns, so [`lookup`]
/// reads either identically — or [`CACHE_MISS`] when no matching player is
/// installed. Does not depend on `print`.
pub fn fast_program(id: &str, requests: &[Value]) -> Result<String, String> {
    let requests_json =
        serde_json::to_string(requests).map_err(|e| format!("encode solver requests: {e}"))?;
    let id_json = serde_json::to_string(id).map_err(|e| format!("encode player id: {e}"))?;
    Ok(format!(
        "(function(){{if(globalThis.__kopuz_pid!=={id_json}||!globalThis.__kopuz_fns){{return '{CACHE_MISS}';}}var reqs={requests_json},out=[];for(var i=0;i<reqs.length;i++){{var f=globalThis.__kopuz_fns[reqs[i].type];if(!f){{return '{CACHE_MISS}';}}var d={{}},cs=reqs[i].challenges;for(var j=0;j<cs.length;j++){{d[cs[j]]=f(cs[j]);}}out.push({{type:'result',data:d}});}}return JSON.stringify(out);}})()"
    ))
}

/// The original one-shot program: solver, player and requests all inline.
/// Used by engines that keep no state between runs, and as the fallback
/// whenever the cached fast path does not work out. The completion value is
/// `JSON.stringify(o.responses)` (the trailing IIFE returns it); the solver
/// bootstrap is prepended so the program is self-contained.
pub fn standalone_program(base_js: &str, requests: &[Value]) -> Result<String, String> {
    let data = json!({ "type": "player", "player": base_js, "requests": requests });
    let data_json = serde_json::to_string(&data).map_err(|e| format!("encode solver data: {e}"))?;
    Ok(format!(
        "{}\n(function(){{var o=jsc({data_json});return JSON.stringify(o.responses);}})()",
        solver_bootstrap()
    ))
}

/// Parse the solver's completion value (or, for stdout-based engines, the
/// last JSON-array line of the output) into the `responses` array. A bare
/// [`CACHE_MISS`] value is an error naming the miss, not a parse failure. A
/// JSON-encoded string wrapping the output is unwrapped once, for engines
/// that hand back an encoded result.
pub fn parse_responses(output: &str) -> Result<Value, String> {
    let trimmed = output.trim();
    let unwrapped;
    let candidate = if trimmed.starts_with('"') {
        match serde_json::from_str::<String>(trimmed) {
            Ok(inner) => {
                unwrapped = inner;
                unwrapped.trim()
            }
            Err(_) => trimmed,
        }
    } else {
        trimmed
    };
    if candidate == CACHE_MISS {
        return Err(format!(
            "solver cache miss ({CACHE_MISS}); install the player first"
        ));
    }
    let line = candidate
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with('['))
        .unwrap_or(candidate);
    serde_json::from_str(line).map_err(|e| {
        let head: String = output.chars().take(160).collect();
        format!("solver output parse ({e}); got: {head}")
    })
}

/// Pull a solved value out of the `responses` array by its input key. Each
/// response is `{type:"result", data:{ "<input>": "<output>" }}`.
pub fn lookup(responses: &Value, key: &str) -> Option<String> {
    responses.as_array()?.iter().find_map(|r| {
        r.pointer("/data")?
            .as_object()?
            .get(key)
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
    })
}

/// Build the solver request list for one stream URL: a `{type:"n"}` request
/// when the URL carries an `n` throttle param, then a `{type:"sig"}` request
/// when a scrambled signature `sig` is present (and non-empty).
pub fn solver_requests(url: &str, sig: Option<&str>) -> Vec<Value> {
    let mut requests = Vec::new();
    if let Some(n) = query_param(url, "n") {
        requests.push(json!({ "type": "n", "challenges": [n] }));
    }
    if let Some(s) = sig.filter(|s| !s.is_empty()) {
        requests.push(json!({ "type": "sig", "challenges": [s] }));
    }
    requests
}

/// Build the playable URL for one split cipher from the solver's
/// `responses`: apply the solved `n` (when the response carries one) via
/// [`replace_query_value`], then append `&{sp}={pct_encode(sig)}` for a
/// solved signature. A missing signature result is an error (Kopuz
/// behaviour); a missing `n` result leaves the throttled `n` in place, also
/// as in Kopuz — callers that cannot tolerate that should check
/// [`lookup`] themselves. With nothing to solve, returns the URL untouched.
pub fn deciphered_url(cipher: &SignatureCipher, responses: &Value) -> Result<String, String> {
    let mut url = cipher.url.clone();
    if let Some(old) = query_param(&url, "n")
        && let Some(new) = lookup(responses, &old)
    {
        url = replace_query_value(&url, "n", &old, &new);
    }
    if cipher.has_signature() {
        let solved = lookup(responses, &cipher.s).ok_or("signature solve produced no result")?;
        url.push_str(&format!("&{}={}", cipher.sp, pct_encode(&solved)));
    }
    Ok(url)
}

/// [`deciphered_url`] for a raw `adaptiveFormats[]` entry: splits its
/// `signatureCipher`/`url` first (see [`split_signature_cipher`]).
pub fn deciphered_url_for_format(format: &Value, responses: &Value) -> Result<String, String> {
    let cipher = split_signature_cipher(format)?;
    deciphered_url(&cipher, responses)
}

/// The slice of `haystack` between the first `start` marker and the next
/// `end` marker after it.
pub fn str_between<'a>(haystack: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let i = haystack.find(start)? + start.len();
    let rest = &haystack[i..];
    let j = rest.find(end)?;
    Some(&rest[..j])
}

/// Pin a player URL to the `player_ias` variant (the build the solver's
/// extraction is verified against). Absolute URLs without a player id pass
/// through; other relative paths are rooted at youtube.com.
pub fn pinned_player_url(raw: &str) -> String {
    match str_between(raw, "/s/player/", "/") {
        Some(id) if !id.is_empty() => {
            format!("https://www.youtube.com/s/player/{id}/player_ias.vflset/en_US/base.js")
        }
        _ if raw.starts_with("http") => raw.to_string(),
        _ => format!("https://www.youtube.com{raw}"),
    }
}

/// Extract and pin the player `base.js` URL from a watch page's `"jsUrl"`
/// field (unescaping `\/` sequences, then applying [`pinned_player_url`]).
pub fn extract_player_js_url(watch_page: &str) -> Option<String> {
    let raw = str_between(watch_page, "\"jsUrl\":\"", "\"")?.replace("\\/", "/");
    Some(pinned_player_url(&raw))
}

/// Extract the `signatureTimestamp` embedded in player `base.js` (the value
/// must match the `base.js` being solved against, so both are fetched and
/// cached/refreshed together by the caller).
pub fn extract_signature_timestamp(base_js: &str) -> Option<u64> {
    base_js
        .split("signatureTimestamp:")
        .nth(1)
        .and_then(|s| {
            s.split(|c: char| !c.is_ascii_digit())
                .find(|x| !x.is_empty())
        })
        .and_then(|s| s.parse::<u64>().ok())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_inheritance_patch_still_finds_its_filter() {
        // A refreshed solver that moved this line would silently drop the fix.
        assert_eq!(CORE.matches(PLAYER_FILTER).count(), 1);
        let core = patched_core();
        assert!(!core.contains(PLAYER_FILTER));
        assert_eq!(core.matches(KEEP_INHERITS).count(), 1);
        // The location write is renamed away (would navigate in a WebView).
        assert!(!core.contains("globalThis.location ="));
        assert!(core.contains("globalThis.__kopuz_loc ="));
    }

    #[test]
    fn pct_roundtrip() {
        assert_eq!(pct_decode("a%3Db%2Fc"), "a=b/c");
        assert_eq!(pct_decode("hello%20world"), "hello world");
        assert_eq!(pct_encode("a=b/c+d"), "a%3Db%2Fc%2Bd");

        assert_eq!(pct_encode("Ab9-_.~"), "Ab9-_.~");
        // '+' decodes to space; malformed escapes pass through literally.
        assert_eq!(pct_decode("a+b"), "a b");
        assert_eq!(pct_decode("%zz"), "%zz");
        assert_eq!(pct_decode("100%"), "100%");
        assert_eq!(pct_decode("%2"), "%2");
    }

    #[test]
    fn extract_signature_cipher() {
        let f = json!({
            "signatureCipher": "s=SCRAMBLED&sp=sig&url=https%3A%2F%2Fr1.googlevideo.com%2Fvideoplayback%3Fn%3DTOKEN"
        });
        let (url, sig, sp) = extract_cipher(&f).unwrap();
        assert_eq!(sig.as_deref(), Some("SCRAMBLED"));
        assert_eq!(sp, "sig");
        assert_eq!(url, "https://r1.googlevideo.com/videoplayback?n=TOKEN");
        assert_eq!(query_param(&url, "n").as_deref(), Some("TOKEN"));

        let cipher = split_signature_cipher(&f).unwrap();
        assert_eq!(cipher.s, "SCRAMBLED");
        assert_eq!(cipher.sp, "sig");
        assert_eq!(cipher.url, url);
        assert!(cipher.has_signature());
        assert!(cipher.needs_n());
    }

    #[test]
    fn extract_plain_url() {
        let f = json!({ "url": "https://r1.googlevideo.com/videoplayback?n=TOKEN" });
        let (url, sig, _) = extract_cipher(&f).unwrap();
        assert!(sig.is_none());
        assert_eq!(query_param(&url, "n").as_deref(), Some("TOKEN"));

        let cipher = split_signature_cipher(&f).unwrap();
        assert_eq!(cipher.s, "");
        assert!(!cipher.has_signature());
        assert!(cipher.needs_n());
    }

    #[test]
    fn cipher_splitting_decodes_percent_encoded_values() {
        let f = json!({
            "signatureCipher": "s=a%3Db%26c&sp=signature&url=https%3A%2F%2Fr1.googlevideo.com%2Fv%3Fx%3D1%26n%3DN"
        });
        let cipher = split_signature_cipher(&f).unwrap();
        assert_eq!(cipher.s, "a=b&c");
        assert_eq!(cipher.sp, "signature");
        assert_eq!(cipher.url, "https://r1.googlevideo.com/v?x=1&n=N");
        assert_eq!(query_param(&cipher.url, "n").as_deref(), Some("N"));
    }

    #[test]
    fn split_signature_cipher_rejects_missing_url_and_missing_fields() {
        let no_url = json!({ "signatureCipher": "s=abc&sp=sig" });
        assert_eq!(
            split_signature_cipher(&no_url).unwrap_err(),
            "signatureCipher missing url"
        );
        let neither = json!({ "itag": 251 });
        assert_eq!(
            split_signature_cipher(&neither).unwrap_err(),
            "format has neither signatureCipher nor url"
        );
    }

    #[test]
    fn replace_n_and_lookup() {
        let url = "https://r1.googlevideo.com/videoplayback?n=OLD&mime=audio";
        assert_eq!(
            replace_query_value(url, "n", "OLD", "NEW"),
            "https://r1.googlevideo.com/videoplayback?n=NEW&mime=audio"
        );
        let responses = json!([
            { "type": "result", "data": { "OLD": "NEW" } },
            { "type": "result", "data": { "SCRAMBLED": "UNSCRAMBLED" } }
        ]);
        assert_eq!(lookup(&responses, "OLD").as_deref(), Some("NEW"));
        assert_eq!(
            lookup(&responses, "SCRAMBLED").as_deref(),
            Some("UNSCRAMBLED")
        );
        assert_eq!(lookup(&responses, "MISSING"), None);
    }

    #[test]
    fn solver_requests_lists_n_then_sig() {
        let url = "https://r1.googlevideo.com/videoplayback?n=TOKEN&itag=251";
        assert_eq!(
            solver_requests(url, Some("SCRAMBLED")),
            vec![
                json!({ "type": "n", "challenges": ["TOKEN"] }),
                json!({ "type": "sig", "challenges": ["SCRAMBLED"] }),
            ]
        );
        // Plain URL with no throttle param: nothing to solve.
        assert!(solver_requests("https://r1.googlevideo.com/v?itag=251", None).is_empty());
        // Empty signature is not a challenge.
        assert_eq!(
            solver_requests(url, Some("")),
            vec![json!({ "type": "n", "challenges": ["TOKEN"] })]
        );
        // The SignatureCipher convenience method agrees.
        let cipher = SignatureCipher {
            url: url.to_owned(),
            s: "SCRAMBLED".to_owned(),
            sp: "sig".to_owned(),
        };
        assert_eq!(
            cipher.solver_requests(),
            solver_requests(url, Some("SCRAMBLED"))
        );
    }

    #[test]
    fn deciphered_url_replaces_n_and_appends_encoded_sig() {
        let cipher = SignatureCipher {
            url: "https://r1.googlevideo.com/videoplayback?n=OLDN&itag=251".to_owned(),
            s: "SCRAMBLED".to_owned(),
            sp: "sig".to_owned(),
        };
        let responses = json!([
            { "type": "result", "data": { "OLDN": "NEWN" } },
            { "type": "result", "data": { "SCRAMBLED": "UN+SCRAMBLED/with=" } }
        ]);
        assert_eq!(
            deciphered_url(&cipher, &responses).unwrap(),
            "https://r1.googlevideo.com/videoplayback?n=NEWN&itag=251&sig=UN%2BSCRAMBLED%2Fwith%3D"
        );

        // Custom sp name is honoured.
        let cipher = SignatureCipher {
            sp: "signature".into(),
            ..cipher
        };
        assert!(
            deciphered_url(&cipher, &responses)
                .unwrap()
                .ends_with("&signature=UN%2BSCRAMBLED%2Fwith%3D")
        );

        // For-format convenience splits first.
        let format = json!({
            "signatureCipher": "s=SCRAMBLED&sp=sig&url=https%3A%2F%2Fr1.googlevideo.com%2Fvideoplayback%3Fn%3DOLDN"
        });
        assert_eq!(
            deciphered_url_for_format(&format, &responses).unwrap(),
            "https://r1.googlevideo.com/videoplayback?n=NEWN&sig=UN%2BSCRAMBLED%2Fwith%3D"
        );
    }

    #[test]
    fn deciphered_url_plain_n_only_and_missing_sig_result() {
        // Plain format: solved n replaces, no sig is appended.
        let cipher = SignatureCipher {
            url: "https://r1.googlevideo.com/videoplayback?n=OLD&itag=140".to_owned(),
            s: String::new(),
            sp: "sig".to_owned(),
        };
        let responses = json!([{ "type": "result", "data": { "OLD": "NEW" } }]);
        assert_eq!(
            deciphered_url(&cipher, &responses).unwrap(),
            "https://r1.googlevideo.com/videoplayback?n=NEW&itag=140"
        );
        // Nothing to solve: URL untouched.
        let plain = SignatureCipher {
            url: "https://r1.googlevideo.com/videoplayback?itag=140".to_owned(),
            s: String::new(),
            sp: "sig".to_owned(),
        };
        assert_eq!(deciphered_url(&plain, &json!([])).unwrap(), plain.url);
        // A signature with no solved result is an error, never a bare append.
        let signed = SignatureCipher {
            s: "SCRAMBLED".into(),
            ..plain
        };
        assert_eq!(
            deciphered_url(&signed, &json!([])).unwrap_err(),
            "signature solve produced no result"
        );
    }

    #[test]
    fn programs_end_with_a_returning_expression_and_need_no_print() {
        let requests = vec![json!({ "type": "n", "challenges": ["TOKEN"] })];

        let install = install_program("var player;", "abc123").unwrap();
        assert!(install.trim_end().ends_with("})()"), "{install}");
        assert!(install.contains("return \"ok\""), "{install}");
        assert!(!install.contains("print("), "{install}");

        let fast = fast_program("abc123", &requests).unwrap();
        assert!(fast.trim_end().ends_with("})()"), "{fast}");
        assert!(fast.contains("return JSON.stringify(out)"), "{fast}");
        assert!(fast.contains(CACHE_MISS), "{fast}");
        assert!(!fast.contains("print("), "{fast}");
        assert!(!fast.contains("console.log"), "{fast}");

        let standalone = standalone_program("var player;", &requests).unwrap();
        assert!(standalone.trim_end().ends_with("})()"));
        assert!(standalone.contains("return JSON.stringify(o.responses)"));
        // The wrapper we append (after the bootstrap) needs no print/stdout.
        let wrapper = standalone
            .rsplit("\n(function(){")
            .next()
            .unwrap_or_default();
        assert!(!wrapper.contains("print("), "{wrapper}");
        assert!(wrapper.starts_with("var o=jsc("), "{wrapper}");
    }

    #[test]
    fn parse_responses_reads_completion_values() {
        let json_text = r#"[{"type":"result","data":{"OLD":"NEW"}}]"#;
        assert_eq!(
            lookup(&parse_responses(json_text).unwrap(), "OLD").as_deref(),
            Some("NEW")
        );
        // Stdout-style multi-line output: the last JSON-array line wins.
        let noisy = format!("solver log line\n{json_text}\n");
        assert_eq!(
            lookup(&parse_responses(&noisy).unwrap(), "OLD").as_deref(),
            Some("NEW")
        );
        // A JSON-encoded string wrapping the result unwraps once.
        let encoded = serde_json::to_string(json_text).unwrap();
        assert_eq!(
            lookup(&parse_responses(&encoded).unwrap(), "OLD").as_deref(),
            Some("NEW")
        );
        // Cache miss and garbage are errors, with the miss named.
        assert!(
            parse_responses(CACHE_MISS)
                .unwrap_err()
                .contains(CACHE_MISS)
        );
        assert!(
            parse_responses("not json")
                .unwrap_err()
                .contains("solver output parse")
        );
    }

    #[test]
    fn player_id_is_stable_and_input_sensitive() {
        assert_eq!(player_id("var a;"), player_id("var a;"));
        assert_ne!(player_id("var a;"), player_id("var b;"));
        let id = player_id("var a;");
        assert_eq!(id.len(), 16);
        assert!(id.bytes().all(|b| b.is_ascii_hexdigit()));
    }

    #[test]
    fn player_url_is_pinned_to_the_ias_variant() {
        let pinned = "https://www.youtube.com/s/player/6b3d0364/player_ias.vflset/en_US/base.js";
        assert_eq!(
            pinned_player_url("/s/player/6b3d0364/player_es6_tcl.vflset/en_US/base.js"),
            pinned
        );
        assert_eq!(
            pinned_player_url(
                "https://www.youtube.com/s/player/6b3d0364/player_es6.vflset/en_US/base.js"
            ),
            pinned
        );
        assert_eq!(
            pinned_player_url("/yts/jsbin/base.js"),
            "https://www.youtube.com/yts/jsbin/base.js"
        );
        assert_eq!(
            pinned_player_url("https://cdn.example.com/base.js"),
            "https://cdn.example.com/base.js"
        );
    }

    #[test]
    fn str_between_basic() {
        assert_eq!(
            str_between(r#"x"jsUrl":"/s/player/abc/base.js"y"#, "\"jsUrl\":\"", "\""),
            Some("/s/player/abc/base.js")
        );
        assert_eq!(str_between("nothing here", "\"jsUrl\":\"", "\""), None);
    }

    #[test]
    fn js_url_extraction_from_a_watch_page_pins_the_ias_variant() {
        let watch =
            r#"{"jsUrl":"\/s\/player\/6b3d0364\/player_es6_tcl.vflset\/en_US\/base.js","other":1}"#;
        assert_eq!(
            extract_player_js_url(watch).as_deref(),
            Some("https://www.youtube.com/s/player/6b3d0364/player_ias.vflset/en_US/base.js")
        );
        assert_eq!(extract_player_js_url("<html>no player</html>"), None);
    }

    #[test]
    fn signature_timestamp_extraction_from_base_js() {
        assert_eq!(
            extract_signature_timestamp("var x={signatureTimestamp:12345,foo:1};"),
            Some(12345)
        );
        assert_eq!(
            extract_signature_timestamp("signatureTimestamp: 98765}"),
            Some(98765)
        );
        assert_eq!(extract_signature_timestamp("var x={};"), None);
    }
}
