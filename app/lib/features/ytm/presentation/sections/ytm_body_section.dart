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
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/theme/motion.dart';
import 'package:azurose_ui/widgets/pane_switcher.dart';
import 'package:material_ui/material_ui.dart';

/// The search and section body of `/ytm`.
class YtmBodySection extends StatefulWidget {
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
  State<YtmBodySection> createState() => _YtmBodySectionState();
}

class _YtmBodySectionState extends State<YtmBodySection> {
  int _direction = 0;

  @override
  void didUpdateWidget(covariant YtmBodySection oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.feed.search.active != widget.feed.search.active) {
      _direction = 0;
    } else if (oldWidget.feed.section != widget.feed.section) {
      _direction = widget.feed.section.index > oldWidget.feed.section.index
          ? 1
          : -1;
    }
  }

  @override
  Widget build(BuildContext context) {
    final YtmFeedState feed = widget.feed;
    final AppLocalizations l10n = AppLocalizations.of(context);
    final Widget switchedChild = feed.search.active
        ? KeyedSubtree(
            key: const ValueKey<String>('search'),
            child: SingleChildScrollView(
              child: YtmSearchSection(
                search: feed.search,
                signedIn: widget.signedIn,
                playingKey: widget.playingKey,
                likedVideoIds: widget.likedVideoIds,
                onScopeChanged: widget.onScopeChanged,
                onRetry: widget.onRetrySearch,
                onLoadMore: widget.onLoadMoreSearch,
                onSignIn: widget.onSignIn,
                onOpenAlbum: widget.onOpenAlbum,
                onOpenArtist: widget.onOpenArtist,
                onOpenPlaylist: widget.onOpenPlaylist,
                onPlayTracks: widget.onPlayTracks,
                onPlayNext: widget.onPlayNext,
                onAddToQueue: widget.onAddToQueue,
                onStartRadio: widget.onStartRadio,
                onToggleLike: widget.onToggleLike,
                onOpenInBrowser: widget.onOpenInBrowser,
              ),
            ),
          )
        : feed.section == YtmSection.library
        ? KeyedSubtree(
            key: ValueKey<YtmSection>(feed.section),
            child: YtmLibrarySection(
              remote: feed.library,
              signedIn: widget.signedIn,
              playingKey: widget.playingKey,
              likedVideoIds: widget.likedVideoIds,
              onOpenAlbum: widget.onOpenAlbum,
              onOpenArtist: widget.onOpenArtist,
              onOpenPlaylist: widget.onOpenPlaylist,
              onPlayTracks: widget.onPlayTracks,
              onPlayNext: widget.onPlayNext,
              onAddToQueue: widget.onAddToQueue,
              onStartRadio: widget.onStartRadio,
              onToggleLike: widget.onToggleLike,
              onOpenInBrowser: widget.onOpenInBrowser,
              onSignIn: widget.onSignIn,
              onRetry: widget.onRetryLibrary,
              onOpenSettings: widget.onOpenSettings,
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
                      onOpenAlbum: widget.onOpenAlbum,
                      onOpenArtist: widget.onOpenArtist,
                      onOpenPlaylist: widget.onOpenPlaylist,
                      onPlayTracks: widget.onPlayTracks,
                      onLoadMore: widget.onLoadMoreHome,
                      onRetry: widget.onRetryHome,
                      onSignIn: widget.onSignIn,
                      onOpenSettings: widget.onOpenSettings,
                    ),
                    YtmSection.explore => YtmFeedSection(
                      remote: feed.explore,
                      onOpenAlbum: widget.onOpenAlbum,
                      onOpenArtist: widget.onOpenArtist,
                      onOpenPlaylist: widget.onOpenPlaylist,
                      onPlayTracks: widget.onPlayTracks,
                      onLoadMore: widget.onLoadMoreExplore,
                      onRetry: widget.onRetryExplore,
                      onSignIn: widget.onSignIn,
                      onOpenSettings: widget.onOpenSettings,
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
          widget.compact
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
                        widget.onSectionSelected(selected.first);
                      }
                    },
                  ),
                )
              : _DesktopYtmTabs(
                  section: feed.section,
                  onSectionSelected: widget.onSectionSelected,
                  onRefresh: widget.onRefresh,
                ),
        Expanded(
          child: PaneSwitcher(direction: _direction, child: switchedChild),
        ),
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
                  child: AnimatedContainer(
                    duration: MediaQuery.disableAnimationsOf(context)
                        ? Duration.zero
                        : const Duration(milliseconds: 220),
                    curve:
                        (Theme.of(context).extension<AzuroseMotion>() ??
                                AzuroseMotion.expressive)
                            .emphasizedDecelerate,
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
                    child: AnimatedDefaultTextStyle(
                      duration: MediaQuery.disableAnimationsOf(context)
                          ? Duration.zero
                          : const Duration(milliseconds: 220),
                      curve:
                          (Theme.of(context).extension<AzuroseMotion>() ??
                                  AzuroseMotion.expressive)
                              .emphasizedDecelerate,
                      style:
                          (text.titleSmall ?? const TextStyle()).copyWith(
                            fontWeight: FontWeight.w700,
                            color: id == section
                                ? scheme.primary
                                : scheme.onSurfaceVariant,
                          ),
                      child: Text(label),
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
