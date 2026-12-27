/// YouTube Music album / playlist detail (`/ytm/collection/:browseId`).
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/ytm/application/ytm_detail_controller.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_collection_header_section.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_detail_scaffold.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_inline_error.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// Album or playlist detail page.
class YtmCollectionDetailPage extends ConsumerWidget {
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

  String _titleFallback(AppLocalizations l10n) =>
      title?.trim().isNotEmpty == true ? title! : l10n.ytmTitle;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final YtmRemote<YtmCollectionDetail>? remote = ref.watch(
      ytmDetailControllerProvider.select(
        (YtmDetailState s) => s.collections[browseId],
      ),
    );
    final YtmCollectionDetail? detailValue = remote?.value;
    final String appBarTitle =
        detailValue != null && detailValue.title.trim().isNotEmpty
        ? detailValue.title
        : _titleFallback(l10n);
    return YtmDetailScaffold<YtmCollectionDetail>(
      requestKey: (browseId, kind),
      title: appBarTitle,
      remote: remote,
      onRequest: (YtmDetailController d) =>
          d.openCollection(browseId, kind: kind),
      onRetry: (YtmDetailController d) =>
          d.openCollection(browseId, kind: kind, refresh: true),
      builder:
          (
            BuildContext context,
            AppLocalizations l10n,
            YtmDetailController detailController,
            YtmCollectionDetail detail,
            String? playingKey,
            bool signedIn,
            Set<String> likedIds,
            bool Function() isMounted,
          ) {
            final List<YtmTrack> tracks = detail.tracks;
            final String sourceTitle = detail.title.trim().isEmpty
                ? l10n.ytmTitle
                : detail.title;
            void run(Future<YtmErrorKind?> Function() action) => unawaited(
              handleYtmAction(context, action, isMounted: isMounted),
            );
            final Widget header = Align(
              alignment: Alignment.topCenter,
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 1080),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    YtmCollectionHeaderSection(
                      title: detail.title.isEmpty
                          ? _titleFallback(l10n)
                          : detail.title,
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
                          : () => run(
                              () => detailController.playTracks(
                                tracks,
                                startIndex: 0,
                                sourceTitle: sourceTitle,
                              ),
                            ),
                      onShuffle: tracks.isEmpty
                          ? null
                          : () => run(
                              () => detailController.playTracks(
                                List<YtmTrack>.of(tracks)..shuffle(),
                                startIndex: 0,
                                sourceTitle: sourceTitle,
                              ),
                            ),
                      onStartRadio: tracks.isEmpty
                          ? null
                          : () =>
                                run(() => detailController.startRadio(tracks.first)),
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
                    if (remote?.loading == true)
                      const AzuroseLinearProgress(),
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
                              ? detailController.loadMoreCollection(browseId)
                              : detailController.openCollection(
                                  browseId,
                                  kind: kind,
                                  refresh: true,
                                ),
                        ),
                        onSignIn: () => unawaited(showYtmSignInDialog(context)),
                      ),
                    if (remote?.hasMore == true && remote?.loading != true)
                      Padding(
                        padding: const EdgeInsets.only(top: 8),
                        child: Center(
                          child: FilledButton.tonal(
                            onPressed: () => unawaited(
                              detailController.loadMoreCollection(browseId),
                            ),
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
                    itemBuilder: (BuildContext _, int i) => Align(
                      alignment: Alignment.topCenter,
                      child: ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 1080),
                        child: buildYtmDetailTrackRow(
                          context: context,
                          detail: detailController,
                          tracks: tracks,
                          index: i,
                          sourceTitle: sourceTitle,
                          signedIn: signedIn,
                          likedIds: likedIds,
                          playingKey: playingKey,
                          isMounted: isMounted,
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
          },
    );
  }
}
