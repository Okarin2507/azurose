#[cfg(feature = "youtube-music")]
mod imp {
    use std::borrow::Cow;
    use std::collections::{HashSet, VecDeque};
    use std::sync::Arc;

    use azurose_core::{PlayableTrack, YtmTrack};
    use azurose_linux::ytm::{
        InnertubeClient, YtmAlbumCard, YtmArtistCard, YtmArtistDetail, YtmCollectionDetail,
        YtmError, YtmHomeFeed, YtmParsedUrl, YtmPlaylistCard, YtmSearchFilter, YtmSearchResults,
        YtmShelf, YtmShelfItem, open_ytm_watch_in_browser, parse_ytm_url, ytm_watch_url,
    };
    use iced::Task;
    use iced::widget::operation;

    use super::super::{App, Message, Tab, batch_tasks};
    use crate::controller::{ControllerCommand, NoticeKind};

    const MAX_DETAIL_STACK: usize = 16;
    pub(super) const MAX_DETAIL_CACHE: usize = 16;
    const MAX_PREFETCH_ART: usize = 48;
    const MAX_FEED_SHELVES: usize = 40;
    const MAX_SEARCH_TOTAL: usize = 200;
    const MAX_COLLECTION_TRACKS: usize = 300;

    pub(super) fn extend_dedup_capped<T>(
        dst: &mut Vec<T>,
        src: Vec<T>,
        cap: usize,
        key_fn: impl Fn(&T) -> &str,
    ) -> usize {
        if dst.len() >= cap {
            return 0;
        }
        let mut seen: HashSet<String> = dst
            .iter()
            .map(|item| key_fn(item).to_owned())
            .filter(|k| !k.is_empty())
            .collect();
        let mut added = 0;
        for item in src {
            if dst.len() >= cap {
                break;
            }
            let key = key_fn(&item);
            if !key.is_empty() && !seen.insert(key.to_owned()) {
                continue;
            }
            dst.push(item);
            added += 1;
        }
        added
    }

    pub(super) fn next_continuation(
        incoming: Option<String>,
        requested: Option<&str>,
        added: usize,
        total: usize,
        cap: usize,
    ) -> Option<String> {
        if added == 0 || total >= cap {
            return None;
        }
        incoming.filter(|tok| !tok.is_empty() && Some(tok.as_str()) != requested)
    }

    fn canonical_collection_id(raw: &str) -> Cow<'_, str> {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("VL")
            || trimmed.starts_with("MPREb_")
            || trimmed.starts_with("FE")
        {
            Cow::Borrowed(trimmed)
        } else {
            Cow::Owned(format!("VL{trimmed}"))
        }
    }

    fn lru_get<V: Clone>(cache: &mut VecDeque<(String, V)>, key: &str) -> Option<V> {
        let idx = cache.iter().position(|(k, _)| k == key)?;
        let entry = cache.remove(idx)?;
        let val = entry.1.clone();
        cache.push_back(entry);
        Some(val)
    }

    fn lru_put<V>(cache: &mut VecDeque<(String, V)>, key: String, value: V, cap: usize) {
        if let Some(pos) = cache.iter().position(|(k, _)| *k == key) {
            cache.remove(pos);
        }
        while cache.len() >= cap {
            cache.pop_front();
        }
        cache.push_back((key, value));
    }

    fn map_ytm_err(err: YtmError) -> (bool, String) {
        (matches!(err, YtmError::AuthExpired), err.to_string())
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum YtmSubTab {
        #[default]
        Home,
        Explore,
        Search,
        Library,
    }

    impl YtmSubTab {
        pub const fn label(self) -> &'static str {
            match self {
                Self::Home => "Home",
                Self::Explore => "Explore",
                Self::Search => "Search",
                Self::Library => "Library",
            }
        }
    }

    #[derive(Debug, Clone)]
    pub enum YtmDetailPage {
        Collection {
            detail: YtmCollectionDetail,
            tracks: Arc<[YtmTrack]>,
            loading_more: bool,
            more_failed: bool,
        },
        Artist {
            detail: YtmArtistDetail,
            top_songs: Arc<[YtmTrack]>,
        },
    }

    impl YtmDetailPage {
        pub fn collection(detail: YtmCollectionDetail) -> Self {
            let tracks = Arc::from(detail.tracks.as_slice());
            Self::Collection {
                detail,
                tracks,
                loading_more: false,
                more_failed: false,
            }
        }

        pub fn artist(detail: YtmArtistDetail) -> Self {
            let top_songs = Arc::from(detail.top_songs.as_slice());
            Self::Artist { detail, top_songs }
        }

        pub fn browse_id(&self) -> &str {
            match self {
                Self::Collection { detail, .. } => &detail.browse_id,
                Self::Artist { detail, .. } => &detail.browse_id,
            }
        }
    }

    #[derive(Debug, Default)]
    pub struct YtmUiState {
        pub sub_tab: YtmSubTab,
        pub detail_stack: Vec<YtmDetailPage>,
        pub detail_loading: bool,
        pub detail_loading_title: Option<String>,
        pub detail_gen: u64,
        pub detail_error: Option<String>,
        collection_cache: VecDeque<(String, YtmCollectionDetail)>,
        artist_cache: VecDeque<(String, YtmArtistDetail)>,
        pub home_shelves: Vec<YtmShelf>,
        pub home_continuation: Option<String>,
        pub home_loading: bool,
        pub home_more_failed: bool,
        pub home_loaded: bool,
        pub home_gen: u64,
        pub home_error: Option<String>,
        pub explore_shelves: Vec<YtmShelf>,
        pub explore_continuation: Option<String>,
        pub explore_loading: bool,
        pub explore_more_failed: bool,
        pub explore_loaded: bool,
        pub explore_gen: u64,
        pub explore_error: Option<String>,
        pub query: String,
        pub search_filter: YtmSearchFilter,
        pub loading: bool,
        pub search_loading_more: bool,
        pub search_more_failed: bool,
        pub error: Option<String>,
        pub search_gen: u64,
        pub search_results: YtmSearchResults,
        pub search_tracks: Arc<[YtmTrack]>,
        pub liked_songs: Arc<[YtmTrack]>,
        pub liked_continuation: Option<String>,
        pub liked_loading_more: bool,
        pub liked_more_failed: bool,
        pub library_playlists: Vec<YtmPlaylistCard>,
        pub library_loading: bool,
        pub library_loaded: bool,
        pub library_gen: u64,
        pub library_error: Option<String>,
        pub liked_videos: HashSet<String>,
    }

    impl YtmUiState {
        pub fn is_liked(&self, video_id: &str) -> bool {
            self.liked_videos.contains(video_id)
        }

        pub fn get_cached_collection(&mut self, id: &str) -> Option<YtmCollectionDetail> {
            lru_get(&mut self.collection_cache, id)
        }

        pub fn put_cached_collection(&mut self, id: String, detail: YtmCollectionDetail) {
            lru_put(&mut self.collection_cache, id, detail, MAX_DETAIL_CACHE);
        }

        pub fn get_cached_artist(&mut self, id: &str) -> Option<YtmArtistDetail> {
            lru_get(&mut self.artist_cache, id)
        }

        pub fn put_cached_artist(&mut self, id: String, detail: YtmArtistDetail) {
            lru_put(&mut self.artist_cache, id, detail, MAX_DETAIL_CACHE);
        }

        pub fn reset_for_auth_change(&mut self) {
            self.home_gen = self.home_gen.wrapping_add(1);
            self.home_shelves.clear();
            self.home_continuation = None;
            self.home_loading = false;
            self.home_more_failed = false;
            self.home_loaded = false;
            self.home_error = None;
            self.explore_gen = self.explore_gen.wrapping_add(1);
            self.explore_shelves.clear();
            self.explore_continuation = None;
            self.explore_loading = false;
            self.explore_more_failed = false;
            self.explore_loaded = false;
            self.explore_error = None;
            self.search_gen = self.search_gen.wrapping_add(1);
            self.search_loading_more = false;
            self.search_more_failed = false;
            self.search_results.continuation = None;
            self.library_gen = self.library_gen.wrapping_add(1);
            self.liked_songs = Arc::default();
            self.liked_continuation = None;
            self.liked_loading_more = false;
            self.liked_more_failed = false;
            self.library_playlists.clear();
            self.library_loading = false;
            self.library_loaded = false;
            self.library_error = None;
            self.liked_videos.clear();
            self.detail_gen = self.detail_gen.wrapping_add(1);
            self.detail_loading = false;
            self.detail_loading_title = None;
            for page in &mut self.detail_stack {
                if let YtmDetailPage::Collection {
                    detail,
                    loading_more,
                    more_failed,
                    ..
                } = page
                {
                    detail.continuation = None;
                    *loading_more = false;
                    *more_failed = false;
                }
            }
            self.collection_cache.clear();
            self.artist_cache.clear();
        }
    }

    pub type YtmLibraryPayload = (Vec<YtmTrack>, Option<String>, Vec<YtmPlaylistCard>);

    #[derive(Debug, Clone)]
    pub enum YtmMsg {
        SelectSubTab(YtmSubTab),
        LoadHome { refresh: bool },
        LoadMoreHome,
        HomeLoaded(u64, u64, bool, Result<YtmHomeFeed, (bool, String)>),
        LoadExplore { refresh: bool },
        LoadMoreExplore,
        ExploreLoaded(u64, u64, bool, Result<YtmHomeFeed, (bool, String)>),
        LoadLibrary { refresh: bool },
        LibraryLoaded(u64, u64, Result<YtmLibraryPayload, (bool, String)>),
        LoadMoreLikedSongs,
        LikedSongsMoreLoaded(
            u64,
            u64,
            Result<(Vec<YtmTrack>, Option<String>), (bool, String)>,
        ),
        ToggleLike(String),
        LikeToggled {
            video_id: String,
            liked: bool,
            auth_epoch: u64,
            res: Result<(), (bool, String)>,
        },
        QueryChanged(String),
        ClearQuery,
        SetSearchFilter(YtmSearchFilter),
        SubmitQuery,
        LoadMoreSearch,
        UrlResolvedPlay(u64, u64, Result<Vec<YtmTrack>, (bool, String)>),
        SearchResultsDone(u64, u64, Result<YtmSearchResults, (bool, String)>),
        SearchMoreLoaded(u64, u64, Result<YtmSearchResults, (bool, String)>),
        OpenCollection {
            browse_id: String,
            title_hint: String,
        },
        CollectionLoaded(u64, u64, Result<YtmCollectionDetail, (bool, String)>),
        LoadMoreCollection,
        CollectionMoreLoaded(u64, u64, String, Result<YtmCollectionDetail, (bool, String)>),
        OpenArtist {
            browse_id: String,
            name_hint: String,
        },
        ArtistLoaded(u64, u64, Result<YtmArtistDetail, (bool, String)>),
        PopDetail,
        PlayTracks(Arc<[YtmTrack]>, usize),
        ShuffleTracks(Arc<[YtmTrack]>),
        PlayNext(YtmTrack),
        Enqueue(YtmTrack),
        PlayNextTracks(Arc<[YtmTrack]>),
        EnqueueTracks(Arc<[YtmTrack]>),
        StartRadio(YtmTrack),
        OpenInBrowser(String),
        BrowserOpened(Result<(), String>),
        CopyLink(String),
        ProbeTools,
    }

    impl YtmMsg {
        pub const fn is_background(&self) -> bool {
            matches!(
                self,
                Self::UrlResolvedPlay(..)
                    | Self::SearchResultsDone(..)
                    | Self::LoadMoreSearch
                    | Self::SearchMoreLoaded(..)
                    | Self::LoadMoreHome
                    | Self::HomeLoaded(..)
                    | Self::LoadMoreExplore
                    | Self::ExploreLoaded(..)
                    | Self::LibraryLoaded(..)
                    | Self::LoadMoreLikedSongs
                    | Self::LikedSongsMoreLoaded(..)
                    | Self::LikeToggled { .. }
                    | Self::CollectionLoaded(..)
                    | Self::LoadMoreCollection
                    | Self::CollectionMoreLoaded(..)
                    | Self::ArtistLoaded(..)
                    | Self::BrowserOpened(..)
            )
        }
    }

    impl App {
        pub(crate) fn seed_ytm_shot(&mut self) {
            self.ytm.sub_tab = YtmSubTab::Home;
            self.ytm.detail_stack.clear();
            self.ytm.detail_error = None;
            self.ytm.home_loaded = true;
            self.ytm.home_loading = false;
            self.ytm.home_error = None;
            self.ytm.library_loaded = true;
            self.ytm.library_loading = false;
            self.ytm.home_shelves = vec![YtmShelf {
                title: "Quick picks".to_owned(),
                items: vec![
                    YtmShelfItem::Track(YtmTrack::new(
                        "dQw4w9WgXcQ",
                        "Sample Stream Track",
                        "Azurose Demo Artist",
                        "YouTube Music Preview",
                        213.0,
                        None,
                        None,
                        None,
                        None,
                    )),
                    YtmShelfItem::Album(azurose_linux::ytm::YtmAlbumCard {
                        browse_id: "MPREb_demo1".to_owned(),
                        title: "Neon Horizons".to_owned(),
                        artist: "Azurose Demo Artist".to_owned(),
                        year: Some("2026".to_owned()),
                        artwork_url: None,
                    }),
                ],
            }];
            if self.ytm_tool_status.is_none() {
                self.ytm_tool_status = Some((Some("shot".to_owned()), Some("node".to_owned())));
            }
        }

        pub(crate) fn ensure_ytm_home_loaded(&mut self) -> Task<Message> {
            if !self.settings.ytm_enabled {
                return Task::none();
            }
            let mut tasks = Vec::new();
            if !self.ytm.home_loaded && !self.ytm.home_loading {
                tasks.push(self.handle_ytm_message(YtmMsg::LoadHome { refresh: false }));
            }
            if self.ytm_auth.signed_in && !self.ytm.library_loaded && !self.ytm.library_loading {
                tasks.push(self.handle_ytm_message(YtmMsg::LoadLibrary { refresh: false }));
            }
            batch_tasks(tasks)
        }

        pub(crate) fn open_ytm_artist_search(&mut self, artist: String) -> Task<Message> {
            self.show_tab(Tab::YouTubeMusic);
            self.ytm.sub_tab = YtmSubTab::Search;
            self.ytm.detail_stack.clear();
            self.ytm.detail_error = None;
            self.ytm.detail_loading = false;
            self.ytm.detail_loading_title = None;
            self.ytm.search_filter = YtmSearchFilter::Artists;
            self.ytm.query = artist;
            self.handle_ytm_message(YtmMsg::SubmitQuery)
        }

        fn report_auth_expired_if_needed(&self, epoch: u64, auth_expired: bool, reason: &str) {
            if auth_expired {
                let _ = self.cmd_tx.send(ControllerCommand::ReportYtmAuthExpired {
                    auth_epoch: epoch,
                    reason: reason.to_owned(),
                });
            }
        }

        fn prefetch_ytm_pairs(
            &mut self,
            pairs: impl IntoIterator<Item = (String, bool, Option<String>)>,
        ) -> Task<Message> {
            let items: Vec<(String, bool, Option<String>)> =
                pairs.into_iter().take(MAX_PREFETCH_ART).collect();
            let tasks: Vec<Task<Message>> = items
                .into_iter()
                .map(|(k, is_vid, url)| self.request_ytm_art(&k, is_vid, url.as_deref()))
                .collect();
            batch_tasks(tasks)
        }

        fn shelves_art_pairs(shelves: &[YtmShelf]) -> Vec<(String, bool, Option<String>)> {
            let mut items = Vec::new();
            for shelf in shelves {
                for item in &shelf.items {
                    if items.len() >= MAX_PREFETCH_ART {
                        return items;
                    }
                    match item {
                        YtmShelfItem::Track(t) => {
                            items.push((t.video_id.clone(), true, t.artwork_url.clone()));
                        }
                        YtmShelfItem::Album(a) => {
                            items.push((a.browse_id.clone(), false, a.artwork_url.clone()));
                        }
                        YtmShelfItem::Artist(a) => {
                            items.push((a.browse_id.clone(), false, a.artwork_url.clone()));
                        }
                        YtmShelfItem::Playlist(p) => {
                            items.push((p.browse_id.clone(), false, p.artwork_url.clone()));
                        }
                    }
                }
            }
            items
        }

        fn tracks_art_pairs(tracks: &[YtmTrack]) -> Vec<(String, bool, Option<String>)> {
            tracks
                .iter()
                .take(MAX_PREFETCH_ART)
                .map(|t| (t.video_id.clone(), true, t.artwork_url.clone()))
                .collect()
        }

        fn push_albums_art_pairs(
            items: &mut Vec<(String, bool, Option<String>)>,
            albums: &[YtmAlbumCard],
        ) {
            for a in albums {
                items.push((a.browse_id.clone(), false, a.artwork_url.clone()));
            }
        }

        fn push_artists_art_pairs(
            items: &mut Vec<(String, bool, Option<String>)>,
            artists: &[YtmArtistCard],
        ) {
            for a in artists {
                items.push((a.browse_id.clone(), false, a.artwork_url.clone()));
            }
        }

        fn push_playlists_art_pairs(
            items: &mut Vec<(String, bool, Option<String>)>,
            playlists: &[YtmPlaylistCard],
        ) {
            for p in playlists {
                items.push((p.browse_id.clone(), false, p.artwork_url.clone()));
            }
        }

        fn prefetch_ytm_tracks_art(&mut self, tracks: &[YtmTrack]) -> Task<Message> {
            let items = Self::tracks_art_pairs(tracks);
            self.prefetch_ytm_pairs(items)
        }

        fn prefetch_ytm_playlists_art(&mut self, playlists: &[YtmPlaylistCard]) -> Task<Message> {
            let mut items = Vec::new();
            Self::push_playlists_art_pairs(
                &mut items,
                &playlists[..playlists.len().min(MAX_PREFETCH_ART)],
            );
            self.prefetch_ytm_pairs(items)
        }

        fn prefetch_ytm_search_art(&mut self, res: &YtmSearchResults) -> Task<Message> {
            let mut items = Vec::new();
            for t in &res.tracks {
                items.push((t.video_id.clone(), true, t.artwork_url.clone()));
            }
            Self::push_albums_art_pairs(&mut items, &res.albums);
            Self::push_artists_art_pairs(&mut items, &res.artists);
            Self::push_playlists_art_pairs(&mut items, &res.playlists);
            self.prefetch_ytm_pairs(items)
        }

        fn prefetch_ytm_collection_art(&mut self, col: &YtmCollectionDetail) -> Task<Message> {
            let mut items = vec![(col.browse_id.clone(), false, col.artwork_url.clone())];
            for t in &col.tracks {
                items.push((t.video_id.clone(), true, t.artwork_url.clone()));
            }
            self.prefetch_ytm_pairs(items)
        }

        fn prefetch_ytm_artist_art(&mut self, ar: &YtmArtistDetail) -> Task<Message> {
            let mut items = vec![(ar.browse_id.clone(), false, ar.artwork_url.clone())];
            for t in &ar.top_songs {
                items.push((t.video_id.clone(), true, t.artwork_url.clone()));
            }
            for a in &ar.albums {
                items.push((a.browse_id.clone(), false, a.artwork_url.clone()));
            }
            for s in &ar.singles {
                items.push((s.browse_id.clone(), false, s.artwork_url.clone()));
            }
            self.prefetch_ytm_pairs(items)
        }

        fn push_ytm_detail_and_scroll(
            &mut self,
            page: YtmDetailPage,
            art_task: Task<Message>,
        ) -> Task<Message> {
            if self.ytm.detail_stack.len() >= MAX_DETAIL_STACK {
                self.ytm.detail_stack.remove(0);
            }
            self.ytm.detail_stack.push(page);
            batch_tasks(vec![
                art_task,
                operation::scroll_to(
                    iced::widget::Id::new(crate::features::ytm::YTM_DETAIL_SCROLL),
                    iced::widget::scrollable::AbsoluteOffset { x: 0.0, y: 0.0 },
                ),
            ])
        }

        fn push_ytm_collection_detail(&mut self, col: YtmCollectionDetail) -> Task<Message> {
            let art_task = self.prefetch_ytm_collection_art(&col);
            self.push_ytm_detail_and_scroll(YtmDetailPage::collection(col), art_task)
        }

        fn push_ytm_artist_detail(&mut self, artist: YtmArtistDetail) -> Task<Message> {
            let art_task = self.prefetch_ytm_artist_art(&artist);
            self.push_ytm_detail_and_scroll(YtmDetailPage::artist(artist), art_task)
        }

        pub(crate) fn handle_ytm_message(&mut self, msg: YtmMsg) -> Task<Message> {
            match msg {
                YtmMsg::SelectSubTab(tab) => {
                    self.ytm.sub_tab = tab;
                    self.ytm.detail_stack.clear();
                    self.ytm.detail_error = None;
                    self.ytm.detail_loading = false;
                    self.ytm.detail_loading_title = None;
                    self.ytm.detail_gen = self.ytm.detail_gen.wrapping_add(1);
                    match tab {
                        YtmSubTab::Home => {
                            if !self.ytm.home_loaded && !self.ytm.home_loading {
                                return self.handle_ytm_message(YtmMsg::LoadHome { refresh: false });
                            }
                        }
                        YtmSubTab::Explore => {
                            if !self.ytm.explore_loaded && !self.ytm.explore_loading {
                                return self
                                    .handle_ytm_message(YtmMsg::LoadExplore { refresh: false });
                            }
                        }
                        YtmSubTab::Library => {
                            if self.ytm_auth.signed_in
                                && !self.ytm.library_loaded
                                && !self.ytm.library_loading
                            {
                                return self
                                    .handle_ytm_message(YtmMsg::LoadLibrary { refresh: false });
                            }
                        }
                        YtmSubTab::Search => {}
                    }
                    Task::none()
                }
                YtmMsg::LoadHome { refresh } => {
                    if self.ytm.home_loading && !refresh {
                        return Task::none();
                    }
                    self.ytm.home_gen = self.ytm.home_gen.wrapping_add(1);
                    let generation = self.ytm.home_gen;
                    let epoch = self.ytm_auth.auth_epoch;
                    let auth = self.ytm_auth_ctx.clone();
                    self.ytm.home_loading = true;
                    self.ytm.home_error = None;
                    self.ytm.home_more_failed = false;
                    if refresh {
                        self.ytm.home_continuation = None;
                        self.ytm_art.clear_failed();
                    }
                    Task::perform(
                        tokio::task::spawn_blocking(move || {
                            InnertubeClient::shared()
                                .fetch_home(None, auth.as_ref())
                                .map_err(map_ytm_err)
                        }),
                        move |join| {
                            let res =
                                join.unwrap_or_else(|_| Err((false, "task failed".to_owned())));
                            Message::Ytm(YtmMsg::HomeLoaded(generation, epoch, false, res))
                        },
                    )
                }
                YtmMsg::LoadMoreHome => {
                    if self.ytm.home_loading {
                        return Task::none();
                    }
                    let Some(token) = self.ytm.home_continuation.clone() else {
                        return Task::none();
                    };
                    self.ytm.home_gen = self.ytm.home_gen.wrapping_add(1);
                    let generation = self.ytm.home_gen;
                    let epoch = self.ytm_auth.auth_epoch;
                    let auth = self.ytm_auth_ctx.clone();
                    self.ytm.home_loading = true;
                    self.ytm.home_more_failed = false;
                    Task::perform(
                        tokio::task::spawn_blocking(move || {
                            InnertubeClient::shared()
                                .fetch_home(Some(&token), auth.as_ref())
                                .map_err(map_ytm_err)
                        }),
                        move |join| {
                            let res =
                                join.unwrap_or_else(|_| Err((false, "task failed".to_owned())));
                            Message::Ytm(YtmMsg::HomeLoaded(generation, epoch, true, res))
                        },
                    )
                }
                YtmMsg::HomeLoaded(generation, epoch, append, res) => {
                    if generation != self.ytm.home_gen {
                        return Task::none();
                    }
                    self.ytm.home_loading = false;
                    match res {
                        Ok(feed) => {
                            self.ytm.home_error = None;
                            self.ytm.home_more_failed = false;
                            self.ytm.home_loaded = true;
                            let requested = if append {
                                self.ytm.home_continuation.take()
                            } else {
                                self.ytm.home_shelves.clear();
                                None
                            };
                            let old_len = self.ytm.home_shelves.len();
                            let added = extend_dedup_capped(
                                &mut self.ytm.home_shelves,
                                feed.shelves,
                                MAX_FEED_SHELVES,
                                |s| &s.title,
                            );
                            self.ytm.home_continuation = next_continuation(
                                feed.continuation,
                                requested.as_deref(),
                                added,
                                self.ytm.home_shelves.len(),
                                MAX_FEED_SHELVES,
                            );
                            let pairs = Self::shelves_art_pairs(&self.ytm.home_shelves[old_len..]);
                            self.prefetch_ytm_pairs(pairs)
                        }
                        Err((auth_expired, err)) => {
                            self.report_auth_expired_if_needed(epoch, auth_expired, &err);
                            if append {
                                self.ytm.home_more_failed = true;
                                self.toasts.push(NoticeKind::Error, err)
                            } else {
                                self.ytm.home_error = Some(err);
                                Task::none()
                            }
                        }
                    }
                }
                YtmMsg::LoadExplore { refresh } => {
                    if self.ytm.explore_loading && !refresh {
                        return Task::none();
                    }
                    self.ytm.explore_gen = self.ytm.explore_gen.wrapping_add(1);
                    let generation = self.ytm.explore_gen;
                    let epoch = self.ytm_auth.auth_epoch;
                    let auth = self.ytm_auth_ctx.clone();
                    self.ytm.explore_loading = true;
                    self.ytm.explore_error = None;
                    self.ytm.explore_more_failed = false;
                    if refresh {
                        self.ytm.explore_continuation = None;
                        self.ytm_art.clear_failed();
                    }
                    Task::perform(
                        tokio::task::spawn_blocking(move || {
                            InnertubeClient::shared()
                                .fetch_explore(None, auth.as_ref())
                                .map_err(map_ytm_err)
                        }),
                        move |join| {
                            let res =
                                join.unwrap_or_else(|_| Err((false, "task failed".to_owned())));
                            Message::Ytm(YtmMsg::ExploreLoaded(generation, epoch, false, res))
                        },
                    )
                }
                YtmMsg::LoadMoreExplore => {
                    if self.ytm.explore_loading {
                        return Task::none();
                    }
                    let Some(token) = self.ytm.explore_continuation.clone() else {
                        return Task::none();
                    };
                    self.ytm.explore_gen = self.ytm.explore_gen.wrapping_add(1);
                    let generation = self.ytm.explore_gen;
                    let epoch = self.ytm_auth.auth_epoch;
                    let auth = self.ytm_auth_ctx.clone();
                    self.ytm.explore_loading = true;
                    self.ytm.explore_more_failed = false;
                    Task::perform(
                        tokio::task::spawn_blocking(move || {
                            InnertubeClient::shared()
                                .fetch_explore(Some(&token), auth.as_ref())
                                .map_err(map_ytm_err)
                        }),
                        move |join| {
                            let res =
                                join.unwrap_or_else(|_| Err((false, "task failed".to_owned())));
                            Message::Ytm(YtmMsg::ExploreLoaded(generation, epoch, true, res))
                        },
                    )
                }
                YtmMsg::ExploreLoaded(generation, epoch, append, res) => {
                    if generation != self.ytm.explore_gen {
                        return Task::none();
                    }
                    self.ytm.explore_loading = false;
                    match res {
                        Ok(feed) => {
                            self.ytm.explore_error = None;
                            self.ytm.explore_more_failed = false;
                            self.ytm.explore_loaded = true;
                            let requested = if append {
                                self.ytm.explore_continuation.take()
                            } else {
                                self.ytm.explore_shelves.clear();
                                None
                            };
                            let old_len = self.ytm.explore_shelves.len();
                            let added = extend_dedup_capped(
                                &mut self.ytm.explore_shelves,
                                feed.shelves,
                                MAX_FEED_SHELVES,
                                |s| &s.title,
                            );
                            self.ytm.explore_continuation = next_continuation(
                                feed.continuation,
                                requested.as_deref(),
                                added,
                                self.ytm.explore_shelves.len(),
                                MAX_FEED_SHELVES,
                            );
                            let pairs =
                                Self::shelves_art_pairs(&self.ytm.explore_shelves[old_len..]);
                            self.prefetch_ytm_pairs(pairs)
                        }
                        Err((auth_expired, err)) => {
                            self.report_auth_expired_if_needed(epoch, auth_expired, &err);
                            if append {
                                self.ytm.explore_more_failed = true;
                                self.toasts.push(NoticeKind::Error, err)
                            } else {
                                self.ytm.explore_error = Some(err);
                                Task::none()
                            }
                        }
                    }
                }
                YtmMsg::LoadLibrary { refresh } => {
                    let Some(auth) = self.ytm_auth_ctx.clone() else {
                        self.ytm.library_loading = false;
                        return Task::none();
                    };
                    if self.ytm.library_loading && !refresh {
                        return Task::none();
                    }
                    self.ytm.liked_loading_more = false;
                    self.ytm.liked_more_failed = false;
                    if refresh {
                        self.ytm.liked_continuation = None;
                        self.ytm_art.clear_failed();
                    }
                    self.ytm.library_gen = self.ytm.library_gen.wrapping_add(1);
                    let generation = self.ytm.library_gen;
                    let epoch = self.ytm_auth.auth_epoch;
                    self.ytm.library_loading = true;
                    self.ytm.library_error = None;
                    Task::perform(
                        tokio::task::spawn_blocking(move || {
                            let client = InnertubeClient::shared();
                            std::thread::scope(|s| {
                                let songs_h = s.spawn(|| {
                                    client
                                        .fetch_liked_songs_page(None, &auth)
                                        .map_err(map_ytm_err)
                                });
                                let playlists_h = s.spawn(|| {
                                    client.fetch_library_playlists(&auth).map_err(map_ytm_err)
                                });
                                let (songs, liked_cont) = songs_h
                                    .join()
                                    .unwrap_or_else(|_| Err((false, "task failed".to_owned())))?;
                                let playlists = playlists_h
                                    .join()
                                    .unwrap_or_else(|_| Err((false, "task failed".to_owned())))?;
                                Ok((songs, liked_cont, playlists))
                            })
                        }),
                        move |join| {
                            let res =
                                join.unwrap_or_else(|_| Err((false, "task failed".to_owned())));
                            Message::Ytm(YtmMsg::LibraryLoaded(generation, epoch, res))
                        },
                    )
                }
                YtmMsg::LibraryLoaded(generation, epoch, res) => {
                    if generation != self.ytm.library_gen {
                        return Task::none();
                    }
                    self.ytm.library_loading = false;
                    match res {
                        Ok((mut songs, liked_cont, playlists)) => {
                            self.ytm.library_error = None;
                            self.ytm.liked_more_failed = false;
                            self.ytm.liked_loading_more = false;
                            self.ytm.library_loaded = true;
                            if songs.len() > MAX_COLLECTION_TRACKS {
                                songs.truncate(MAX_COLLECTION_TRACKS);
                            }
                            let total = songs.len();
                            self.ytm.liked_continuation = next_continuation(
                                liked_cont,
                                None,
                                total,
                                total,
                                MAX_COLLECTION_TRACKS,
                            );
                            self.ytm.liked_videos =
                                songs.iter().map(|t| t.video_id.clone()).collect();
                            let t1 = self.prefetch_ytm_tracks_art(&songs);
                            let t2 = self.prefetch_ytm_playlists_art(&playlists);
                            self.ytm.liked_songs = Arc::from(songs);
                            self.ytm.library_playlists = playlists;
                            batch_tasks(vec![t1, t2])
                        }
                        Err((auth_expired, err)) => {
                            self.report_auth_expired_if_needed(epoch, auth_expired, &err);
                            self.ytm.library_error = Some(err);
                            Task::none()
                        }
                    }
                }
                YtmMsg::LoadMoreLikedSongs => {
                    if self.ytm.library_loading || self.ytm.liked_loading_more {
                        return Task::none();
                    }
                    let Some(auth) = self.ytm_auth_ctx.clone() else {
                        return Task::none();
                    };
                    let Some(token) = self.ytm.liked_continuation.clone() else {
                        return Task::none();
                    };
                    self.ytm.library_gen = self.ytm.library_gen.wrapping_add(1);
                    let generation = self.ytm.library_gen;
                    let epoch = self.ytm_auth.auth_epoch;
                    self.ytm.liked_loading_more = true;
                    self.ytm.liked_more_failed = false;
                    Task::perform(
                        tokio::task::spawn_blocking(move || {
                            InnertubeClient::shared()
                                .fetch_liked_songs_page(Some(&token), &auth)
                                .map_err(map_ytm_err)
                        }),
                        move |join| {
                            let res =
                                join.unwrap_or_else(|_| Err((false, "task failed".to_owned())));
                            Message::Ytm(YtmMsg::LikedSongsMoreLoaded(generation, epoch, res))
                        },
                    )
                }
                YtmMsg::LikedSongsMoreLoaded(generation, epoch, res) => {
                    if generation != self.ytm.library_gen {
                        return Task::none();
                    }
                    self.ytm.liked_loading_more = false;
                    match res {
                        Ok((more_songs, next_tok)) => {
                            self.ytm.liked_more_failed = false;
                            let requested = self.ytm.liked_continuation.take();
                            let mut all_songs = self.ytm.liked_songs.to_vec();
                            let old_len = all_songs.len();
                            let added = extend_dedup_capped(
                                &mut all_songs,
                                more_songs,
                                MAX_COLLECTION_TRACKS,
                                |t| &t.video_id,
                            );
                            self.ytm.liked_continuation = next_continuation(
                                next_tok,
                                requested.as_deref(),
                                added,
                                all_songs.len(),
                                MAX_COLLECTION_TRACKS,
                            );
                            if added > 0 {
                                for t in &all_songs[old_len..] {
                                    self.ytm.liked_videos.insert(t.video_id.clone());
                                }
                                let pairs = Self::tracks_art_pairs(&all_songs[old_len..]);
                                self.ytm.liked_songs = Arc::from(all_songs);
                                self.prefetch_ytm_pairs(pairs)
                            } else {
                                Task::none()
                            }
                        }
                        Err((auth_expired, err)) => {
                            self.report_auth_expired_if_needed(epoch, auth_expired, &err);
                            self.ytm.liked_more_failed = true;
                            self.toasts.push(NoticeKind::Error, err)
                        }
                    }
                }
                YtmMsg::ToggleLike(video_id) => {
                    let Some(auth) = self.ytm_auth_ctx.clone() else {
                        return self.toasts.push(
                            NoticeKind::Info,
                            "Sign in to YouTube Music to like songs".to_owned(),
                        );
                    };
                    if !self.ytm_auth.signed_in || self.ytm_auth.needs_reauth.is_some() {
                        return Task::none();
                    }
                    let want_liked = !self.ytm.liked_videos.contains(&video_id);
                    if want_liked {
                        self.ytm.liked_videos.insert(video_id.clone());
                    } else {
                        self.ytm.liked_videos.remove(&video_id);
                    }
                    let epoch = self.ytm_auth.auth_epoch;
                    let vid_req = video_id.clone();
                    Task::perform(
                        tokio::task::spawn_blocking(move || {
                            InnertubeClient::shared()
                                .set_like_status(&vid_req, want_liked, &auth)
                                .map_err(map_ytm_err)
                        }),
                        move |join| {
                            let res =
                                join.unwrap_or_else(|_| Err((false, "task failed".to_owned())));
                            Message::Ytm(YtmMsg::LikeToggled {
                                video_id,
                                liked: want_liked,
                                auth_epoch: epoch,
                                res,
                            })
                        },
                    )
                }
                YtmMsg::LikeToggled {
                    video_id,
                    liked,
                    auth_epoch,
                    res,
                } => {
                    if auth_epoch != self.ytm_auth.auth_epoch {
                        return Task::none();
                    }
                    match res {
                        Ok(()) => {
                            self.ytm.library_loaded = false;
                            Task::none()
                        }
                        Err((auth_expired, err)) => {
                            if liked {
                                self.ytm.liked_videos.remove(&video_id);
                            } else {
                                self.ytm.liked_videos.insert(video_id);
                            }
                            self.report_auth_expired_if_needed(auth_epoch, auth_expired, &err);
                            self.toasts.push(NoticeKind::Error, err)
                        }
                    }
                }
                YtmMsg::QueryChanged(q) => {
                    self.ytm.query = q;
                    Task::none()
                }
                YtmMsg::ClearQuery => {
                    self.ytm.query.clear();
                    self.ytm.error = None;
                    self.ytm.search_results = YtmSearchResults::default();
                    self.ytm.search_tracks = Arc::default();
                    self.ytm.search_gen = self.ytm.search_gen.wrapping_add(1);
                    self.ytm.loading = false;
                    self.ytm.search_loading_more = false;
                    self.ytm.search_more_failed = false;
                    Task::none()
                }
                YtmMsg::SetSearchFilter(filter) => {
                    if self.ytm.search_filter == filter {
                        return Task::none();
                    }
                    self.ytm.search_filter = filter;
                    let q = self.ytm.query.trim();
                    if !q.is_empty() && parse_ytm_url(q).is_err() {
                        return self.handle_ytm_message(YtmMsg::SubmitQuery);
                    }
                    Task::none()
                }
                YtmMsg::ProbeTools => {
                    let _ = self.cmd_tx.send(ControllerCommand::ProbeYtmTools);
                    Task::none()
                }
                YtmMsg::SubmitQuery => {
                    let q = self.ytm.query.trim().to_owned();
                    if q.is_empty() {
                        self.ytm.error = None;
                        self.ytm.loading = false;
                        self.ytm.search_loading_more = false;
                        self.ytm.search_more_failed = false;
                        return Task::none();
                    }
                    self.ytm.sub_tab = YtmSubTab::Search;
                    self.ytm.detail_stack.clear();
                    self.ytm.detail_loading = false;
                    self.ytm.detail_loading_title = None;
                    self.ytm.detail_error = None;
                    self.ytm.search_gen = self.ytm.search_gen.wrapping_add(1);
                    let generation = self.ytm.search_gen;
                    let epoch = self.ytm_auth.auth_epoch;
                    let auth = self.ytm_auth_ctx.clone();
                    let filter = self.ytm.search_filter;
                    self.ytm.loading = true;
                    self.ytm.search_loading_more = false;
                    self.ytm.search_more_failed = false;
                    self.ytm.search_results.continuation = None;
                    self.ytm.error = None;

                    if let Ok(parsed) = parse_ytm_url(&q) {
                        return Task::perform(
                            tokio::task::spawn_blocking(move || {
                                let client = InnertubeClient::shared();
                                match parsed {
                                    YtmParsedUrl::Video { video_id, .. } => client
                                        .fetch_watch_track(&video_id, auth.as_ref())
                                        .map(|t| vec![t])
                                        .map_err(map_ytm_err),
                                    YtmParsedUrl::Playlist { list_id } => client
                                        .fetch_playlist_tracks(&list_id, auth.as_ref())
                                        .map(|d| d.tracks)
                                        .map_err(map_ytm_err),
                                }
                            }),
                            move |join| {
                                let res =
                                    join.unwrap_or_else(|_| Err((false, "task failed".to_owned())));
                                Message::Ytm(YtmMsg::UrlResolvedPlay(generation, epoch, res))
                            },
                        );
                    }

                    Task::perform(
                        tokio::task::spawn_blocking(move || {
                            InnertubeClient::shared()
                                .search(&q, filter, auth.as_ref())
                                .map_err(map_ytm_err)
                        }),
                        move |join| {
                            let res =
                                join.unwrap_or_else(|_| Err((false, "task failed".to_owned())));
                            Message::Ytm(YtmMsg::SearchResultsDone(generation, epoch, res))
                        },
                    )
                }
                YtmMsg::LoadMoreSearch => {
                    if self.ytm.loading || self.ytm.search_loading_more {
                        return Task::none();
                    }
                    let q = self.ytm.query.trim();
                    if q.is_empty() || parse_ytm_url(q).is_ok() {
                        return Task::none();
                    }
                    let Some(token) = self.ytm.search_results.continuation.clone() else {
                        return Task::none();
                    };
                    self.ytm.search_gen = self.ytm.search_gen.wrapping_add(1);
                    let generation = self.ytm.search_gen;
                    let epoch = self.ytm_auth.auth_epoch;
                    let auth = self.ytm_auth_ctx.clone();
                    let filter = self.ytm.search_filter;
                    self.ytm.search_loading_more = true;
                    self.ytm.search_more_failed = false;
                    Task::perform(
                        tokio::task::spawn_blocking(move || {
                            InnertubeClient::shared()
                                .search_continuation(&token, filter, auth.as_ref())
                                .map_err(map_ytm_err)
                        }),
                        move |join| {
                            let res =
                                join.unwrap_or_else(|_| Err((false, "task failed".to_owned())));
                            Message::Ytm(YtmMsg::SearchMoreLoaded(generation, epoch, res))
                        },
                    )
                }
                YtmMsg::UrlResolvedPlay(generation, epoch, res) => {
                    if generation != self.ytm.search_gen {
                        return Task::none();
                    }
                    self.ytm.loading = false;
                    match res {
                        Ok(tracks) if !tracks.is_empty() => {
                            let n = tracks.len();
                            self.ytm.error = None;
                            self.ytm.search_filter = YtmSearchFilter::Songs;
                            self.ytm.search_tracks = Arc::from(tracks.as_slice());
                            self.ytm.search_results = YtmSearchResults {
                                tracks: tracks.clone(),
                                ..Default::default()
                            };
                            let art_task = self.prefetch_ytm_tracks_art(&tracks);
                            let playable: Vec<PlayableTrack> =
                                tracks.into_iter().map(PlayableTrack::YouTubeMusic).collect();
                            let _ = self.cmd_tx.send(ControllerCommand::PlayTrackList {
                                tracks: playable,
                                start_index: Some(0),
                                shuffle: Some(false),
                            });
                            if n > 1 {
                                batch_tasks(vec![
                                    art_task,
                                    self.toasts.push(
                                        NoticeKind::Success,
                                        format!("Queued {n} YouTube Music tracks"),
                                    ),
                                ])
                            } else {
                                art_task
                            }
                        }
                        Ok(_) => {
                            let msg = "No playable tracks found at that YouTube link".to_owned();
                            self.ytm.error = Some(msg.clone());
                            self.toasts.push(NoticeKind::Warn, msg)
                        }
                        Err((auth_expired, err)) => {
                            self.report_auth_expired_if_needed(epoch, auth_expired, &err);
                            self.ytm.error = Some(err.clone());
                            self.toasts.push(NoticeKind::Error, err)
                        }
                    }
                }
                YtmMsg::SearchResultsDone(generation, epoch, res) => {
                    if generation != self.ytm.search_gen {
                        return Task::none();
                    }
                    self.ytm.loading = false;
                    match res {
                        Ok(mut results) => {
                            self.ytm.error = None;
                            self.ytm.search_more_failed = false;
                            self.ytm.search_loading_more = false;
                            let total = results.tracks.len()
                                + results.albums.len()
                                + results.artists.len()
                                + results.playlists.len();
                            results.continuation = next_continuation(
                                results.continuation.take(),
                                None,
                                total,
                                total,
                                MAX_SEARCH_TOTAL,
                            );
                            let art_task = self.prefetch_ytm_search_art(&results);
                            self.ytm.search_tracks = Arc::from(results.tracks.as_slice());
                            self.ytm.search_results = results;
                            art_task
                        }
                        Err((auth_expired, err)) => {
                            self.report_auth_expired_if_needed(epoch, auth_expired, &err);
                            self.ytm.error = Some(err.clone());
                            self.toasts.push(NoticeKind::Error, err)
                        }
                    }
                }
                YtmMsg::SearchMoreLoaded(generation, epoch, res) => {
                    if generation != self.ytm.search_gen {
                        return Task::none();
                    }
                    self.ytm.search_loading_more = false;
                    match res {
                        Ok(results) => {
                            self.ytm.search_more_failed = false;
                            let requested = self.ytm.search_results.continuation.take();
                            let old_t = self.ytm.search_results.tracks.len();
                            let old_al = self.ytm.search_results.albums.len();
                            let old_ar = self.ytm.search_results.artists.len();
                            let old_pl = self.ytm.search_results.playlists.len();
                            let added_t = extend_dedup_capped(
                                &mut self.ytm.search_results.tracks,
                                results.tracks,
                                MAX_SEARCH_TOTAL,
                                |t| &t.video_id,
                            );
                            let added_al = extend_dedup_capped(
                                &mut self.ytm.search_results.albums,
                                results.albums,
                                MAX_SEARCH_TOTAL,
                                |a| &a.browse_id,
                            );
                            let added_ar = extend_dedup_capped(
                                &mut self.ytm.search_results.artists,
                                results.artists,
                                MAX_SEARCH_TOTAL,
                                |a| &a.browse_id,
                            );
                            let added_pl = extend_dedup_capped(
                                &mut self.ytm.search_results.playlists,
                                results.playlists,
                                MAX_SEARCH_TOTAL,
                                |p| &p.browse_id,
                            );
                            if added_t > 0 {
                                self.ytm.search_tracks =
                                    Arc::from(self.ytm.search_results.tracks.as_slice());
                            }
                            let added = added_t + added_al + added_ar + added_pl;
                            let total = self.ytm.search_results.tracks.len()
                                + self.ytm.search_results.albums.len()
                                + self.ytm.search_results.artists.len()
                                + self.ytm.search_results.playlists.len();
                            self.ytm.search_results.continuation = next_continuation(
                                results.continuation,
                                requested.as_deref(),
                                added,
                                total,
                                MAX_SEARCH_TOTAL,
                            );
                            let mut pairs =
                                Self::tracks_art_pairs(&self.ytm.search_results.tracks[old_t..]);
                            Self::push_albums_art_pairs(
                                &mut pairs,
                                &self.ytm.search_results.albums[old_al..],
                            );
                            Self::push_artists_art_pairs(
                                &mut pairs,
                                &self.ytm.search_results.artists[old_ar..],
                            );
                            Self::push_playlists_art_pairs(
                                &mut pairs,
                                &self.ytm.search_results.playlists[old_pl..],
                            );
                            self.prefetch_ytm_pairs(pairs)
                        }
                        Err((auth_expired, err)) => {
                            self.report_auth_expired_if_needed(epoch, auth_expired, &err);
                            self.ytm.search_more_failed = true;
                            self.toasts.push(NoticeKind::Error, err)
                        }
                    }
                }
                YtmMsg::OpenCollection {
                    browse_id,
                    title_hint,
                } => {
                    self.show_tab(Tab::YouTubeMusic);
                    let canonical = canonical_collection_id(&browse_id).into_owned();
                    if canonical.is_empty() {
                        return self
                            .toasts
                            .push(NoticeKind::Warn, format!("Unavailable item · {title_hint}"));
                    }
                    if self
                        .ytm
                        .detail_stack
                        .last()
                        .is_some_and(|p| p.browse_id() == canonical)
                    {
                        return Task::none();
                    }
                    if let Some(cached) = self.ytm.get_cached_collection(&canonical) {
                        self.ytm.detail_gen = self.ytm.detail_gen.wrapping_add(1);
                        self.ytm.detail_loading = false;
                        self.ytm.detail_loading_title = None;
                        self.ytm.detail_error = None;
                        return self.push_ytm_collection_detail(cached);
                    }
                    self.ytm.detail_gen = self.ytm.detail_gen.wrapping_add(1);
                    let generation = self.ytm.detail_gen;
                    let epoch = self.ytm_auth.auth_epoch;
                    let auth = self.ytm_auth_ctx.clone();
                    self.ytm.detail_loading = true;
                    self.ytm.detail_loading_title =
                        (!title_hint.trim().is_empty()).then_some(title_hint);
                    self.ytm.detail_error = None;
                    Task::perform(
                        tokio::task::spawn_blocking(move || {
                            InnertubeClient::shared()
                                .fetch_collection_page(&canonical, None, auth.as_ref())
                                .map_err(map_ytm_err)
                        }),
                        move |join| {
                            let res =
                                join.unwrap_or_else(|_| Err((false, "task failed".to_owned())));
                            Message::Ytm(YtmMsg::CollectionLoaded(generation, epoch, res))
                        },
                    )
                }
                YtmMsg::CollectionLoaded(generation, epoch, res) => {
                    if generation != self.ytm.detail_gen {
                        return Task::none();
                    }
                    self.ytm.detail_loading = false;
                    self.ytm.detail_loading_title = None;
                    match res {
                        Ok(mut col) => {
                            self.ytm.detail_error = None;
                            let total = col.tracks.len();
                            col.continuation = next_continuation(
                                col.continuation.take(),
                                None,
                                total,
                                total,
                                MAX_COLLECTION_TRACKS,
                            );
                            if !col.browse_id.is_empty() {
                                self.ytm
                                    .put_cached_collection(col.browse_id.clone(), col.clone());
                            }
                            self.push_ytm_collection_detail(col)
                        }
                        Err((auth_expired, err)) => {
                            self.report_auth_expired_if_needed(epoch, auth_expired, &err);
                            self.ytm.detail_error = Some(err.clone());
                            self.toasts.push(NoticeKind::Error, err)
                        }
                    }
                }
                YtmMsg::LoadMoreCollection => {
                    if self.ytm.detail_loading {
                        return Task::none();
                    }
                    let Some(YtmDetailPage::Collection {
                        detail,
                        loading_more,
                        more_failed,
                        ..
                    }) = self.ytm.detail_stack.last_mut()
                    else {
                        return Task::none();
                    };
                    if *loading_more {
                        return Task::none();
                    }
                    let Some(token) = detail.continuation.clone() else {
                        return Task::none();
                    };
                    let browse_id = detail.browse_id.clone();
                    *loading_more = true;
                    *more_failed = false;
                    self.ytm.detail_gen = self.ytm.detail_gen.wrapping_add(1);
                    let generation = self.ytm.detail_gen;
                    let epoch = self.ytm_auth.auth_epoch;
                    let auth = self.ytm_auth_ctx.clone();
                    let req_id = browse_id.clone();
                    Task::perform(
                        tokio::task::spawn_blocking(move || {
                            InnertubeClient::shared()
                                .fetch_collection_page(&req_id, Some(&token), auth.as_ref())
                                .map_err(map_ytm_err)
                        }),
                        move |join| {
                            let res =
                                join.unwrap_or_else(|_| Err((false, "task failed".to_owned())));
                            Message::Ytm(YtmMsg::CollectionMoreLoaded(
                                generation, epoch, browse_id, res,
                            ))
                        },
                    )
                }
                YtmMsg::CollectionMoreLoaded(generation, epoch, browse_id, res) => {
                    if generation != self.ytm.detail_gen {
                        return Task::none();
                    }
                    let Some(YtmDetailPage::Collection {
                        detail,
                        tracks,
                        loading_more,
                        more_failed,
                    }) = self.ytm.detail_stack.last_mut()
                    else {
                        return Task::none();
                    };
                    if detail.browse_id != browse_id {
                        return Task::none();
                    }
                    *loading_more = false;
                    match res {
                        Ok(next_page) => {
                            *more_failed = false;
                            let requested = detail.continuation.take();
                            let old_len = detail.tracks.len();
                            let added = extend_dedup_capped(
                                &mut detail.tracks,
                                next_page.tracks,
                                MAX_COLLECTION_TRACKS,
                                |t| &t.video_id,
                            );
                            detail.continuation = next_continuation(
                                next_page.continuation,
                                requested.as_deref(),
                                added,
                                detail.tracks.len(),
                                MAX_COLLECTION_TRACKS,
                            );
                            if added > 0 {
                                *tracks = Arc::from(detail.tracks.as_slice());
                            }
                            let updated_detail = detail.clone();
                            let pairs = Self::tracks_art_pairs(&detail.tracks[old_len..]);
                            if !updated_detail.browse_id.is_empty() {
                                self.ytm.put_cached_collection(
                                    updated_detail.browse_id.clone(),
                                    updated_detail,
                                );
                            }
                            self.prefetch_ytm_pairs(pairs)
                        }
                        Err((auth_expired, err)) => {
                            *more_failed = true;
                            self.report_auth_expired_if_needed(epoch, auth_expired, &err);
                            self.toasts.push(NoticeKind::Error, err)
                        }
                    }
                }
                YtmMsg::OpenArtist {
                    browse_id,
                    name_hint,
                } => {
                    self.show_tab(Tab::YouTubeMusic);
                    let trimmed = browse_id.trim().to_owned();
                    if trimmed.is_empty() {
                        return self.toasts.push(
                            NoticeKind::Warn,
                            format!("Artist page unavailable · {name_hint}"),
                        );
                    }
                    if self
                        .ytm
                        .detail_stack
                        .last()
                        .is_some_and(|p| p.browse_id() == trimmed)
                    {
                        return Task::none();
                    }
                    if let Some(cached) = self.ytm.get_cached_artist(&trimmed) {
                        self.ytm.detail_gen = self.ytm.detail_gen.wrapping_add(1);
                        self.ytm.detail_loading = false;
                        self.ytm.detail_loading_title = None;
                        self.ytm.detail_error = None;
                        return self.push_ytm_artist_detail(cached);
                    }
                    self.ytm.detail_gen = self.ytm.detail_gen.wrapping_add(1);
                    let generation = self.ytm.detail_gen;
                    let epoch = self.ytm_auth.auth_epoch;
                    let auth = self.ytm_auth_ctx.clone();
                    self.ytm.detail_loading = true;
                    self.ytm.detail_loading_title =
                        (!name_hint.trim().is_empty()).then_some(name_hint);
                    self.ytm.detail_error = None;
                    Task::perform(
                        tokio::task::spawn_blocking(move || {
                            InnertubeClient::shared()
                                .fetch_artist(&trimmed, auth.as_ref())
                                .map_err(map_ytm_err)
                        }),
                        move |join| {
                            let res =
                                join.unwrap_or_else(|_| Err((false, "task failed".to_owned())));
                            Message::Ytm(YtmMsg::ArtistLoaded(generation, epoch, res))
                        },
                    )
                }
                YtmMsg::ArtistLoaded(generation, epoch, res) => {
                    if generation != self.ytm.detail_gen {
                        return Task::none();
                    }
                    self.ytm.detail_loading = false;
                    self.ytm.detail_loading_title = None;
                    match res {
                        Ok(artist) => {
                            self.ytm.detail_error = None;
                            if !artist.browse_id.is_empty() {
                                self.ytm
                                    .put_cached_artist(artist.browse_id.clone(), artist.clone());
                            }
                            self.push_ytm_artist_detail(artist)
                        }
                        Err((auth_expired, err)) => {
                            self.report_auth_expired_if_needed(epoch, auth_expired, &err);
                            self.ytm.detail_error = Some(err.clone());
                            self.toasts.push(NoticeKind::Error, err)
                        }
                    }
                }
                YtmMsg::PopDetail => {
                    self.ytm.detail_stack.pop();
                    self.ytm.detail_loading = false;
                    self.ytm.detail_loading_title = None;
                    self.ytm.detail_error = None;
                    self.ytm.detail_gen = self.ytm.detail_gen.wrapping_add(1);
                    Task::none()
                }
                YtmMsg::PlayTracks(tracks, idx) => {
                    if idx < tracks.len() {
                        let playable: Vec<PlayableTrack> = tracks
                            .iter()
                            .cloned()
                            .map(PlayableTrack::YouTubeMusic)
                            .collect();
                        let _ = self.cmd_tx.send(ControllerCommand::PlayTrackList {
                            tracks: playable,
                            start_index: Some(idx),
                            shuffle: Some(false),
                        });
                    }
                    Task::none()
                }
                YtmMsg::ShuffleTracks(tracks) => {
                    if !tracks.is_empty() {
                        let playable: Vec<PlayableTrack> = tracks
                            .iter()
                            .cloned()
                            .map(PlayableTrack::YouTubeMusic)
                            .collect();
                        let _ = self.cmd_tx.send(ControllerCommand::PlayTrackList {
                            tracks: playable,
                            start_index: None,
                            shuffle: Some(true),
                        });
                    }
                    Task::none()
                }
                YtmMsg::PlayNext(track) => {
                    let _ = self.cmd_tx.send(ControllerCommand::PlayNextTracks(vec![
                        PlayableTrack::YouTubeMusic(track),
                    ]));
                    Task::none()
                }
                YtmMsg::Enqueue(track) => {
                    let _ = self.cmd_tx.send(ControllerCommand::EnqueueTracks(vec![
                        PlayableTrack::YouTubeMusic(track),
                    ]));
                    Task::none()
                }
                YtmMsg::PlayNextTracks(tracks) => {
                    if !tracks.is_empty() {
                        let playable: Vec<PlayableTrack> = tracks
                            .iter()
                            .cloned()
                            .map(PlayableTrack::YouTubeMusic)
                            .collect();
                        let _ = self
                            .cmd_tx
                            .send(ControllerCommand::PlayNextTracks(playable));
                    }
                    Task::none()
                }
                YtmMsg::EnqueueTracks(tracks) => {
                    if !tracks.is_empty() {
                        let playable: Vec<PlayableTrack> = tracks
                            .iter()
                            .cloned()
                            .map(PlayableTrack::YouTubeMusic)
                            .collect();
                        let _ = self
                            .cmd_tx
                            .send(ControllerCommand::EnqueueTracks(playable));
                    }
                    Task::none()
                }
                YtmMsg::StartRadio(track) => {
                    let _ = self.cmd_tx.send(ControllerCommand::StartYtmRadio(track));
                    Task::none()
                }
                YtmMsg::OpenInBrowser(video_id) => Task::perform(
                    tokio::task::spawn_blocking(move || {
                        open_ytm_watch_in_browser(&video_id).map_err(|e| e.to_string())
                    }),
                    |join| {
                        let res = join.unwrap_or_else(|_| Err("task failed".to_owned()));
                        Message::Ytm(YtmMsg::BrowserOpened(res))
                    },
                ),
                YtmMsg::BrowserOpened(res) => match res {
                    Ok(()) => Task::none(),
                    Err(err) => self.toasts.push(NoticeKind::Error, err),
                },
                YtmMsg::CopyLink(video_id) => match ytm_watch_url(&video_id) {
                    Ok(url) => Task::batch([
                        iced::clipboard::write(url),
                        self.toasts
                            .push(NoticeKind::Info, "Copied YouTube Music link".to_owned()),
                    ]),
                    Err(err) => self.toasts.push(NoticeKind::Error, err.to_string()),
                },
            }
        }
    }
}

#[cfg(all(test, feature = "youtube-music"))]
mod tests {
    use super::imp::{
        MAX_DETAIL_CACHE, YtmDetailPage, YtmUiState, extend_dedup_capped, next_continuation,
    };
    use azurose_core::YtmTrack;
    use azurose_linux::ytm::{YtmArtistDetail, YtmCollectionDetail};

    fn dummy_col(id: &str) -> YtmCollectionDetail {
        YtmCollectionDetail {
            browse_id: id.to_owned(),
            title: format!("Title {id}"),
            subtitle: String::new(),
            description: String::new(),
            artwork_url: None,
            is_album: id.starts_with("MPREb_"),
            artist_browse_id: None,
            tracks: Vec::new(),
            continuation: None,
        }
    }

    fn dummy_track(id: &str) -> YtmTrack {
        YtmTrack::new(id, id, "Artist", "Album", 180.0, None, None, None, None)
    }

    fn dummy_artist(id: &str) -> YtmArtistDetail {
        YtmArtistDetail {
            browse_id: id.to_owned(),
            name: format!("Artist {id}"),
            subscribers: None,
            description: String::new(),
            artwork_url: None,
            top_songs: Vec::new(),
            albums: Vec::new(),
            singles: Vec::new(),
        }
    }

    #[test]
    fn detail_lru_caches_hit_promote_evict_and_clear_on_auth_change() {
        let mut st = YtmUiState::default();
        for i in 0..MAX_DETAIL_CACHE {
            let id = format!("MPREb_{i}");
            st.put_cached_collection(id.clone(), dummy_col(&id));
        }
        // Promoting MPREb_0 before inserting another item should evict MPREb_1 instead of 0.
        assert_eq!(
            st.get_cached_collection("MPREb_0").map(|c| c.title),
            Some("Title MPREb_0".to_owned())
        );
        st.put_cached_collection("MPREb_extra".to_owned(), dummy_col("MPREb_extra"));
        assert!(st.get_cached_collection("MPREb_0").is_some());
        assert!(st.get_cached_collection("MPREb_1").is_none());
        assert!(st.get_cached_collection("MPREb_extra").is_some());

        st.put_cached_artist("UC_a".to_owned(), dummy_artist("UC_a"));
        assert!(st.get_cached_artist("UC_a").is_some());

        st.home_continuation = Some("cont_h".to_owned());
        st.home_more_failed = true;
        st.explore_continuation = Some("cont_e".to_owned());
        st.explore_more_failed = true;
        st.search_results.continuation = Some("cont_s".to_owned());
        st.search_loading_more = true;
        st.search_more_failed = true;
        st.liked_continuation = Some("cont_l".to_owned());
        st.liked_loading_more = true;
        st.liked_more_failed = true;
        let mut col = dummy_col("VL_1");
        col.continuation = Some("cont_c".to_owned());
        st.detail_stack.push(YtmDetailPage::Collection {
            tracks: col.tracks.clone().into(),
            detail: col,
            loading_more: true,
            more_failed: true,
        });

        st.reset_for_auth_change();
        assert!(st.get_cached_collection("MPREb_0").is_none());
        assert!(st.get_cached_artist("UC_a").is_none());
        assert!(st.home_continuation.is_none());
        assert!(!st.home_more_failed);
        assert!(st.explore_continuation.is_none());
        assert!(!st.explore_more_failed);
        assert!(st.search_results.continuation.is_none());
        assert!(!st.search_loading_more);
        assert!(!st.search_more_failed);
        assert!(st.liked_continuation.is_none());
        assert!(!st.liked_loading_more);
        assert!(!st.liked_more_failed);
        if let Some(YtmDetailPage::Collection {
            detail,
            loading_more,
            more_failed,
            ..
        }) = st.detail_stack.last()
        {
            assert!(detail.continuation.is_none());
            assert!(!loading_more);
            assert!(!more_failed);
        } else {
            panic!("expected collection page on stack");
        }
    }

    #[test]
    fn dedup_append_and_continuation_guards_stop_loops_and_respect_caps() {
        let mut list = vec![dummy_track("v1"), dummy_track("v2")];
        let added = extend_dedup_capped(
            &mut list,
            vec![
                dummy_track("v2"),
                dummy_track("v3"),
                dummy_track("v4"),
                dummy_track("v5"),
            ],
            4,
            |t| &t.video_id,
        );
        assert_eq!(added, 2);
        let ids: Vec<&str> = list.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, vec!["v1", "v2", "v3", "v4"]);

        assert_eq!(
            next_continuation(Some("next".into()), Some("prev"), 2, 10, 40),
            Some("next".to_owned())
        );
        assert_eq!(
            next_continuation(Some("next".into()), Some("prev"), 0, 10, 40),
            None
        );
        assert_eq!(
            next_continuation(Some("prev".into()), Some("prev"), 2, 10, 40),
            None
        );
        assert_eq!(
            next_continuation(Some("next".into()), Some("prev"), 2, 40, 40),
            None
        );
        assert_eq!(
            next_continuation(Some(String::new()), Some("prev"), 2, 10, 40),
            None
        );
    }
}

#[cfg(not(feature = "youtube-music"))]
mod imp {
    use std::sync::Arc;

    use azurose_core::YtmTrack;
    use iced::Task;

    use super::super::{App, Message};

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    #[allow(dead_code)]
    pub enum YtmSubTab {
        #[default]
        Home,
        Explore,
        Search,
        Library,
    }

    #[derive(Debug, Default)]
    pub struct YtmUiState {
        pub sub_tab: YtmSubTab,
        pub query: String,
    }

    impl YtmUiState {
        #[allow(dead_code)]
        pub fn is_liked(&self, _video_id: &str) -> bool {
            false
        }

        pub fn reset_for_auth_change(&mut self) {}
    }

    #[allow(dead_code)]
    #[derive(Debug, Clone)]
    pub enum YtmMsg {
        SelectSubTab(YtmSubTab),
        LoadHome { refresh: bool },
        LoadMoreHome,
        LoadExplore { refresh: bool },
        LoadMoreExplore,
        LoadLibrary { refresh: bool },
        LoadMoreLikedSongs,
        ToggleLike(String),
        QueryChanged(String),
        ClearQuery,
        SubmitQuery,
        LoadMoreSearch,
        OpenCollection {
            browse_id: String,
            title_hint: String,
        },
        LoadMoreCollection,
        OpenArtist {
            browse_id: String,
            name_hint: String,
        },
        PopDetail,
        PlayTracks(Arc<[YtmTrack]>, usize),
        ShuffleTracks(Arc<[YtmTrack]>),
        PlayNext(YtmTrack),
        Enqueue(YtmTrack),
        PlayNextTracks(Arc<[YtmTrack]>),
        EnqueueTracks(Arc<[YtmTrack]>),
        StartRadio(YtmTrack),
        OpenInBrowser(String),
        BrowserOpened(Result<(), String>),
        CopyLink(String),
        ProbeTools,
    }

    impl YtmMsg {
        pub const fn is_background(&self) -> bool {
            matches!(
                self,
                Self::LoadMoreHome
                    | Self::LoadMoreExplore
                    | Self::LoadMoreSearch
                    | Self::LoadMoreCollection
                    | Self::LoadMoreLikedSongs
                    | Self::BrowserOpened(..)
            )
        }
    }

    impl App {
        pub(crate) fn seed_ytm_shot(&mut self) {}

        pub(crate) fn ensure_ytm_home_loaded(&mut self) -> Task<Message> {
            Task::none()
        }

        pub(crate) fn open_ytm_artist_search(&mut self, _artist: String) -> Task<Message> {
            Task::none()
        }

        pub(crate) fn handle_ytm_message(&mut self, _msg: YtmMsg) -> Task<Message> {
            Task::none()
        }
    }
}

#[cfg(feature = "youtube-music")]
pub use imp::YtmDetailPage;
pub use imp::{YtmMsg, YtmSubTab, YtmUiState};
