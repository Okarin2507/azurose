/// The YouTube Music body below the header: search results, or the
/// Home / Explore / Library segmented view and its feed / library content.
/// Swaps with a fade + subtle slide when the view changes (instant when
/// animations are disabled).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_feed_section.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_library_section.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_search_section.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_pane_switcher.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// The search and section body of `/ytm`.
class YtmBodySection extends StatelessWidget {
  const YtmBodySection({
    required this.feed,
    required this.signedIn,
    required this.playingKey,
    required this.likedVideoIds,
    required this.compact,
    required this.onSignIn,
    required this.onOpenSettings,
    required this.onOpenAlbum,
    required this.onOpenArtist,
    required this.onOpenPlaylist,
    required this.onPlayTracks,
    required this.onPlayNext,
    required this.onAddToQueue,
    required this.onStartRadio,
    required this.onToggleLike,
    required this.onOpenInBrowser,
    required this.onScopeChanged,
    required this.onSectionSelected,
    required this.onRetrySearch,
    required this.onLoadMoreSearch,
    required this.onLoadMoreHome,
    required this.onRetryHome,
    required this.onLoadMoreExplore,
    required this.onRetryExplore,
    required this.onRetryLibrary,
    this.onRefresh,
    super.key,
  });

  final YtmFeedState feed;
  final bool signedIn;
  final String? playingKey;
  final Set<String> likedVideoIds;
  final bool compact;
  final VoidCallback onSignIn;
  final VoidCallback onOpenSettings;
  final ValueChanged<YtmAlbumCard> onOpenAlbum;
  final ValueChanged<YtmArtistCard> onOpenArtist;
  final ValueChanged<YtmPlaylistCard> onOpenPlaylist;
  final void Function(List<YtmTrack> tracks, int index, String sourceTitle)
  onPlayTracks;
  final ValueChanged<YtmTrack> onPlayNext;
  final ValueChanged<YtmTrack> onAddToQueue;
  final ValueChanged<YtmTrack> onStartRadio;
  final ValueChanged<YtmTrack> onToggleLike;
  final ValueChanged<YtmTrack> onOpenInBrowser;
  final ValueChanged<YtmSearchScope> onScopeChanged;
  final ValueChanged<YtmSection> onSectionSelected;
  final VoidCallback onRetrySearch;
  final VoidCallback onLoadMoreSearch;
  final VoidCallback onLoadMoreHome;
  final VoidCallback onRetryHome;
  final VoidCallback onLoadMoreExplore;
  final VoidCallback onRetryExplore;
  final VoidCallback onRetryLibrary;
  final VoidCallback? onRefresh;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final Widget switchedChild = feed.search.active
        ? KeyedSubtree(
            key: const ValueKey<String>('search'),
            child: SingleChildScrollView(
              child: YtmSearchSection(
                search: feed.search,
                signedIn: signedIn,
                playingKey: playingKey,
                likedVideoIds: likedVideoIds,
                onScopeChanged: onScopeChanged,
                onRetry: onRetrySearch,
                onLoadMore: onLoadMoreSearch,
                onSignIn: onSignIn,
                onOpenAlbum: onOpenAlbum,
                onOpenArtist: onOpenArtist,
                onOpenPlaylist: onOpenPlaylist,
                onPlayTracks: onPlayTracks,
                onPlayNext: onPlayNext,
                onAddToQueue: onAddToQueue,
                onStartRadio: onStartRadio,
                onToggleLike: onToggleLike,
                onOpenInBrowser: onOpenInBrowser,
              ),
            ),
          )
        : feed.section == YtmSection.library
        ? KeyedSubtree(
            key: ValueKey<YtmSection>(feed.section),
            child: YtmLibrarySection(
              remote: feed.library,
              signedIn: signedIn,
              playingKey: playingKey,
              likedVideoIds: likedVideoIds,
              onOpenAlbum: onOpenAlbum,
              onOpenArtist: onOpenArtist,
              onOpenPlaylist: onOpenPlaylist,
              onPlayTracks: onPlayTracks,
              onPlayNext: onPlayNext,
              onAddToQueue: onAddToQueue,
              onStartRadio: onStartRadio,
              onToggleLike: onToggleLike,
              onOpenInBrowser: onOpenInBrowser,
              onSignIn: onSignIn,
              onRetry: onRetryLibrary,
              onOpenSettings: onOpenSettings,
            ),
          )
        : KeyedSubtree(
            key: ValueKey<YtmSection>(feed.section),
            child: SingleChildScrollView(
              child: Align(
                alignment: Alignment.topCenter,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 1440),
                  child: switch (feed.section) {
                    YtmSection.home => YtmFeedSection(
                      remote: feed.home,
                      onOpenAlbum: onOpenAlbum,
                      onOpenArtist: onOpenArtist,
                      onOpenPlaylist: onOpenPlaylist,
                      onPlayTracks: onPlayTracks,
                      onLoadMore: onLoadMoreHome,
                      onRetry: onRetryHome,
                      onSignIn: onSignIn,
                      onOpenSettings: onOpenSettings,
                    ),
                    YtmSection.explore => YtmFeedSection(
                      remote: feed.explore,
                      onOpenAlbum: onOpenAlbum,
                      onOpenArtist: onOpenArtist,
                      onOpenPlaylist: onOpenPlaylist,
                      onPlayTracks: onPlayTracks,
                      onLoadMore: onLoadMoreExplore,
                      onRetry: onRetryExplore,
                      onSignIn: onSignIn,
                      onOpenSettings: onOpenSettings,
                    ),
                    YtmSection.library => const SizedBox.shrink(),
                  },
                ),
              ),
            ),
          );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (!feed.search.active)
          compact
              ? Padding(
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
                        onSectionSelected(selected.first);
                      }
                    },
                  ),
                )
              : _DesktopYtmTabs(
                  section: feed.section,
                  onSectionSelected: onSectionSelected,
                  onRefresh: onRefresh,
                ),
        Expanded(child: YtmPaneSwitcher(child: switchedChild)),
      ],
    );
  }
}

/// Legacy iced-style left-aligned underline tabs with Refresh on the right.
class _DesktopYtmTabs extends StatelessWidget {
  const _DesktopYtmTabs({
    required this.section,
    required this.onSectionSelected,
    this.onRefresh,
  });

  final YtmSection section;
  final ValueChanged<YtmSection> onSectionSelected;
  final VoidCallback? onRefresh;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final List<(YtmSection, String)> tabs = <(YtmSection, String)>[
      (YtmSection.home, l10n.ytmSectionHome),
      (YtmSection.explore, l10n.ytmSectionExplore),
      (YtmSection.library, l10n.ytmSectionLibrary),
    ];
    return DecoratedBox(
      decoration: BoxDecoration(
        border: Border(
          bottom: BorderSide(
            color: scheme.outlineVariant.withValues(alpha: 0.45),
          ),
        ),
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 24),
        child: Row(
          children: <Widget>[
            for (final (YtmSection id, String label) in tabs) ...<Widget>[
              Semantics(
                button: true,
                selected: id == section,
                child: InkWell(
                  borderRadius: const BorderRadius.vertical(
                    top: Radius.circular(8),
                  ),
                  onTap: () => onSectionSelected(id),
                  child: Container(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 14,
                      vertical: 10,
                    ),
                    decoration: BoxDecoration(
                      border: Border(
                        bottom: BorderSide(
                          color: id == section
                              ? scheme.primary
                              : Colors.transparent,
                          width: 2.5,
                        ),
                      ),
                    ),
                    child: Text(
                      label,
                      style: text.titleSmall?.copyWith(
                        fontWeight: FontWeight.w700,
                        color: id == section
                            ? scheme.primary
                            : scheme.onSurfaceVariant,
                      ),
                    ),
                  ),
                ),
              ),
              const SizedBox(width: 4),
            ],
            const Spacer(),
            if (onRefresh != null)
              TextButton.icon(
                onPressed: onRefresh,
                icon: const Icon(AzuroseIcons.refresh, size: 18),
                label: Text(l10n.ytmReload),
                style: TextButton.styleFrom(
                  visualDensity: VisualDensity.standard,
                ),
              ),
          ],
        ),
      ),
    );
  }
}
