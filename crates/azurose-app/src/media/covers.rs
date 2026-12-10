use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use azurose_core::{Album, CollectionsData, CoverPaths, PlaylistCovers};
use iced::widget::{container, image, text};
use iced::{Alignment, Background, Color, ContentFit, Element, Length};

use crate::theme;

/// Maximum full-resolution handles retained for paths outside the album snapshot (tag previews,
/// ad-hoc player covers). Album covers use lazy path slots and iced's texture cache instead.
pub const MAX_FULL_COVERS: usize = 8;

/// Content-addressed `c_<hex>.<ext>` files are written with their true extension by
/// `azurose-core`; a resync cannot change their bytes (the hash is the name).
pub fn is_content_addressed(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
        n.starts_with("c_")
            && n[2..]
                .split('.')
                .next()
                .is_some_and(|h| !h.is_empty() && h.bytes().all(|b| b.is_ascii_hexdigit()))
    })
}

/// Covers are sometimes PNG/WebP data saved under a `.jpg` name; iced's path loader picks its
/// decoder from the extension and then fails. Return the file bytes only for that mismatch.
pub(crate) fn sniff_mismatched_bytes(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    if is_content_addressed(path) {
        return None;
    }
    let mut head = [0u8; 12];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .ok()?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_png = head.starts_with(&[0x89, b'P', b'N', b'G']);
    let is_jpeg = head.starts_with(&[0xFF, 0xD8]);
    let is_webp = &head[..4] == b"RIFF" && &head[8..12] == b"WEBP";
    let mismatch = (is_png && ext != "png")
        || (is_jpeg && !matches!(ext.as_str(), "jpg" | "jpeg"))
        || (is_webp && ext != "webp");
    if mismatch {
        std::fs::read(path).ok()
    } else {
        None
    }
}

/// Album cover paths for one library snapshot, with one lazily initialized handle slot per path.
///
/// Building this is a path clone and a hash per cover, so it runs in the library snapshot's
/// `spawn_blocking`. Paths are never read here: covers are written with their true extension
/// and only materialize `Handle::from_path` when a visible card asks. iced owns the real image
/// worker and trims textures that the current frame no longer references.
#[derive(Debug, Default)]
pub struct AlbumCovers {
    /// Preferred thumb (or full when there is no thumb) per album, materialized on first draw.
    slots: HashMap<PathBuf, OnceLock<image::Handle>>,
    /// Every thumb/full path referenced by the snapshot, including full paths that are not
    /// in `slots`; retention/invalidation still need to know they are live.
    live: HashSet<PathBuf>,
}

impl AlbumCovers {
    pub fn build(albums: &[Album]) -> Self {
        let mut slots: HashMap<PathBuf, OnceLock<image::Handle>> =
            HashMap::with_capacity(albums.len());
        let mut live = HashSet::with_capacity(albums.len() * 2);
        for album in albums {
            for path in [
                album.cover_thumb_path.as_ref(),
                album.cover_full_path.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                live.insert(path.clone());
            }
            // Only the preferred path gets a slot; the other one falls back through
            // `get_first` exactly like the old `sync_albums` behaviour.
            if let Some(preferred) = album
                .cover_thumb_path
                .as_ref()
                .or(album.cover_full_path.as_ref())
            {
                slots.entry(preferred.clone()).or_default();
            }
        }
        Self { slots, live }
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.live.contains(path)
    }

    fn has_slot(&self, path: &Path) -> bool {
        self.slots.contains_key(path)
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Lazily creates the path handle. `Handle::from_path` only hashes the path; iced's worker
    /// does the file read and decode off the UI thread.
    fn handle(&self, path: &Path) -> Option<&image::Handle> {
        self.slots
            .get(path)
            .map(|slot| slot.get_or_init(|| image::Handle::from_path(path)))
    }

    /// Whether a frame already materialized a handle for this path.
    #[cfg(test)]
    fn is_initialized(&self, path: &Path) -> bool {
        self.slots
            .get(path)
            .is_some_and(|slot| slot.get().is_some())
    }
}

#[derive(Default)]
pub struct CoverCache {
    /// Album cover slots from the latest library snapshot, rebuilt off the UI thread.
    album_covers: Option<Arc<AlbumCovers>>,
    /// Handles for paths outside the album snapshot (playlist covers, ...).
    thumbs: HashMap<PathBuf, OnceLock<image::Handle>>,
    fulls: HashMap<PathBuf, image::Handle>,
    full_lru: VecDeque<PathBuf>,
    playlist_live: HashSet<PathBuf>,
    /// A cover whose file vanished; hide its stale path handle until it is ensured again.
    hidden: HashSet<PathBuf>,
    /// An external playlist cover whose bytes disagreed with its file extension.
    /// `Handle::from_path` ids are hashed paths, so iced would keep the old texture; the bytes
    /// handle gets a unique id instead.
    overrides: HashMap<PathBuf, image::Handle>,
    /// Dedicated single slot for the open tag editor preview; excluded from `retain_live`.
    preview: Option<(PathBuf, image::Handle)>,
    /// Playlist cover full path -> thumbnail path, computed once in `sync_collections` so the
    /// sidebar/search/page views do no `thumb_for`/`exists` work per frame.
    full_to_thumb: HashMap<PathBuf, PathBuf>,
}

impl CoverCache {
    fn insert_thumb_lazy(&mut self, path: PathBuf) {
        if self
            .album_covers
            .as_ref()
            .is_some_and(|covers| covers.has_slot(&path))
            || self.thumbs.contains_key(&path)
        {
            return;
        }
        // Content-addressed covers reuse a single file for both thumb and full views; keep an
        // already-loaded full handle instead of creating a second slot for it.
        if let Some(handle) = self.fulls.remove(&path) {
            self.full_lru.retain(|p| p != &path);
            self.thumbs.insert(path, OnceLock::from(handle));
            return;
        }
        self.thumbs.entry(path).or_default();
    }

    fn retain_live(&mut self) {
        let album_covers = self.album_covers.as_deref();
        let playlist_live = &self.playlist_live;
        let live = |path: &PathBuf| {
            album_covers.is_some_and(|covers| covers.contains(path)) || playlist_live.contains(path)
        };
        self.thumbs.retain(|path, _| {
            playlist_live.contains(path)
                || (live(path) && !album_covers.is_some_and(|covers| covers.has_slot(path)))
        });
        self.fulls.retain(|path, _| live(path));
        self.full_lru.retain(|path| live(path));
        self.overrides.retain(|path, _| live(path));
        self.hidden.retain(|path| live(path));
    }

    /// Installs the cover slots built with a library snapshot. The snapshot path clones happened
    /// off the UI thread; this is an `Arc` swap plus retention of the small non-album maps. The
    /// previous map is returned so the caller can free it on a blocking thread.
    pub fn install_album_covers(&mut self, covers: Arc<AlbumCovers>) -> Option<Arc<AlbumCovers>> {
        let _span = tracing::debug_span!("covers_install_albums", covers = covers.len()).entered();
        let old = self.album_covers.replace(covers);
        self.retain_live();
        old
    }

    /// Test helper: installs a synchronously built snapshot.
    #[cfg(test)]
    pub fn sync_albums(&mut self, albums: &[Album]) {
        let _ = self.install_album_covers(Arc::new(AlbumCovers::build(albums)));
    }

    /// Registers custom playlist covers (thumbnails) from `collections`, returning any non-`c_*`
    /// paths not already overridden so the caller can header-sniff them off the UI thread.
    pub fn sync_collections(&mut self, collections: &CollectionsData) -> Vec<PathBuf> {
        let _span = tracing::debug_span!("covers_sync_collections").entered();
        self.playlist_live.clear();
        self.full_to_thumb.clear();
        let mut to_sniff = Vec::new();
        let mut seen = HashSet::new();
        for p in &collections.playlists {
            let Some(full) = CoverPaths::to_local_path(p.cover_art.as_deref()) else {
                continue;
            };
            let thumb = PlaylistCovers::thumb_for(&full);
            self.playlist_live.insert(full.clone());
            self.playlist_live.insert(thumb.clone());
            self.insert_thumb_lazy(thumb.clone());
            if !is_content_addressed(&full)
                && !self.overrides.contains_key(&full)
                && seen.insert(full.clone())
            {
                to_sniff.push(full.clone());
            }
            if thumb != full
                && !is_content_addressed(&thumb)
                && !self.overrides.contains_key(&thumb)
                && seen.insert(thumb.clone())
            {
                to_sniff.push(thumb.clone());
            }
            self.full_to_thumb.insert(full, thumb);
        }
        self.retain_live();
        to_sniff
    }

    /// Installs bytes handles for external playlist covers whose format disagrees with their file
    /// extension, skipping paths that are no longer live.
    pub fn apply_playlist_sniffed(&mut self, items: Vec<(PathBuf, Vec<u8>)>) {
        for (path, bytes) in items {
            if !self.playlist_live.contains(&path) {
                continue;
            }
            self.hidden.remove(&path);
            if self.fulls.remove(&path).is_some() {
                self.full_lru.retain(|p| p != &path);
            }
            self.overrides
                .insert(path.clone(), image::Handle::from_bytes(bytes));
        }
    }

    /// Cached handle for a playlist cover: thumbnail first unless `prefer_full` (large headers).
    /// Unlike `PlaylistCovers::thumb_for` this never touches the filesystem.
    pub fn get_playlist_cover(&self, full: &Path, prefer_full: bool) -> Option<&image::Handle> {
        let thumb = self
            .full_to_thumb
            .get(full)
            .map(PathBuf::as_path)
            .unwrap_or(full);
        if prefer_full {
            self.get_first(&[Some(full), Some(thumb)])
        } else {
            self.get_first(&[Some(thumb), Some(full)])
        }
    }

    /// Warms the cover path a card will ask for. A path already in the album snapshot is a no-op;
    /// a newly added/migrated album gets a lazy slot without doing disk I/O.
    pub fn ensure_album(&mut self, album: &Album) {
        if let Some(path) = album
            .cover_thumb_path
            .as_deref()
            .or(album.cover_full_path.as_deref())
        {
            self.ensure_thumb(path);
        }
    }

    pub fn ensure_thumb(&mut self, path: &Path) {
        self.hidden.remove(path);
        if self
            .album_covers
            .as_ref()
            .is_some_and(|covers| covers.has_slot(path))
            || self.thumbs.contains_key(path)
            || self.overrides.contains_key(path)
        {
            return;
        }
        // Content-addressed covers reuse a single file for both thumb and full views;
        // promote an already-loaded full handle instead of creating a second slot for it.
        if let Some(handle) = self.fulls.remove(path) {
            self.full_lru.retain(|p| p != path);
            self.thumbs
                .insert(path.to_path_buf(), OnceLock::from(handle));
            return;
        }
        self.thumbs.insert(
            path.to_path_buf(),
            OnceLock::from(image::Handle::from_path(path)),
        );
    }

    pub fn ensure_full(&mut self, path: &Path) {
        self.hidden.remove(path);
        if self
            .album_covers
            .as_ref()
            .is_some_and(|covers| covers.has_slot(path))
            || self.thumbs.contains_key(path)
            || self.overrides.contains_key(path)
        {
            return;
        }
        if self.fulls.contains_key(path) {
            self.touch_full(path);
            return;
        }
        self.insert_full_handle(path.to_path_buf(), image::Handle::from_path(path));
    }

    fn touch_full(&mut self, path: &Path) {
        if let Some(pos) = self.full_lru.iter().position(|p| p == path)
            && let Some(key) = self.full_lru.remove(pos)
        {
            self.full_lru.push_back(key);
        }
    }

    fn insert_full_handle(&mut self, path: PathBuf, handle: image::Handle) {
        if !self.fulls.contains_key(&path)
            && self.full_lru.len() >= MAX_FULL_COVERS
            && let Some(evict) = self.full_lru.pop_front()
        {
            self.fulls.remove(&evict);
        }
        self.fulls.insert(path.clone(), handle);
        self.full_lru.retain(|p| p != &path);
        self.full_lru.push_back(path);
    }

    /// Drops cached handles for `paths` after a cover change or resync. Content-addressed
    /// covers need no work beyond this: a changed cover has a new `c_*` path, so its handle
    /// is built lazily from the new snapshot. A vanished file is hidden until it is ensured
    /// again; a still-present thumb/full handle is replaced with a fresh lazy one.
    pub fn invalidate_paths(&mut self, paths: &[PathBuf]) {
        let _span = tracing::debug_span!("covers_invalidate_paths", n = paths.len()).entered();
        for path in paths {
            let was_thumb = self.thumbs.remove(path).is_some();
            if self.fulls.remove(path).is_some() {
                self.full_lru.retain(|p| p != path);
            }
            self.overrides.remove(path);
            if !path.is_file() {
                self.hidden.insert(path.clone());
                continue;
            }
            self.hidden.remove(path);
            if was_thumb {
                self.thumbs.insert(path.clone(), OnceLock::new());
            }
        }
    }

    /// Installs tag-editor preview bytes into a dedicated single slot. The bytes handle gets a
    /// unique id, so a file re-picked at the same path does not reuse the old texture.
    pub fn install_preview(&mut self, path: &Path, bytes: Vec<u8>) {
        self.preview = Some((path.to_path_buf(), image::Handle::from_bytes(bytes)));
    }

    pub fn clear_preview(&mut self) {
        self.preview = None;
    }

    /// Returns the first cached handle among `paths`, in preference order
    /// (e.g. `[thumb, full]` for slots of 300px or less, or `[full, thumb]` for large headers).
    pub fn get_first(&self, paths: &[Option<&Path>]) -> Option<&image::Handle> {
        paths.iter().flatten().find_map(|p| self.get_one(p))
    }

    fn get_one(&self, path: &Path) -> Option<&image::Handle> {
        if let Some((preview_path, handle)) = &self.preview
            && preview_path == path
        {
            return Some(handle);
        }
        if self.hidden.contains(path) {
            return None;
        }
        if let Some(handle) = self.overrides.get(path) {
            return Some(handle);
        }
        if let Some(handle) = self
            .album_covers
            .as_ref()
            .and_then(|covers| covers.handle(path))
        {
            return Some(handle);
        }
        if let Some(slot) = self.thumbs.get(path) {
            return Some(slot.get_or_init(|| image::Handle::from_path(path)));
        }
        if let Some(handle) = self.fulls.get(path) {
            return Some(handle);
        }
        None
    }
}

pub fn render_cover<'a, M: 'a>(
    handle: Option<&image::Handle>,
    size: f32,
    radius: f32,
    accent: Color,
    monogram: &str,
) -> Element<'a, M> {
    if let Some(h) = handle {
        image(h.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .content_fit(ContentFit::Cover)
            .border_radius(radius)
            .into()
    } else {
        let ch: String = monogram
            .trim()
            .chars()
            .next()
            .unwrap_or('♪')
            .to_uppercase()
            .collect();
        let font_size = (size * 0.36).clamp(11.0, 46.0);
        container(
            text(ch)
                .size(font_size)
                .color(theme::with_alpha(accent, 0.72)),
        )
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_theme| container::Style {
            background: Some(Background::Color(theme::t().surface_container_high)),
            border: theme::outlined(theme::t().outline_subtle, radius),
            ..Default::default()
        })
        .into()
    }
}

/// Draws an artist picture, or a generic user-icon placeholder when no artist picture is available.
pub fn render_artist_cover<'a, M: 'a>(
    handle: Option<&image::Handle>,
    size: f32,
    radius: f32,
) -> Element<'a, M> {
    if let Some(h) = handle {
        image(h.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .content_fit(ContentFit::Cover)
            .border_radius(radius)
            .into()
    } else {
        let icon_size = (size * 0.38).clamp(24.0, 84.0);
        container(crate::ui::icons::icon("user", icon_size, theme::t().on_surface_variant))
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |_theme| container::Style {
                background: Some(Background::Color(theme::t().surface_container_high)),
                border: theme::outlined(theme::t().outline_subtle, radius),
                ..Default::default()
            })
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_cover_lru_caps_at_8_and_promotes_on_hit() {
        let mut cache = CoverCache::default();
        let paths: Vec<PathBuf> = (0..10)
            .map(|i| PathBuf::from(format!("/tmp/cover_{i}.jpg")))
            .collect();
        for p in &paths[..8] {
            cache.ensure_full(p);
        }
        assert_eq!(cache.fulls.len(), MAX_FULL_COVERS);
        assert!(cache.get_first(&[Some(paths[0].as_path())]).is_some());

        // Adding a 9th cover evicts the oldest unused one (`paths[1]`, since `ensure_full` promotes `paths[0]`).
        cache.ensure_full(&paths[0]);
        cache.ensure_full(&paths[8]);
        assert_eq!(cache.fulls.len(), MAX_FULL_COVERS);
        assert!(cache.get_first(&[Some(paths[0].as_path())]).is_some());
        assert!(cache.get_first(&[Some(paths[1].as_path())]).is_none());
        assert!(cache.get_first(&[Some(paths[8].as_path())]).is_some());
    }

    #[test]
    fn ensure_full_skips_path_already_cached_as_thumb() {
        let mut cache = CoverCache::default();
        let shared = PathBuf::from("/tmp/c_shared.jpg");
        cache.ensure_thumb(&shared);
        cache.ensure_full(&shared);
        assert!(cache.thumbs.contains_key(&shared));
        assert!(!cache.fulls.contains_key(&shared));
        assert!(cache.get_first(&[Some(shared.as_path())]).is_some());
    }

    #[test]
    fn sync_albums_preloads_thumbnails_and_keeps_them_on_an_identical_set() {
        use azurose_core::Album;

        let dir = std::env::temp_dir().join(format!("rg_sync_albums_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let cover = dir.join("c_0123456789abcdef.jpg");
        std::fs::write(&cover, b"cover").unwrap();
        let album = Album {
            name: "A".to_owned(),
            artist: "B".to_owned(),
            cover_thumb_path: Some(cover.clone()),
            cover_full_path: Some(cover.clone()),
            year: 2020,
            added_at: 1,
            tracks: Vec::new(),
        };
        let mut cache = CoverCache::default();
        cache.sync_albums(std::slice::from_ref(&album));
        assert!(cache.get_first(&[Some(cover.as_path())]).is_some());
        // Same cover set: early return must not drop the handles.
        cache.sync_albums(std::slice::from_ref(&album));
        assert!(cache.get_first(&[Some(cover.as_path())]).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_albums_replaces_handles_when_the_cover_set_migrates() {
        use azurose_core::Album;

        let dir = std::env::temp_dir().join(format!("rg_sync_migrate_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let old = dir.join("old.jpg");
        let new = dir.join("c_0123456789abcdef.jpg");
        std::fs::write(&old, b"old").unwrap();
        std::fs::write(&new, b"new").unwrap();
        let album = |cover: &std::path::Path| Album {
            name: "A".to_owned(),
            artist: "B".to_owned(),
            cover_thumb_path: Some(cover.to_path_buf()),
            cover_full_path: Some(cover.to_path_buf()),
            year: 2020,
            added_at: 1,
            tracks: Vec::new(),
        };
        let mut cache = CoverCache::default();
        cache.sync_albums(&[album(&old)]);
        assert!(cache.get_first(&[Some(old.as_path())]).is_some());
        cache.sync_albums(&[album(&new)]);
        assert!(cache.get_first(&[Some(new.as_path())]).is_some());
        assert!(cache.get_first(&[Some(old.as_path())]).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn playlist_cover_map_is_built_and_invalidated_without_touching_disk() {
        use azurose_core::PlaylistData;

        let dir = std::env::temp_dir().join(format!("rg_covermap_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let full = dir.join("pl_full.jpg");
        let thumb = dir.join("pl_thumb.jpg");
        std::fs::write(&full, b"not-an-image").unwrap();
        std::fs::write(&thumb, b"not-an-image").unwrap();

        let collections = CollectionsData {
            playlists: vec![PlaylistData {
                id: 1,
                name: "P".to_owned(),
                cover_art: Some(full.display().to_string()),
                ..PlaylistData::default()
            }],
            ..CollectionsData::default()
        };
        let mut cache = CoverCache::default();
        cache.sync_collections(&collections);
        assert_eq!(cache.full_to_thumb.get(&full), Some(&thumb));
        assert!(cache.get_playlist_cover(&full, false).is_some());

        cache.invalidate_paths(std::slice::from_ref(&thumb));
        assert_eq!(cache.full_to_thumb.get(&full), Some(&thumb));
        // Invalidation drops the stale handle and re-creates a lazy one, so the cover
        // stays available without touching the map.
        assert!(cache.get_playlist_cover(&full, false).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ensure_thumb_promotes_existing_full_handle_without_duplicating() {
        let mut cache = CoverCache::default();
        let shared = PathBuf::from("/tmp/c_shared_promote.jpg");
        cache.ensure_full(&shared);
        assert!(cache.fulls.contains_key(&shared));
        assert_eq!(cache.full_lru.len(), 1);

        cache.ensure_thumb(&shared);
        assert!(cache.thumbs.contains_key(&shared));
        assert!(!cache.fulls.contains_key(&shared));
        assert!(cache.full_lru.is_empty());
        assert!(cache.get_first(&[Some(shared.as_path())]).is_some());
    }

    #[test]
    fn album_snapshot_keeps_handles_lazy_until_a_frame_asks_for_them() {
        use azurose_core::Album;

        let cover = PathBuf::from("/tmp/c_0123456789abcdef.jpg");
        let album = Album {
            name: "A".to_owned(),
            artist: "B".to_owned(),
            cover_thumb_path: Some(cover.clone()),
            cover_full_path: Some(cover.clone()),
            year: 2020,
            added_at: 1,
            tracks: Vec::new(),
        };
        let covers = AlbumCovers::build(std::slice::from_ref(&album));
        assert_eq!(
            covers.len(),
            1,
            "thumb and full share the content-addressed path"
        );
        assert!(!covers.is_initialized(&cover));

        let mut cache = CoverCache::default();
        let _ = cache.install_album_covers(Arc::new(covers));
        // The snapshot install itself must not materialize any handle.
        assert!(
            !cache
                .album_covers
                .as_deref()
                .is_some_and(|covers| covers.is_initialized(&cover))
        );
        assert!(cache.get_first(&[Some(cover.as_path())]).is_some());
        assert!(
            cache
                .album_covers
                .as_deref()
                .is_some_and(|covers| covers.is_initialized(&cover))
        );
    }

    #[test]
    fn sync_collections_returns_external_covers_and_ignores_c_addressed() {
        use azurose_core::PlaylistData;

        let dir = std::env::temp_dir().join(format!("rg_pl_sniff_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let ext_cover = dir.join("external.jpg");
        let ca_cover = dir.join("c_0123456789abcdef.png");
        std::fs::write(&ext_cover, b"\x89PNG\r\n\x1a\n1234").unwrap();
        std::fs::write(&ca_cover, b"\x89PNG\r\n\x1a\n1234").unwrap();

        let cols = CollectionsData {
            playlists: vec![
                PlaylistData {
                    id: 1,
                    name: "CA".to_owned(),
                    cover_art: Some(ca_cover.display().to_string()),
                    ..PlaylistData::default()
                },
                PlaylistData {
                    id: 2,
                    name: "Ext".to_owned(),
                    cover_art: Some(ext_cover.display().to_string()),
                    ..PlaylistData::default()
                },
            ],
            ..CollectionsData::default()
        };
        let mut cache = CoverCache::default();
        let to_sniff = cache.sync_collections(&cols);
        assert_eq!(to_sniff, vec![ext_cover.clone()]);

        let before = cache.get_playlist_cover(&ext_cover, true).unwrap().id();
        let bytes = sniff_mismatched_bytes(&ext_cover).expect("PNG under .jpg must sniff");
        cache.apply_playlist_sniffed(vec![(ext_cover.clone(), bytes)]);
        let after = cache.get_playlist_cover(&ext_cover, true).unwrap().id();
        assert_ne!(before, after);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalidate_paths_drops_vanished_covers_and_keeps_present_ones() {
        let dir = std::env::temp_dir().join(format!("rg_invalidate_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let present = dir.join("c_0123456789abcdef.jpg");
        let gone = dir.join("gone.jpg");
        std::fs::write(&present, b"cover").unwrap();
        std::fs::write(&gone, b"cover").unwrap();

        let mut cache = CoverCache::default();
        cache.ensure_thumb(&present);
        cache.ensure_thumb(&gone);
        assert!(cache.get_first(&[Some(present.as_path())]).is_some());
        assert!(cache.get_first(&[Some(gone.as_path())]).is_some());

        std::fs::remove_file(&gone).unwrap();
        cache.invalidate_paths(&[present.clone(), gone.clone()]);
        assert!(
            cache.get_first(&[Some(present.as_path())]).is_some(),
            "a present cover gets a fresh lazy handle"
        );
        assert!(
            cache.get_first(&[Some(gone.as_path())]).is_none(),
            "a vanished cover is hidden instead of showing a stale texture"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_uses_single_slot_survives_retain_and_clears() {
        let mut cache = CoverCache::default();
        let p1 = PathBuf::from("/tmp/preview1.jpg");
        let p2 = PathBuf::from("/tmp/preview2.jpg");

        cache.install_preview(&p1, vec![0xff, 0xd8, 0xff, 0xd9]);
        let id1 = cache.get_first(&[Some(p1.as_path())]).unwrap().id();
        cache.retain_live();
        assert_eq!(cache.get_first(&[Some(p1.as_path())]).unwrap().id(), id1);

        cache.install_preview(&p2, vec![0xff, 0xd8, 0xff, 0xd9]);
        assert!(cache.get_first(&[Some(p1.as_path())]).is_none());
        assert!(cache.get_first(&[Some(p2.as_path())]).is_some());
        assert!(cache.overrides.is_empty());

        cache.clear_preview();
        assert!(cache.get_first(&[Some(p2.as_path())]).is_none());
    }
}
