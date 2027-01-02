/// The Home / Explore feed body: shelves, loading, empty, error and "Load more"
/// pagination for one YouTube Music feed page.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/skeleton_box.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_shelf_section.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_error_view.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_inline_error.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:material_ui/material_ui.dart';

/// One feed's shelves and state.
class YtmFeedSection extends StatelessWidget {
  const YtmFeedSection({
    required this.remote,
    required this.onOpenAlbum,
    required this.onOpenArtist,
    required this.onOpenPlaylist,
    required this.onPlayTracks,
    required this.onLoadMore,
    required this.onRetry,
    required this.onSignIn,
    required this.onOpenSettings,
    super.key,
  });

  final YtmRemote<List<YtmShelf>> remote;
  final ValueChanged<YtmAlbumCard> onOpenAlbum;
  final ValueChanged<YtmArtistCard> onOpenArtist;
  final ValueChanged<YtmPlaylistCard> onOpenPlaylist;
  final void Function(List<YtmTrack> tracks, int index, String sourceTitle)
  onPlayTracks;
  final VoidCallback onLoadMore;
  final VoidCallback onRetry;
  final VoidCallback onSignIn;
  final VoidCallback onOpenSettings;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final List<YtmShelf>? shelves = remote.value;
    if (shelves == null) {
      if (remote.error != null) {
        return YtmErrorView(
          kind: remote.error!,
          onRetry: onRetry,
          onSignIn: onSignIn,
          onOpenSettings: onOpenSettings,
        );
      }
      return const _FeedLoading();
    }
    if (shelves.isEmpty && !remote.loading) {
      return StateMessage(
        icon: AzuroseIcons.musicNote,
        title: l10n.ytmEmptyFeed,
        actionLabel: l10n.ytmRetry,
        onAction: onRetry,
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (remote.loading && shelves.isNotEmpty)
          const Padding(
            padding: EdgeInsets.symmetric(horizontal: 16, vertical: 4),
            child: AzuroseLinearProgress(),
          ),
        for (final YtmShelf shelf in shelves)
          YtmShelfSection(
            shelf: shelf,
            onOpenAlbum: onOpenAlbum,
            onOpenArtist: onOpenArtist,
            onOpenPlaylist: onOpenPlaylist,
            onPlayTracks: onPlayTracks,
          ),
        if (remote.error != null)
          YtmInlineError(
            kind: remote.error!,
            onRetry: remote.hasMore ? onLoadMore : onRetry,
            onSignIn: onSignIn,
          ),
        if (remote.hasMore && !remote.loading)
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 8, 16, 24),
            child: Center(
              child: FilledButton.tonal(
                onPressed: onLoadMore,
                child: Text(l10n.ytmLoadMore),
              ),
            ),
          ),
      ],
    );
  }
}

class _FeedLoading extends StatelessWidget {
  const _FeedLoading();

  @override
  Widget build(BuildContext context) => const Padding(
    padding: EdgeInsets.all(16),
    child: SkeletonPulseScope(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          AzuroseLinearProgress(),
          SizedBox(height: 16),
          SkeletonBox(height: 24, width: 140),
          SizedBox(height: 12),
          SkeletonBox(height: 180),
          SizedBox(height: 20),
          SkeletonBox(height: 24, width: 180),
          SizedBox(height: 12),
          SkeletonBox(height: 180),
        ],
      ),
    ),
  );
}
