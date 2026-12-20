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

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (feed.search.active)
          Expanded(
            child: YtmPaneSwitcher(
              child: KeyedSubtree(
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
              ),
            ),
          )
        else ...<Widget>[
          Padding(
            padding: EdgeInsets.fromLTRB(
              compact ? 16 : 24,
              4,
              compact ? 16 : 24,
              4,
            ),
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
          ),
          Expanded(
            child: YtmPaneSwitcher(
              child: KeyedSubtree(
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
                        YtmSection.library => YtmLibrarySection(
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
                      },
                    ),
                  ),
                ),
              ),
            ),
          ),
        ],
      ],
    );
  }
}
