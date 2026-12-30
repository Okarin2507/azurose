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

/// Replace the first query parameter whose exact key equals `key` (bounded by `?` or `&`,
/// optionally matching percent-decoded `old` if non-empty) with `key={pct_encode(new)}`.
/// Preserves all other query parameters, fragment, and ordering untouched.
pub fn replace_query_value(url: &str, key: &str, _old: &str, new: &str) -> String {
    let Some(q_idx) = url.find('?') else {
        return url.to_owned();
    };
    let (base, rest) = url.split_at(q_idx + 1);
    let (query, frag) = match rest.find('#') {
        Some(f) => (&rest[..f], &rest[f..]),
        None => (rest, ""),
    };
    let encoded = pct_encode(new);
    let mut out = String::with_capacity(url.len() + encoded.len());
    out.push_str(base);
    let mut replaced = false;
    for (i, part) in query.split('&').enumerate() {
        if i > 0 {
            out.push('&');
        }
        if !replaced
            && let Some((k, _v)) = part.split_once('=')
            && k == key
        {
            out.push_str(key);
            out.push('=');
            out.push_str(&encoded);
            replaced = true;
        } else {
            out.push_str(part);
        }
    }
    out.push_str(frag);
    out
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

/// Cache format version for persisted preprocessed player scripts. Bump whenever
/// the vendored solver scripts or [`install_preprocessed_program`] contract change.
pub const PREPROCESSED_CACHE_VERSION: u32 = 1;

/// Extract `base.js`'s `n`/`sig` transforms once, park them on the isolate's
/// global, and return the standalone `preprocessed_player` snippet so callers
/// can persist it across restarts and skip the 2.5 MB AST pass next launch.
pub fn extract_preprocessed_program(base_js: &str, id: &str) -> Result<String, String> {
    let player_json =
        serde_json::to_string(base_js).map_err(|e| format!("encode player js: {e}"))?;
    let id_json = serde_json::to_string(id).map_err(|e| format!("encode player id: {e}"))?;
    Ok(format!(
        "(function(){{var o=jsc({{type:'player',player:{player_json},requests:[],output_preprocessed:true}});var p=o.preprocessed_player;if(typeof p!=='string'||!p){{return '';}}var r={{n:null,sig:null}};Function('_result',p)(r);globalThis.__kopuz_fns=r;globalThis.__kopuz_pid={id_json};return p;}})()"
    ))
}

/// Install an already-preprocessed player snippet directly without loading
/// `lib.min.js`/`core.min.js` or parsing `base.js`. Returns `"ok"` on success
/// or `""` if the snippet did not expose at least one transform function.
pub fn install_preprocessed_program(preprocessed_js: &str, id: &str) -> Result<String, String> {
    let pre_json = serde_json::to_string(preprocessed_js)
        .map_err(|e| format!("encode preprocessed player: {e}"))?;
    let id_json = serde_json::to_string(id).map_err(|e| format!("encode player id: {e}"))?;
    Ok(format!(
        "(function(){{var r={{n:null,sig:null}};Function('_result',{pre_json})(r);if(!r.n&&!r.sig){{return '';}}globalThis.__kopuz_fns=r;globalThis.__kopuz_pid={id_json};return \"ok\";}})()"
    ))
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
mod tests;
