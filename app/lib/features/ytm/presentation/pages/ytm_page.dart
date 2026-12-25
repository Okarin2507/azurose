/// The dedicated YouTube Music destination (`/ytm`, WP10.2c, D-30): top search
/// bar, sign-in/reauth banners, Home / Explore / Library segmented view,
/// responsive shelves and the Library's four saved sections.
///
/// Dumb (§3.8 rule 2): every intent goes to the YTM controllers; all playback
/// uses the YTM bridge only (strict data isolation, D-30).
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/feature_flags.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose/features/ytm/application/ytm_auth_controller.dart';
import 'package:azurose/features/ytm/application/ytm_detail_controller.dart';
import 'package:azurose/features/ytm/application/ytm_feed_controller.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_body_section.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_header_section.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_disabled_state.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_error_view.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The YouTube Music destination.
class YtmPage extends ConsumerStatefulWidget {
  const YtmPage({super.key});

  @override
  ConsumerState<YtmPage> createState() => _YtmPageState();
}

class _YtmPageState extends ConsumerState<YtmPage> {
  final TextEditingController _searchController = TextEditingController();

  @override
  void initState() {
    super.initState();
    if (ref.read(ytmEnabledProvider)) {
      _scheduleEnsureSection();
    }
  }

  void _scheduleEnsureSection() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) {
        return;
      }
      ref.read(ytmFeedControllerProvider.notifier).ensureSection();
    });
  }

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  YtmFeedController get _feed => ref.read(ytmFeedControllerProvider.notifier);
  YtmDetailController get _detail =>
      ref.read(ytmDetailControllerProvider.notifier);

  void _openOnlineSources() => context.go(SettingsRoutes.group('online'));

  void _openAlbum(YtmAlbumCard album) => context.go(
    YtmRoutes.collection(
      album.browseId,
      kind: YtmCollectionKind.album,
      title: album.title,
    ),
  );

  void _openPlaylist(YtmPlaylistCard playlist) => context.go(
    YtmRoutes.collection(
      playlist.browseId,
      kind: YtmCollectionKind.playlist,
      title: playlist.title,
    ),
  );

  void _openArtist(YtmArtistCard artist) =>
      context.go(YtmRoutes.artist(artist.browseId, name: artist.name));

  void _clearSearch() {
    _searchController.clear();
    _feed.clearSearch();
  }

  Future<void> _handleAction(Future<YtmErrorKind?> Function() action) async {
    final YtmErrorKind? failure = await action();
    if (!mounted || failure == null) {
      return;
    }
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String message = switch (failure) {
      YtmErrorKind.notSignedIn ||
      YtmErrorKind.authExpired ||
      YtmErrorKind.offline ||
      YtmErrorKind.disabled => ytmErrorTitle(l10n, failure),
      _ => l10n.ytmActionFailed,
    };
    ScaffoldMessenger.of(context)
        .showSnackBar(SnackBar(content: Text(message)));
  }

  void _playTracks(List<YtmTrack> tracks, int index, String sourceTitle) {
    if (tracks.isEmpty) {
      return;
    }
    final String title = sourceTitle.trim().isEmpty
        ? AppLocalizations.of(context).ytmTitle
        : sourceTitle;
    unawaited(
      _handleAction(
        () => _detail.playTracks(tracks, startIndex: index, sourceTitle: title),
      ),
    );
  }

  Future<void> _openSignIn() async {
    await showYtmSignInDialog(context);
  }

  Future<void> _dismissConnectBanner() async {
    await ref.read(ytmAuthControllerProvider.notifier).dismissConnectBanner();
  }

  Future<void> _dismissReauth() async {
    await ref.read(ytmAuthControllerProvider.notifier).dismissReauthNotice();
  }

  void _reload() {
    final YtmFeedState feed = ref.read(ytmFeedControllerProvider);
    if (feed.search.active) {
      if (feed.search.submitted.isEmpty) {
        _feed.submitSearch();
      } else {
        _feed.retrySearch();
      }
    } else {
      unawaited(_feed.reloadSection());
    }
  }

  @override
  Widget build(BuildContext context) {
    ref.listen<bool>(ytmEnabledProvider, (bool? previous, bool next) {
      if (next && previous != true) {
        _scheduleEnsureSection();
      }
    });
    final bool enabled = ref.watch(ytmEnabledProvider);
    if (!enabled) {
      return YtmDisabledState(onOpenSettings: _openOnlineSources);
    }
    final YtmFeedState feed = ref.watch(ytmFeedControllerProvider);
    final YtmAuthState account = ref.watch(
      projectionProvider.select((ProjectionState s) => s.ytmAuth),
    );
    final String? playingKey = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.playback.current?.key,
      ),
    );
    final YtmAuthUiState authUi = ref.watch(ytmAuthControllerProvider);
    final Set<String> likedIds = ref.watch(
      ytmDetailControllerProvider.select((YtmDetailState s) => s.likedVideoIds),
    );
    if (!feed.search.active &&
        _searchController.text.trim().isNotEmpty &&
        _searchController.text != feed.search.query) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted) {
          return;
        }
        final YtmSearchState latest = ref
            .read(ytmFeedControllerProvider)
            .search;
        if (!latest.active &&
            _searchController.text.trim().isNotEmpty &&
            _searchController.text != latest.query) {
          _searchController.text = latest.query;
        }
      });
    }
    final bool searchActive = feed.search.active;
    final bool compact = MediaQuery.sizeOf(context).width < 600;
    void signIn() => unawaited(_openSignIn());

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        YtmHeaderSection(
          feed: feed,
          account: account,
          authUi: authUi,
          searchActive: searchActive,
          searchController: _searchController,
          onQueryChanged: _feed.setQuery,
          onSubmitSearch: _feed.submitSearch,
          onClearSearch: _clearSearch,
          onRefresh: _reload,
          onAccountTap: account.signedIn ? _openOnlineSources : signIn,
          onSignIn: signIn,
          onDismissReauth: () => unawaited(_dismissReauth()),
          onDismissConnect: () => unawaited(_dismissConnectBanner()),
        ),
        Expanded(
          child: YtmBodySection(
            feed: feed,
            signedIn: account.signedIn,
            playingKey: playingKey,
            likedVideoIds: likedIds,
            compact: compact,
            onSignIn: signIn,
            onOpenSettings: _openOnlineSources,
            onOpenAlbum: _openAlbum,
            onOpenArtist: _openArtist,
            onOpenPlaylist: _openPlaylist,
            onPlayTracks: _playTracks,
            onPlayNext: (YtmTrack track) =>
                unawaited(_handleAction(() => _detail.playNext(track))),
            onAddToQueue: (YtmTrack track) =>
                unawaited(_handleAction(() => _detail.addToQueue(track))),
            onStartRadio: (YtmTrack track) =>
                unawaited(_handleAction(() => _detail.startRadio(track))),
            onToggleLike: (YtmTrack track) =>
                unawaited(_handleAction(() => _detail.toggleLike(track))),
            onOpenInBrowser: (YtmTrack track) =>
                unawaited(_handleAction(() => _detail.openInBrowser(track))),
            onScopeChanged: _feed.setSearchScope,
            onSectionSelected: _feed.selectSection,
            onRetrySearch: _feed.retrySearch,
            onLoadMoreSearch: _feed.loadMoreSearch,
            onLoadMoreHome: () => unawaited(_feed.loadHome(refresh: false)),
            onRetryHome: () => unawaited(_feed.loadHome(refresh: true)),
            onLoadMoreExplore: () =>
                unawaited(_feed.loadExplore(refresh: false)),
            onRetryExplore: () => unawaited(_feed.loadExplore(refresh: true)),
            onRetryLibrary: () => unawaited(_feed.loadLibrary(refresh: true)),
            onRefresh: _reload,
          ),
        ),
      ],
    );
  }
}
