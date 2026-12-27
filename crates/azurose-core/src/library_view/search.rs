//! Unicode text keys, word-AND matching and library search.
//!
//! Search and the library filters share one folding rule (GAP-C1, UX-D17): case, diacritics and
//! compatibility forms (full-width Latin, half-width katakana) do not distinguish a match, and
//! hiragana and katakana fold to one form (owner decision 2026-12-13: `さくら` matches `サクラ`).
//! Kanji and romaji are never transliterated. Thai, Arabic and other non-Latin marks stay
//! significant: stripping them would conflate different words, so only Latin diacritics are
//! removed.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::models::{Album, ArtistSummary, UNKNOWN_ARTIST};

/// Case-, diacritic- and compatibility-insensitive text key.
///
/// The input is first normalized with NFKC, which folds full-width Latin (`ＢＥＹＯＮＣＥ`), maps
/// half-width katakana to their full-width forms and composes sequences. The result is lowercased;
/// Latin characters are then decomposed (NFKD) and their combining marks dropped, hiragana is
/// mapped to katakana (`さくら` → `サクラ`), and every other non-Latin character is kept verbatim,
/// so Japanese dakuten/handakuten and Thai vowels stay significant. Kanji and romaji are never
/// transliterated. A small table folds Latin letters that have no decomposition (`đ` → `d`,
/// `ø` → `o`, …).
pub fn fold(s: &str) -> String {
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    let normalized: String = s.nfkc().collect();
    let lowered = normalized.to_lowercase();
    let mut out = String::with_capacity(lowered.len());
    let mut after_latin = false;
    for c in lowered.chars() {
        if is_combining_mark(c) {
            // A mark left by lowercasing (`İ` → `i` + U+0307) belongs to the Latin base and is
            // dropped; a non-Latin mark (Thai, Arabic, Japanese) stays significant. Keep
            // `after_latin` set so a stacked second mark is dropped too.
            if !after_latin {
                out.push(c);
            }
            continue;
        }
        if c.is_ascii() {
            out.push(c);
            after_latin = true;
            continue;
        }
        if !is_latin(c) {
            out.push(kana_fold(c));
            after_latin = false;
            continue;
        }
        if let Some(replacement) = latin_lookup(c) {
            out.push_str(replacement);
            after_latin = true;
            continue;
        }
        for part in c.to_string().nfkd() {
            if !is_combining_mark(part) {
                out.push(part);
            }
        }
        after_latin = true;
    }
    out
}

/// Hiragana and katakana are one script for matching (owner decision 2026-12-13); NFKC has already
/// widened half-width katakana, so only the Hiragana → Katakana step is left. Kanji and romaji are
/// untouched.
fn kana_fold(c: char) -> char {
    match c {
        '\u{3041}'..='\u{3096}' => char::from_u32(c as u32 + 0x60).unwrap_or(c),
        '\u{309d}' => '\u{30fd}',
        '\u{309e}' => '\u{30fe}',
        _ => c,
    }
}

/// Whether `c` belongs to a Latin script block this module folds.
fn is_latin(c: char) -> bool {
    matches!(
        c,
        '\u{00c0}'..='\u{024f}'   // Latin-1 Supplement letters + Latin Extended-A/B
            | '\u{1e00}'..='\u{1eff}' // Latin Extended Additional (Vietnamese)
            | '\u{2c60}'..='\u{2c7f}' // Latin Extended-C
            | '\u{a720}'..='\u{a7ff}' // Latin Extended-D
            | '\u{ab30}'..='\u{ab6f}' // Latin Extended-E
            | '\u{fb00}'..='\u{fb06}' // Latin ligatures
    )
}

/// Latin letters with no canonical decomposition, folded to their closest ASCII spelling.
fn latin_lookup(c: char) -> Option<&'static str> {
    Some(match c {
        'ß' => "ss",
        'æ' => "ae",
        'œ' => "oe",
        'ø' => "o",
        'đ' | 'ð' => "d",
        'þ' => "th",
        'ł' => "l",
        'ħ' => "h",
        'ŧ' => "t",
        'ı' => "i",
        'ĸ' => "k",
        'ŋ' => "n",
        'ſ' => "s",
        'ƒ' => "f",
        'ĳ' => "ij",
        'ǆ' => "dz",
        'ǉ' => "lj",
        'ǌ' => "nj",
        _ => return None,
    })
}

/// The folded terms of a query: every whitespace-separated word must match (AND, GAP-C1).
pub fn folded_terms(query: &str) -> Vec<String> {
    fold(query)
        .split_whitespace()
        .map(ToOwned::to_owned)
        .collect()
}

/// Whether every term occurs in at least one field (substring match, case already folded).
///
/// An empty term list matches everything, which is how "no text filter" is expressed. The fields
/// must already be [`fold`]ed; each term may match a different field.
pub fn matches_terms(terms: &[String], fields: &[&str]) -> bool {
    terms
        .iter()
        .all(|term| fields.iter().any(|field| field.contains(term.as_str())))
}

/// Whether `haystack` contains `folded_needle` (already [`fold`]ed), ignoring case and diacritics.
/// ASCII text — the common case — is matched in place without allocating.
pub fn contains_folded(haystack: &str, folded_needle: &str) -> bool {
    if folded_needle.is_empty() {
        return true;
    }
    if haystack.is_ascii() && folded_needle.is_ascii() {
        let (h, n) = (haystack.as_bytes(), folded_needle.as_bytes());
        return h.len() >= n.len() && h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n));
    }
    fold(haystack).contains(folded_needle)
}

/// The 1.0 artist identity key: Unicode lowercase only.
///
/// Artist identity is deliberately *not* diacritic- or kana-folded: artist pictures
/// (`artists/{a_,c_}<sha256(key)>.jpg`), `misses.json` and the artist page key all depend on the
/// exact 1.0 key, and `さくら`/`サクラ` or `Beyonce`/`Beyoncé` stay distinct artists. This matches
/// `legacy/desktop-iced/src/playback/library_view.rs` and
/// `legacy/android/rust/azurose-core/src/library_view.rs`, whose `fold` was `to_lowercase`. Search
/// and sort use [`fold`] instead.
pub(super) fn identity_fold(s: &str) -> String {
    s.to_lowercase()
}

/// The artist key an artist page is opened with (1.0 identity, `to_lowercase`).
pub fn artist_key(name: &str) -> String {
    let trimmed = name.trim();
    identity_fold(if trimmed.is_empty() {
        UNKNOWN_ARTIST
    } else {
        trimmed
    })
}

/// The single-artist page key for one raw credit: `Some(key)` when
/// [`split_artists`](crate::split_artists) yields exactly one part
/// (preserved band names stay whole), `None` for a collaboration credit,
/// and the unknown-artist key for an empty credit. Hosts send this back
/// unchanged and never rebuild it from the name (WP5.12 round 1).
pub fn single_artist_key(artist: &str) -> Option<String> {
    match crate::split_artists(artist).as_slice() {
        [only] => Some(artist_key(only)),
        [] => Some(artist_key("")),
        _ => None,
    }
}

/// SEARCH, ALBUMS: albums whose name or artist matches every query word (already folded).
pub fn search_albums(albums: &[Album], q: &str) -> Vec<usize> {
    let terms = folded_terms(q);
    albums
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            matches_terms(&terms, &[fold(&a.name).as_str(), fold(&a.artist).as_str()])
        })
        .map(|(i, _)| i)
        .collect()
}

/// SEARCH, ARTISTS: artists whose name matches every query word (already folded), by name.
pub fn search_artists(artists: &[ArtistSummary], q: &str) -> Vec<usize> {
    let terms = folded_terms(q);
    let mut idx: Vec<usize> = artists
        .iter()
        .enumerate()
        .filter(|(_, a)| matches_terms(&terms, &[fold(&a.name).as_str()]))
        .map(|(i, _)| i)
        .collect();
    idx.sort_by_cached_key(|&i| fold(&artists[i].name));
    idx
}
