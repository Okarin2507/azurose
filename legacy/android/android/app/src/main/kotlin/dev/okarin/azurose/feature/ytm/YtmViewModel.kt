package dev.okarin.azurose.feature.ytm

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.okarin.azurose.online.ytm.Ytm
import dev.okarin.azurose.online.ytm.YtmAuthStore
import dev.okarin.azurose.online.ytm.YtmException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChangedBy
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.azurose_ffi.YtmArtistInfo
import uniffi.azurose_ffi.YtmCollectionInfo
import uniffi.azurose_ffi.YtmPlaylistCardInfo
import uniffi.azurose_ffi.YtmSearchFilterInfo
import uniffi.azurose_ffi.YtmSearchResultsInfo
import uniffi.azurose_ffi.YtmShelfInfo
import uniffi.azurose_ffi.YtmTrackInfo

/** One remote page: what is loaded so far, whether more is coming, and the last failure. */
data class Remote<T>(
    val value: T? = null,
    val loading: Boolean = false,
    val error: String? = null,
    val continuation: String? = null,
) {
    val hasMore: Boolean get() = continuation != null
}

data class YtmLibrary(val playlists: List<YtmPlaylistCardInfo>, val liked: List<YtmTrackInfo>)

data class YtmSearch(
    val query: String = "",
    val submitted: String = "",
    val filter: YtmSearchFilterInfo = YtmSearchFilterInfo.SONGS,
    val results: Remote<YtmSearchResultsInfo> = Remote(),
)

enum class YtmSection(val label: String) { Home("Home"), Explore("Explore"), Library("Library") }

/**
 * State of the YouTube Music tab and its detail screens (desktop `features/ytm` + `controller/ytm`).
 * Pages are kept while the app runs so going back does not reload them; signing in or out drops
 * everything that depends on the account.
 */
class YtmViewModel(app: Application) : AndroidViewModel(app) {
    private val repo get() = Ytm.repository

    val account: StateFlow<YtmAuthStore.Account?> get() = Ytm.auth.account
    val authExpired: StateFlow<Boolean> get() = Ytm.auth.expired

    private val _section = MutableStateFlow(YtmSection.Home)
    val section: StateFlow<YtmSection> = _section.asStateFlow()

    private val _home = MutableStateFlow(Remote<List<YtmShelfInfo>>())
    val home: StateFlow<Remote<List<YtmShelfInfo>>> = _home.asStateFlow()

    private val _explore = MutableStateFlow(Remote<List<YtmShelfInfo>>())
    val explore: StateFlow<Remote<List<YtmShelfInfo>>> = _explore.asStateFlow()

    private val _library = MutableStateFlow(Remote<YtmLibrary>())
    val library: StateFlow<Remote<YtmLibrary>> = _library.asStateFlow()

    private val _search = MutableStateFlow(YtmSearch())
    val search: StateFlow<YtmSearch> = _search.asStateFlow()

    private val _collections = MutableStateFlow<Map<String, Remote<YtmCollectionInfo>>>(emptyMap())
    val collections: StateFlow<Map<String, Remote<YtmCollectionInfo>>> = _collections.asStateFlow()

    private val _artists = MutableStateFlow<Map<String, Remote<YtmArtistInfo>>>(emptyMap())
    val artists: StateFlow<Map<String, Remote<YtmArtistInfo>>> = _artists.asStateFlow()

    private var searchJob: Job? = null

    init {
        // A new account (or signing out) changes Home, Library and what plays: start over.
        viewModelScope.launch {
            var first = true
            Ytm.auth.account.distinctUntilChangedBy { it?.savedAt }.collect {
                if (!first) resetForAccount()
                first = false
            }
        }
    }

    private fun resetForAccount() {
        _home.value = Remote()
        _explore.value = Remote()
        _library.value = Remote()
        _collections.value = emptyMap()
        _artists.value = emptyMap()
        if (_section.value == YtmSection.Library && account.value == null) _section.value = YtmSection.Home
        ensureSection()
    }

    fun selectSection(s: YtmSection) {
        _section.value = s
        ensureSection()
    }

    /** Loads the visible section the first time it is shown. */
    fun ensureSection() {
        when (_section.value) {
            YtmSection.Home -> if (_home.value.value == null && !_home.value.loading) loadHome(refresh = true)
            YtmSection.Explore -> if (_explore.value.value == null && !_explore.value.loading) loadExplore(refresh = true)
            YtmSection.Library -> if (_library.value.value == null && !_library.value.loading) loadLibrary(refresh = true)
        }
    }

    fun refresh() = when (_section.value) {
        YtmSection.Home -> loadHome(refresh = true)
        YtmSection.Explore -> loadExplore(refresh = true)
        YtmSection.Library -> loadLibrary(refresh = true)
    }

    fun loadHome(refresh: Boolean) = loadFeed(_home, refresh) { repo.home(it) }

    fun loadExplore(refresh: Boolean) = loadFeed(_explore, refresh) { repo.explore(it) }

    private fun loadFeed(
        flow: MutableStateFlow<Remote<List<YtmShelfInfo>>>,
        refresh: Boolean,
        fetch: suspend (String?) -> uniffi.azurose_ffi.YtmFeedInfo,
    ) {
        val cur = flow.value
        if (cur.loading || (!refresh && cur.continuation == null)) return
        flow.value = cur.copy(loading = true, error = null)
        viewModelScope.launch {
            try {
                val page = fetch(if (refresh) null else cur.continuation)
                val shelves = if (refresh) page.shelves else cur.value.orEmpty() + page.shelves
                flow.value = Remote(shelves, continuation = page.continuation)
            } catch (e: YtmException) {
                flow.update { it.copy(loading = false, error = e.message) }
            }
        }
    }

    fun loadLibrary(refresh: Boolean) {
        val cur = _library.value
        if (cur.loading || account.value == null) return
        if (!refresh && cur.continuation == null) return
        _library.value = cur.copy(loading = true, error = null)
        viewModelScope.launch {
            try {
                if (refresh) {
                    val playlists = runCatching { repo.libraryPlaylists() }.getOrElse { if (it is CancellationException) throw it else emptyList() }
                    val liked = repo.likedSongs()
                    _library.value = Remote(YtmLibrary(playlists, liked.tracks), continuation = liked.continuation)
                } else {
                    val more = repo.likedSongs(cur.continuation)
                    val base = cur.value ?: YtmLibrary(emptyList(), emptyList())
                    _library.value = Remote(base.copy(liked = base.liked + more.tracks), continuation = more.continuation)
                }
            } catch (e: YtmException) {
                _library.update { it.copy(loading = false, error = e.message) }
            }
        }
    }

    // ---- search -------------------------------------------------------------------------------

    fun setQuery(q: String) = _search.update { it.copy(query = q) }

    fun clearSearch() {
        searchJob?.cancel()
        _search.value = YtmSearch(filter = _search.value.filter)
    }

    fun submitSearch() {
        val q = _search.value.query.trim()
        if (q.isEmpty()) return clearSearch()
        _search.update { it.copy(submitted = q) }
        runSearch(more = false)
    }

    fun setFilter(f: YtmSearchFilterInfo) {
        if (_search.value.filter == f) return
        _search.update { it.copy(filter = f) }
        if (_search.value.submitted.isNotEmpty()) runSearch(more = false)
    }

    fun loadMoreSearch() = runSearch(more = true)

    private fun runSearch(more: Boolean) {
        val s = _search.value
        if (more && (s.results.loading || s.results.continuation == null)) return
        searchJob?.cancel()
        _search.update { it.copy(results = (if (more) it.results else Remote()).copy(loading = true, error = null)) }
        searchJob = viewModelScope.launch {
            try {
                val page = repo.search(s.submitted, s.filter, if (more) s.results.continuation else null)
                _search.update { cur ->
                    val merged = if (more && cur.results.value != null) cur.results.value.merge(page) else page
                    cur.copy(results = Remote(merged, continuation = page.continuation))
                }
            } catch (e: YtmException) {
                _search.update { it.copy(results = it.results.copy(loading = false, error = e.message)) }
            }
        }
    }

    private fun YtmSearchResultsInfo.merge(next: YtmSearchResultsInfo) = YtmSearchResultsInfo(
        tracks = (tracks + next.tracks).distinctBy { it.videoId },
        albums = (albums + next.albums).distinctBy { it.browseId },
        artists = (artists + next.artists).distinctBy { it.browseId },
        playlists = (playlists + next.playlists).distinctBy { it.browseId },
        continuation = next.continuation,
    )

    // ---- details ------------------------------------------------------------------------------

    fun openCollection(id: String, refresh: Boolean = false) {
        val cur = _collections.value[id]
        if (!refresh && cur != null && (cur.value != null || cur.loading)) return
        _collections.update { it + (id to Remote(loading = true)) }
        viewModelScope.launch {
            try {
                val detail = repo.collection(id)
                _collections.update { it + (id to Remote(detail, continuation = detail.continuation)) }
            } catch (e: YtmException) {
                _collections.update { it + (id to Remote(error = e.message)) }
            }
        }
    }

    fun loadMoreCollection(id: String) {
        val cur = _collections.value[id] ?: return
        val base = cur.value ?: return
        if (cur.loading || cur.continuation == null) return
        _collections.update { it + (id to cur.copy(loading = true, error = null)) }
        viewModelScope.launch {
            try {
                val page = repo.collection(id, cur.continuation)
                val merged = base.copy(tracks = (base.tracks + page.tracks).distinctBy { it.videoId })
                _collections.update { it + (id to Remote(merged, continuation = page.continuation)) }
            } catch (e: YtmException) {
                _collections.update { it + (id to cur.copy(loading = false, error = e.message)) }
            }
        }
    }

    fun openArtist(id: String, refresh: Boolean = false) {
        val cur = _artists.value[id]
        if (!refresh && cur != null && (cur.value != null || cur.loading)) return
        _artists.update { it + (id to Remote(loading = true)) }
        viewModelScope.launch {
            try {
                val a = repo.artist(id)
                _artists.update { it + (id to Remote(a)) }
            } catch (e: YtmException) {
                _artists.update { it + (id to Remote(error = e.message)) }
            } catch (e: IllegalArgumentException) {
                _artists.update { it + (id to Remote(error = "This artist cannot be opened")) }
            }
        }
    }
}
