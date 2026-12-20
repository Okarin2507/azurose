/// YouTube Music album / playlist detail (`/ytm/collection/:browseId`).
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/feature_flags.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose/features/ytm/application/ytm_detail_controller.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_collection_header_section.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_disabled_state.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_error_view.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_inline_error.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_track_row.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// Album or playlist detail page.
class YtmCollectionDetailPage extends ConsumerStatefulWidget {
  const YtmCollectionDetailPage({
    required this.browseId,
    required this.kind,
    this.title,
    super.key,
  });

  final String browseId;
  final YtmCollectionKind kind;

  /// Route-provided fallback title so the app bar does not flash blank while loading.
  final String? title;

  @override
  ConsumerState<YtmCollectionDetailPage> createState() =>
      _YtmCollectionDetailPageState();
}

class _YtmCollectionDetailPageState
    extends ConsumerState<YtmCollectionDetailPage> {
  bool _requested = false;

  YtmDetailController get _detail =>
      ref.read(ytmDetailControllerProvider.notifier);

  @override
  void initState() {
    super.initState();
    _request();
  }

  @override
  void didUpdateWidget(covariant YtmCollectionDetailPage oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.browseId != widget.browseId ||
        oldWidget.kind != widget.kind) {
      _requested = false;
      _request();
    }
  }

  void _request() {
    if (_requested || !ref.read(ytmEnabledProvider)) {
      return;
    }
    _requested = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        unawaited(
          ref
              .read(ytmDetailControllerProvider.notifier)
              .openCollection(widget.browseId, kind: widget.kind),
        );
      }
    });
  }

  void _back() {
    if (context.canPop()) {
      context.pop();
    } else {
      context.go(YtmRoutes.ytm);
    }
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

  Future<void> _signIn() async {
    await showYtmSignInDialog(context);
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    ref.listen<int>(
      projectionProvider.select((ProjectionState s) => s.ytmAuth.authEpoch),
      (int? previous, int next) {
        if (previous != null && previous != next) {
          _requested = false;
          _request();
        }
      },
    );
    final bool enabled = ref.watch(ytmEnabledProvider);
    final YtmRemote<YtmCollectionDetail>? remote = ref.watch(
      ytmDetailControllerProvider.select(
        (YtmDetailState s) => s.collections[widget.browseId],
      ),
    );
    final YtmCollectionDetail? detail = remote?.value;
    final String? playingKey = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.playback.current?.key,
      ),
    );
    final bool signedIn = ref.watch(
      projectionProvider.select((ProjectionState s) => s.ytmAuth.signedIn),
    );
    final Set<String> likedIds = ref.watch(
      ytmDetailControllerProvider.select((YtmDetailState s) => s.likedVideoIds),
    );
    if (enabled && !_requested) {
      _requested = true;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) {
          unawaited(_detail.openCollection(widget.browseId, kind: widget.kind));
        }
      });
    }
    final String title = detail != null && detail.title.trim().isNotEmpty
        ? detail.title
        : (widget.title?.trim().isNotEmpty == true
              ? widget.title!
              : l10n.ytmTitle);
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(AzuroseIcons.arrowBack),
          tooltip: l10n.backTo(l10n.navYtMusic),
          onPressed: _back,
        ),
        title: Text(title, maxLines: 1, overflow: TextOverflow.ellipsis),
      ),
      body: !enabled
          ? YtmDisabledState(
              onOpenSettings: () => context.go(SettingsRoutes.group('online')),
            )
          : _body(
              context,
              l10n,
              remote,
              detail,
              playingKey,
              signedIn,
              likedIds,
            ),
    );
  }

  Widget _body(
    BuildContext context,
    AppLocalizations l10n,
    YtmRemote<YtmCollectionDetail>? remote,
    YtmCollectionDetail? detail,
    String? playingKey,
    bool signedIn,
    Set<String> likedIds,
  ) {
    if (detail == null) {
      if (remote?.error != null) {
        return YtmErrorView(
          kind: remote!.error!,
          onRetry: () => unawaited(
            _detail.openCollection(
              widget.browseId,
              kind: widget.kind,
              refresh: true,
            ),
          ),
          onSignIn: () => unawaited(_signIn()),
          onOpenSettings: () => context.go(SettingsRoutes.group('online')),
        );
      }
      return const Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          LinearProgressIndicator(),
          SizedBox(height: 24),
          Center(child: CircularProgressIndicator()),
        ],
      );
    }
    final List<YtmTrack> tracks = detail.tracks;
    final String sourceTitle = detail.title.trim().isEmpty
        ? l10n.ytmTitle
        : detail.title;
    final Widget header = Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 1080),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            YtmCollectionHeaderSection(
              title: detail.title.isEmpty ? titleFallback(l10n) : detail.title,
              subtitle: detail.subtitle,
              description: detail.description,
              kindLabel: detail.isAlbum
                  ? l10n.libraryAlbumsTab
                  : l10n.ytmSearchFilterPlaylists,
              trackCount: tracks.length,
              year: detail.year,
              artworkUrl: detail.thumbnailUrl,
              onPlay: tracks.isEmpty
                  ? null
                  : () => unawaited(
                      _handleAction(
                        () => _detail.playTracks(
                          tracks,
                          startIndex: 0,
                          sourceTitle: sourceTitle,
                        ),
                      ),
                    ),
              onShuffle: tracks.isEmpty
                  ? null
                  : () => unawaited(
                      _handleAction(
                        () => _detail.playTracks(
                          List<YtmTrack>.of(tracks)..shuffle(),
                          startIndex: 0,
                          sourceTitle: sourceTitle,
                        ),
                      ),
                    ),
              onStartRadio: tracks.isEmpty
                  ? null
                  : () => unawaited(
                      _handleAction(() => _detail.startRadio(tracks.first)),
                    ),
              onArtistTap: detail.artistBrowseId == null
                  ? null
                  : () => context.go(
                      YtmRoutes.artist(
                        detail.artistBrowseId!,
                        name: detail.subtitle,
                      ),
                    ),
            ),
            const SizedBox(height: 12),
            if (remote?.loading == true) const LinearProgressIndicator(),
            if (tracks.isEmpty && remote?.loading != true)
              Padding(
                padding: const EdgeInsets.all(24),
                child: Center(child: Text(l10n.ytmEmptyFeed)),
              ),
          ],
        ),
      ),
    );
    final Widget footer = Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 1080),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            if (remote?.error != null && remote?.value != null)
              YtmInlineError(
                kind: remote!.error!,
                onRetry: () => unawaited(
                  remote.hasMore
                      ? _detail.loadMoreCollection(widget.browseId)
                      : _detail.openCollection(
                          widget.browseId,
                          kind: widget.kind,
                          refresh: true,
                        ),
                ),
                onSignIn: () => unawaited(_signIn()),
              ),
            if (remote?.hasMore == true && remote?.loading != true)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Center(
                  child: FilledButton.tonal(
                    onPressed: () =>
                        unawaited(_detail.loadMoreCollection(widget.browseId)),
                    child: Text(l10n.ytmLoadMore),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
    return CustomScrollView(
      scrollCacheExtent: const ScrollCacheExtent.pixels(640),
      slivers: <Widget>[
        SliverPadding(
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 0),
          sliver: SliverToBoxAdapter(child: header),
        ),
        SliverPadding(
          padding: const EdgeInsets.symmetric(horizontal: 16),
          sliver: SliverList.builder(
            itemCount: tracks.length,
            itemBuilder: (BuildContext context, int i) => Align(
              alignment: Alignment.topCenter,
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 1080),
                child: YtmTrackRow(
                  track: tracks[i],
                  signedIn: signedIn,
                  isLiked: likedIds.contains(tracks[i].videoId),
                  isPlaying: playingKey == tracks[i].key,
                  onPlay: () => unawaited(
                    _handleAction(
                      () => _detail.playTracks(
                        tracks,
                        startIndex: i,
                        sourceTitle: sourceTitle,
                      ),
                    ),
                  ),
                  onPlayNext: () => unawaited(
                    _handleAction(() => _detail.playNext(tracks[i])),
                  ),
                  onAddToQueue: () => unawaited(
                    _handleAction(() => _detail.addToQueue(tracks[i])),
                  ),
                  onStartRadio: () => unawaited(
                    _handleAction(() => _detail.startRadio(tracks[i])),
                  ),
                  onToggleLike: () => unawaited(
                    _handleAction(() => _detail.toggleLike(tracks[i])),
                  ),
                  onOpenInBrowser: () => unawaited(
                    _handleAction(() => _detail.openInBrowser(tracks[i])),
                  ),
                ),
              ),
            ),
          ),
        ),
        SliverPadding(
          padding: const EdgeInsets.fromLTRB(16, 0, 16, 24),
          sliver: SliverToBoxAdapter(child: footer),
        ),
      ],
    );
  }

  String titleFallback(AppLocalizations l10n) =>
      widget.title?.trim().isNotEmpty == true ? widget.title! : l10n.ytmTitle;
}
