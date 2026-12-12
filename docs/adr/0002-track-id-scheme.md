# ADR 0002 — Track ID Scheme Across Platforms (O-02)

- **Status:** Accepted by the owner on 2026-12-11 (plan §5.3, O-02). Recorded as an ADR in WP2.2 and approved on
  2026-12-12.
- **Date:** 2026-12-12
- **Phase:** P2; first used by iOS in P9
- **Related:** Guideline invariant 3; `docs/Architect.md` §8 ("Track IDs"); ADR 0001; WP2.5 (`path_mapper`), WP2.10

## Context

`Track.id` keys playlists, favourites, stats, sessions, listens and backup ZIPs (Guideline invariant 3). Today:

- **Linux (iced 1.0.0):** the absolute file path.
- **Android (Compose 1.0.1):**
  - MediaStore / direct files: the absolute file path.
  - SAF documents: a **path-shaped logical ID** `/saf/<documentId>`, for example
    `/saf/primary:Music/Album/01.flac` (`SAF_PREFIX`, `saf_logical_path` in the Android `scanner/mod.rs`). The real
    `content://` URI is kept separately in `SafFile::uri` and the track's `play_uri`.
- **Cross-device import:** `TrackPathMapper` (desktop `playlist_io/path_mapper.rs`, Android `backup/path_mapper.rs`)
  remaps device path prefixes by matching trailing path segments.

Windows (P8) adds drive letters, `\` separators and case-insensitive paths. iOS (P9) has no stable absolute paths: apps
see a sandbox container that changes between installs, and user folders are reached through security-scoped
bookmarks.

## Decision

1. **Linux, Android and Windows keep absolute paths as IDs.** No migration of any existing data.
   - Android SAF IDs keep the existing `/saf/<documentId>` form. It is a frozen on-disk format like any other ID.
   - Windows IDs are absolute paths (`C:\Music\…`). The scanner must produce **one** spelling per file (for example
     an upper-case drive letter and no `\\?\` prefix); the exact normalization is fixed in WP2.5 with tests and
     checked again in P8. ID equality outside `path_mapper` (dedupe, missing-file detection) is case-insensitive on
     Windows only.
   - `path_mapper` stays **case-insensitive on every platform**, as both 1.x mappers are today (lower-cased segments
     and a case-insensitive exact match). This is existing cross-device import behaviour and must not regress.
2. **iOS uses `root:<rootId>/<relPath>`.**
   - `rootId` names a library root the user added (one security-scoped bookmark per root). It is stable for the life
     of that root and stored with the bookmark.
   - `relPath` uses `/` separators, is relative to the root, and is never empty.
3. **Core treats IDs as opaque strings.** Core never parses an ID to open a file. Two components do that:
   - `TrackLocator` turns an ID into something the platform can open (a path, a `content://` URI, a bookmark-resolved
     URL). It is the only place that knows the `root:` and `/saf/` forms.
   - `path_mapper` maps IDs from another device on import. It understands Unix paths, `/saf/` IDs, Windows paths
     (separators, drive letters, case-insensitive match) and `root:` IDs, and maps between them by trailing segments,
     as today.
4. **No synthetic IDs for local tracks** (hashes, database keys, UUIDs). YouTube Music items stay isolated at the
   `PlayableTrack` boundary, as today.

## Consequences

- No data migration on Linux, Android or Windows. Existing backups, sessions and stats keep working.
- iOS IDs are not paths. Any code that does `Path::new(&track.id)` must go through `TrackLocator`; WP2.4–WP2.6 remove
  such uses from core as they merge the modules.
- A backup moved between iOS and another platform needs `path_mapper` to translate `root:` IDs by trailing segments.
  WP2.5 adds tests for Linux ↔ Windows, Android ↔ Linux, `/saf/` ↔ Linux and `root:` ↔ Linux.
- If the user removes and re-adds an iOS root, it gets a new `rootId`. Re-adding the same folder should reuse the old
  `rootId` when the bookmark resolves to the same location (decided in P9).
- WP2.10 updates Guideline invariant 3 and `docs/Architect.md` §8 with this scheme.

## Alternatives Considered

- **Content hashes as IDs.** Stable across moves, but every 1.x file is keyed by path, so it needs a full migration,
  and hashing a large library is slow on phones.
- **Database row IDs.** Same migration cost, and IDs would differ between devices, which breaks cross-device backups.
- **Absolute paths on iOS too.** iOS container paths change between installs, so every ID would break on reinstall.
