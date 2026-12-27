//! On-disk listen history: `<app_dir>/listens/<year>.jsonl`, one JSON object per line.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::{Listen, ListenSource, norm_key, time};
use crate::models::split_artists;
use crate::paths::CoverPaths;

/// Window within which the same song from two different sources counts as one listen.
const CROSS_SOURCE_WINDOW_MS: i64 = 300_000;
/// Window within which the same song from the same source counts as one listen.
const SAME_SOURCE_WINDOW_MS: i64 = 1_000;

#[derive(Debug, Clone, Default)]
pub struct ListenStore {
    /// Keyed by **UTC** calendar year (so a file never moves with the machine's time zone);
    /// each Vec is sorted by `ts` and shared via `Arc` so cloning `ListenStore` only bumps
    /// refcounts and `Arc::make_mut` clones only mutated years.
    years: BTreeMap<i32, Arc<Vec<Listen>>>,
    /// Per year: valid-JSON lines that did not parse as a [`Listen`] (e.g. an unknown `Src`
    /// written by a newer build). They are written back verbatim by `save_years`.
    raw: BTreeMap<i32, Arc<Vec<String>>>,
    /// Years whose file could not be read (I/O error); `save_years` never rewrites them.
    poisoned: BTreeSet<i32>,
    version: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MergeReport {
    pub added: usize,
    pub duplicates: usize,
    /// Years whose files need rewriting.
    pub years: Vec<i32>,
}

/// Store bucket (and file name) of a timestamp: the UTC calendar year.
fn year_of(ts: i64) -> i32 {
    time::civil_from_days(ts.div_euclid(86_400_000)).0
}

fn first_artist_key(artist: &str) -> String {
    match split_artists(artist).first() {
        Some(first) => norm_key(first),
        None => norm_key(artist),
    }
}

fn year_file(dir: &Path, year: i32) -> PathBuf {
    dir.join(format!("{year}.jsonl"))
}

/// One year file's bytes: a JSON line per listen, then lines this build could not parse.
fn year_lines(listens: &[Listen], raw: &[String]) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(listens.len() * 120);
    for l in listens {
        serde_json::to_writer(&mut bytes, l).map_err(io::Error::other)?;
        bytes.push(b'\n');
    }
    for r in raw {
        bytes.extend_from_slice(r.as_bytes());
        bytes.push(b'\n');
    }
    Ok(bytes)
}

/// Parses one year file's text (a JSONL backup entry or an on-disk file): `(listens, unparsed
/// valid-JSON lines, torn/garbage lines dropped)`.
pub fn parse_year_lines(text: &str) -> (Vec<Listen>, Vec<String>, usize) {
    let mut listens = Vec::new();
    let mut raw = Vec::new();
    let mut dropped = 0;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match serde_json::from_str::<Listen>(line) {
            Ok(l) => listens.push(l),
            Err(_) => {
                if serde_json::from_str::<serde::de::IgnoredAny>(line).is_ok() {
                    raw.push(line.to_owned());
                } else {
                    dropped += 1;
                }
            }
        }
    }
    (listens, raw, dropped)
}

fn year_backup(dir: &Path, year: i32) -> PathBuf {
    dir.join(format!("{year}.jsonl.bak"))
}

impl ListenStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn dir() -> PathBuf {
        CoverPaths::app_dir().join("listens")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::dir())
    }

    pub fn load_from(dir: &Path) -> Self {
        let mut store = Self::new();
        let Ok(rd) = fs::read_dir(dir) else {
            return store;
        };
        let mut years_buf: BTreeMap<i32, Vec<Listen>> = BTreeMap::new();
        let mut raw_buf: BTreeMap<i32, Vec<String>> = BTreeMap::new();
        let mut line_buf: Vec<u8> = Vec::new();
        for entry in rd.flatten() {
            let path = entry.path();
            // Only `<digits>.jsonl`; `.bak` / `.tmp` siblings are ignored.
            let Some(file_year) = path
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_suffix(".jsonl"))
                .filter(|stem| !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|stem| stem.parse::<i32>().ok())
            else {
                continue;
            };
            let file = match fs::File::open(&path) {
                Ok(f) => f,
                Err(e) => {
                    if e.kind() != io::ErrorKind::NotFound {
                        crate::error_log::write(
                            "listens",
                            &format!("cannot read {}: {e}", path.display()),
                        );
                        store.poisoned.insert(file_year);
                    }
                    continue;
                }
            };
            let mut reader = BufReader::with_capacity(64 * 1024, file);
            // Stage per file so a mid-file I/O error discards partial (including cross-year)
            // entries instead of leaking them into non-poisoned year buckets.
            let mut file_listens: Vec<Listen> = Vec::new();
            let mut file_raw: Vec<String> = Vec::new();
            let mut read_ok = true;
            loop {
                line_buf.clear();
                match reader.read_until(b'\n', &mut line_buf) {
                    Ok(0) => break,
                    Ok(_) => {
                        // Lossy: a torn multi-byte tail must not discard the whole file.
                        let text = String::from_utf8_lossy(&line_buf);
                        let line = text.trim();
                        if line.is_empty() {
                            continue;
                        }
                        match serde_json::from_str::<Listen>(line) {
                            // Re-bucketed by its own (UTC) year once the whole file reads cleanly.
                            Ok(l) => file_listens.push(l),
                            // Well-formed JSON we cannot model (newer build): keep it verbatim.
                            // Torn / garbage fragments are not valid JSON and are dropped.
                            Err(_) => {
                                if serde_json::from_str::<serde::de::IgnoredAny>(line).is_ok() {
                                    file_raw.push(line.to_string());
                                }
                            }
                        }
                    }
                    Err(e) => {
                        crate::error_log::write(
                            "listens",
                            &format!("cannot read {}: {e}", path.display()),
                        );
                        store.poisoned.insert(file_year);
                        read_ok = false;
                        break;
                    }
                }
            }
            if read_ok {
                for l in file_listens {
                    years_buf.entry(year_of(l.ts)).or_default().push(l);
                }
                if !file_raw.is_empty() {
                    raw_buf.entry(file_year).or_default().extend(file_raw);
                }
            }
        }
        for (y, mut v) in years_buf {
            v.sort_by_key(|l| l.ts);
            store.years.insert(y, Arc::new(v));
        }
        for (y, v) in raw_buf {
            store.raw.insert(y, Arc::new(v));
        }
        store
    }

    pub fn len(&self) -> usize {
        self.years.values().map(|v| v.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.years.values().all(|v| v.is_empty())
    }

    /// Bumped on every mutation (cache invalidation for summaries).
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn first_ts(&self) -> Option<i64> {
        self.years.values().find_map(|v| v.first()).map(|l| l.ts)
    }

    pub fn last_ts(&self) -> Option<i64> {
        self.years
            .values()
            .rev()
            .find_map(|v| v.last())
            .map(|l| l.ts)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Listen> {
        self.years.values().flat_map(|v| v.iter())
    }

    /// Listens with `from_ms <= ts < to_ms`, chronological.
    pub fn range(&self, from_ms: i64, to_ms: i64) -> impl Iterator<Item = &Listen> {
        let bounds = (from_ms < to_ms)
            .then(|| year_of(from_ms)..=year_of(to_ms.saturating_sub(1)));
        bounds
            .into_iter()
            .flat_map(move |range| self.years.range(range))
            .flat_map(move |(_, v)| {
                let s = v.partition_point(|l| l.ts < from_ms);
                let e = v.partition_point(|l| l.ts < to_ms).max(s);
                v[s..e].iter()
            })
    }

    /// Inserts a listen keeping order; returns its year.
    pub fn push_local(&mut self, listen: Listen) -> i32 {
        let year = year_of(listen.ts);
        let v = Arc::make_mut(self.years.entry(year).or_default());
        let pos = v.partition_point(|l| l.ts <= listen.ts);
        v.insert(pos, listen);
        self.version += 1;
        year
    }

    /// Appends one JSON line to the listen's year file.
    pub fn append_to_disk(dir: &Path, listen: &Listen) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let mut line = serde_json::to_vec(listen).map_err(io::Error::other)?;
        line.push(b'\n');
        let mut f = fs::OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(year_file(dir, year_of(listen.ts)))?;
        // A torn tail (no trailing newline) must not glue onto the new line.
        let len = f.metadata()?.len();
        if len > 0 {
            let mut last = [0u8; 1];
            f.seek(SeekFrom::Start(len - 1))?;
            f.read_exact(&mut last)?;
            if last[0] != b'\n' {
                line.insert(0, b'\n');
            }
        }
        // Append mode always writes at the end, whatever the seek position.
        f.write_all(&line)
    }

    /// Existing listens in `[lo, hi]` as `(year, index)`.
    fn window(&self, lo: i64, hi: i64) -> Vec<(i32, usize)> {
        let mut out = Vec::new();
        for (&y, v) in self.years.range(year_of(lo)..=year_of(hi)) {
            let s = v.partition_point(|l| l.ts < lo);
            for (i, l) in v[s..].iter().enumerate() {
                if l.ts > hi {
                    break;
                }
                out.push((y, s + i));
            }
        }
        out
    }

    /// Merges `incoming`, skipping listens already present.
    ///
    /// Same source and same song within 1 s is always a duplicate (idempotent re-import).
    /// Across sources (within 5 min) the match is one-to-one: each existing or already
    /// accepted listen absorbs at most one incoming listen per call, the nearest in time.
    pub fn merge(&mut self, mut incoming: Vec<Listen>) -> MergeReport {
        incoming.sort_by_key(|l| l.ts);
        let mut report = MergeReport::default();
        let mut touched: Vec<i32> = Vec::new();
        // Accepted from this batch, chronological: (listen, title key, artist key, absorbed).
        let mut accepted: Vec<(Listen, String, String, bool)> = Vec::new();
        // Existing listens already absorbed by a cross-source match in this call.
        let mut absorbed: BTreeSet<(i32, usize)> = BTreeSet::new();
        let mut id_patches: Vec<(i32, usize, String)> = Vec::new();

        for l in incoming {
            let tk = norm_key(&l.title);
            let ak = first_artist_key(&l.artist);
            let matches = |o: &Listen, otk: &str, oak: &str| -> bool {
                otk == tk && oak == ak && o.ts.abs_diff(l.ts) <= CROSS_SOURCE_WINDOW_MS as u64
            };
            let same_src = |o: &Listen| o.src == l.src;
            let same_src_dup = |o: &Listen| o.ts.abs_diff(l.ts) < SAME_SOURCE_WINDOW_MS as u64;

            enum Hit {
                SameSource,
                Accepted(usize),
                Existing(i32, usize),
            }
            let mut hit: Option<Hit> = None;
            // Nearest unabsorbed cross-source candidate: (|delta|, hit).
            let mut best: Option<(u64, Hit)> = None;

            // Within the batch (scan backwards while inside the widest window).
            for (idx, (o, otk, oak, taken)) in accepted.iter().enumerate().rev() {
                if l.ts.saturating_sub(o.ts) > CROSS_SOURCE_WINDOW_MS {
                    break;
                }
                if !matches(o, otk, oak) {
                    continue;
                }
                if same_src(o) {
                    if same_src_dup(o) {
                        hit = Some(Hit::SameSource);
                        break;
                    }
                } else if !*taken {
                    let d = o.ts.abs_diff(l.ts);
                    if best.as_ref().is_none_or(|(bd, _)| d < *bd) {
                        best = Some((d, Hit::Accepted(idx)));
                    }
                }
            }
            if hit.is_none() {
                for (y, i) in self.window(
                    l.ts.saturating_sub(CROSS_SOURCE_WINDOW_MS),
                    l.ts.saturating_add(CROSS_SOURCE_WINDOW_MS),
                ) {
                    let o = &self.years[&y][i];
                    if !matches(o, &norm_key(&o.title), &first_artist_key(&o.artist)) {
                        continue;
                    }
                    if same_src(o) {
                        if same_src_dup(o) {
                            hit = Some(Hit::SameSource);
                            break;
                        }
                    } else if !absorbed.contains(&(y, i)) {
                        let d = o.ts.abs_diff(l.ts);
                        if best.as_ref().is_none_or(|(bd, _)| d < *bd) {
                            best = Some((d, Hit::Existing(y, i)));
                        }
                    }
                }
            }
            let hit = hit.or(best.map(|(_, h)| h));
            match hit {
                None => accepted.push((l, tk, ak, false)),
                Some(h) => {
                    report.duplicates += 1;
                    match h {
                        Hit::SameSource => {}
                        Hit::Accepted(idx) => accepted[idx].3 = true,
                        Hit::Existing(y, i) => {
                            absorbed.insert((y, i));
                            if self.years[&y][i].id.is_none()
                                && let Some(id) = &l.id
                            {
                                id_patches.push((y, i, id.clone()));
                            }
                        }
                    }
                }
            }
        }

        for (y, i, id) in id_patches {
            if let Some(arc) = self.years.get_mut(&y)
                && i < arc.len()
            {
                Arc::make_mut(arc)[i].id = Some(id);
                touched.push(y);
            }
        }
        report.added = accepted.len();
        for (l, ..) in accepted {
            let y = year_of(l.ts);
            Arc::make_mut(self.years.entry(y).or_default()).push(l);
            touched.push(y);
        }
        touched.sort_unstable();
        touched.dedup();
        for &y in &touched {
            if let Some(arc) = self.years.get_mut(&y)
                && !arc.is_sorted_by_key(|l| l.ts)
            {
                Arc::make_mut(arc).sort_by_key(|l| l.ts);
            }
        }
        report.years = touched;
        if !report.years.is_empty() {
            self.version += 1;
        }
        report
    }

    /// Atomically rewrites the given years' files (keeping one `.jsonl.bak`); a year with no
    /// listens and no preserved unparsed lines has its file removed. Lines this build could
    /// not parse are written back verbatim after the listens. A year whose file could not be
    /// read at load time is never rewritten; the other years are saved and an error is
    /// returned at the end.
    pub fn save_years(&self, dir: &Path, years: &[i32]) -> io::Result<()> {
        let mut skipped: Vec<i32> = Vec::new();
        for &y in years {
            if self.poisoned.contains(&y) {
                crate::error_log::write(
                    "listens",
                    &format!("not rewriting {y}.jsonl, it could not be read earlier"),
                );
                skipped.push(y);
                continue;
            }
            let path = year_file(dir, y);
            let listens = self.years.get(&y).map_or(&[][..], |v| v.as_slice());
            let raw = self.raw.get(&y).map_or(&[][..], |v| v.as_slice());
            if listens.is_empty() && raw.is_empty() {
                match fs::remove_file(&path) {
                    Ok(()) => {}
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e),
                }
                continue;
            }
            let bytes = year_lines(listens, raw)?;
            let bak = year_backup(dir, y);
            crate::json_store::save_atomic_bytes(&path, Some(&bak), &bytes)?;
        }
        if skipped.is_empty() {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "listen files for {skipped:?} were unreadable and left untouched"
            )))
        }
    }

    /// Years whose file could not be read; [`Self::year_files`] cannot export them and silently
    /// leaves them out, so a caller that needs a complete copy (a backup) must check this first.
    pub fn poisoned_years(&self) -> impl Iterator<Item = i32> + '_ {
        self.poisoned.iter().copied()
    }

    /// Every year file as it would be written by [`Self::save_years`] (listens, then the
    /// preserved unparsed lines), for the backup ZIP. Years whose file could not be read are
    /// left out: their contents are unknown.
    pub fn year_files(&self) -> io::Result<Vec<(i32, Vec<u8>)>> {
        let years: BTreeSet<i32> = self.years.keys().chain(self.raw.keys()).copied().collect();
        let mut out = Vec::with_capacity(years.len());
        for y in years {
            if self.poisoned.contains(&y) {
                continue;
            }
            let listens = self.years.get(&y).map_or(&[][..], |v| v.as_slice());
            let raw = self.raw.get(&y).map_or(&[][..], |v| v.as_slice());
            if listens.is_empty() && raw.is_empty() {
                continue;
            }
            out.push((y, year_lines(listens, raw)?));
        }
        Ok(out)
    }

    /// Drops every listen from `src`; returns the years that changed.
    pub fn remove_source(&mut self, src: ListenSource) -> Vec<i32> {
        let mut touched = Vec::new();
        for (&y, v) in self.years.iter_mut() {
            if !v.iter().any(|l| l.src == src) {
                continue;
            }
            Arc::make_mut(v).retain(|l| l.src != src);
            touched.push(y);
        }
        self.years.retain(|_, v| !v.is_empty());
        if !touched.is_empty() {
            self.version += 1;
        }
        touched
    }

    /// Removes every `*.jsonl` file in `dir`, plus their `.jsonl.bak` / `.json.tmp` siblings.
    pub fn clear(dir: &Path) -> io::Result<()> {
        let rd = match fs::read_dir(dir) {
            Ok(rd) => rd,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.ends_with(".jsonl")
                || name.ends_with(".jsonl.bak")
                || name.ends_with(".json.tmp")
            {
                fs::remove_file(p)?;
            }
        }
        Ok(())
    }

    pub fn clear_memory(&mut self) {
        self.years.clear();
        self.raw.clear();
        self.poisoned.clear();
        self.version += 1;
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
