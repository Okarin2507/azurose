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
import 'package:azurose/features/ytm/presentation/sections/ytm_feed_section.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_library_section.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_search_section.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_banner.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_disabled_state.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_error_view.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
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

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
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
    void signIn() => unawaited(_openSignIn());

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 8, 4, 4),
          child: Row(
            children: <Widget>[
              Expanded(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      l10n.ytmTitle,
                      style: Theme.of(context).textTheme.titleLarge
                          ?.copyWith(fontWeight: FontWeight.w700),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                    if (account.signedIn)
                      Text(
                        l10n.settingsYtmAccountSignedInGeneric,
                        style: Theme.of(context).textTheme.bodySmall?.copyWith(
                          color: Theme.of(context).colorScheme.primary,
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                  ],
                ),
              ),
              IconButton(
                icon: const Icon(AzuroseIcons.refresh),
                tooltip: l10n.ytmReload,
                onPressed: () {
                  if (searchActive) {
                    if (feed.search.submitted.isEmpty) {
                      _feed.submitSearch();
                    } else {
                      _feed.retrySearch();
                    }
                  } else {
                    unawaited(_feed.reloadSection());
                  }
                },
              ),
              IconButton(
                icon: const Icon(AzuroseIcons.person),
                tooltip: account.signedIn ? l10n.ytmAccount : l10n.ytmSignIn,
                onPressed: account.signedIn
                    ? _openOnlineSources
                    : () => unawaited(_openSignIn()),
              ),
            ],
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 4, 16, 8),
          child: SearchBar(
            controller: _searchController,
            hintText: l10n.ytmSearchHint,
            leading: const Icon(AzuroseIcons.search),
            trailing: <Widget>[
              if (feed.search.query.isNotEmpty)
                IconButton(
                  icon: const Icon(AzuroseIcons.close),
                  tooltip: l10n.ytmSearchClear,
                  onPressed: _clearSearch,
                ),
            ],
            onChanged: _feed.setQuery,
            onSubmitted: (_) => _feed.submitSearch(),
          ),
        ),
        if (account.needsReauth != null)
          YtmBanner(
            message: l10n.ytmReauthBanner,
            actionLabel: l10n.ytmSignIn,
            onAction: signIn,
            dismissTooltip: l10n.ytmDismiss,
            onDismiss: () => unawaited(_dismissReauth()),
            isError: true,
          )
        else if (!account.signedIn &&
            !authUi.connectBannerDismissed &&
            !searchActive)
          YtmBanner(
            message: l10n.ytmSignInBanner,
            actionLabel: l10n.ytmSignIn,
            onAction: signIn,
            dismissTooltip: l10n.ytmDismiss,
            onDismiss: () => unawaited(_dismissConnectBanner()),
          ),
        if (searchActive)
          Expanded(
            child: SingleChildScrollView(
              child: YtmSearchSection(
                search: feed.search,
                signedIn: account.signedIn,
                playingKey: playingKey,
                likedVideoIds: likedIds,
                onScopeChanged: _feed.setSearchScope,
                onRetry: _feed.retrySearch,
                onLoadMore: _feed.loadMoreSearch,
                onSignIn: signIn,
                onOpenAlbum: _openAlbum,
                onOpenArtist: _openArtist,
                onOpenPlaylist: _openPlaylist,
                onPlayTracks: _playTracks,
                onPlayNext: (YtmTrack t) =>
                    unawaited(_handleAction(() => _detail.playNext(t))),
                onAddToQueue: (YtmTrack t) =>
                    unawaited(_handleAction(() => _detail.addToQueue(t))),
                onStartRadio: (YtmTrack t) =>
                    unawaited(_handleAction(() => _detail.startRadio(t))),
                onToggleLike: (YtmTrack t) =>
                    unawaited(_handleAction(() => _detail.toggleLike(t))),
                onOpenInBrowser: (YtmTrack t) =>
                    unawaited(_handleAction(() => _detail.openInBrowser(t))),
              ),
            ),
          )
        else ...<Widget>[
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 4, 16, 4),
            child: SegmentedButton<YtmSection>(
              expandedInsets: EdgeInsets.zero,
              showSelectedIcon: false,
              segments: <ButtonSegment<YtmSection>>[
                ButtonSegment<YtmSection>(
                  value: YtmSection.home,
                  label: Text(l10n.ytmSectionHome),
                ),
                ButtonSegment<YtmSection>(
                  value: YtmSection.explore,
                  label: Text(l10n.ytmSectionExplore),
                ),
                ButtonSegment<YtmSection>(
                  value: YtmSection.library,
                  label: Text(l10n.ytmSectionLibrary),
                ),
              ],
              selected: <YtmSection>{feed.section},
              onSelectionChanged: (Set<YtmSection> selected) {
                if (selected.isNotEmpty) {
                  _feed.selectSection(selected.first);
                }
              },
            ),
          ),
          Expanded(
            child: SingleChildScrollView(
              child: Align(
                alignment: Alignment.topCenter,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 1440),
                  child: switch (feed.section) {
                    YtmSection.home => YtmFeedSection(
                      remote: feed.home,
                      onOpenAlbum: _openAlbum,
                      onOpenArtist: _openArtist,
                      onOpenPlaylist: _openPlaylist,
                      onPlayTracks: _playTracks,
                      onLoadMore: () =>
                          unawaited(_feed.loadHome(refresh: false)),
                      onRetry: () => unawaited(_feed.loadHome(refresh: true)),
                      onSignIn: signIn,
                      onOpenSettings: _openOnlineSources,
                    ),
                    YtmSection.explore => YtmFeedSection(
                      remote: feed.explore,
                      onOpenAlbum: _openAlbum,
                      onOpenArtist: _openArtist,
                      onOpenPlaylist: _openPlaylist,
                      onPlayTracks: _playTracks,
                      onLoadMore: () =>
                          unawaited(_feed.loadExplore(refresh: false)),
                      onRetry: () =>
                          unawaited(_feed.loadExplore(refresh: true)),
                      onSignIn: signIn,
                      onOpenSettings: _openOnlineSources,
                    ),
                    YtmSection.library => YtmLibrarySection(
                      remote: feed.library,
                      signedIn: account.signedIn,
                      playingKey: playingKey,
                      likedVideoIds: likedIds,
                      onOpenAlbum: _openAlbum,
                      onOpenArtist: _openArtist,
                      onOpenPlaylist: _openPlaylist,
                      onPlayTracks: _playTracks,
                      onPlayNext: (YtmTrack t) =>
                          unawaited(_handleAction(() => _detail.playNext(t))),
                      onAddToQueue: (YtmTrack t) =>
                          unawaited(_handleAction(() => _detail.addToQueue(t))),
                      onStartRadio: (YtmTrack t) =>
                          unawaited(_handleAction(() => _detail.startRadio(t))),
                      onToggleLike: (YtmTrack t) =>
                          unawaited(_handleAction(() => _detail.toggleLike(t))),
                      onOpenInBrowser: (YtmTrack t) => unawaited(
                        _handleAction(() => _detail.openInBrowser(t)),
                      ),
                      onSignIn: signIn,
                      onRetry: () =>
                          unawaited(_feed.loadLibrary(refresh: true)),
                      onOpenSettings: _openOnlineSources,
                    ),
                  },
                ),
              ),
            ),
          ),
        ],
      ],
    );
  }
}
