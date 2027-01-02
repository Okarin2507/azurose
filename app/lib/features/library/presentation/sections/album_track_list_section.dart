/// The album detail track list (UX_SPEC §4.3): header, optional selection
/// bar, disc headings and track rows in one scrolling list, inside the
/// page's capped content column.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/library/application/album_tracks_controller.dart';
import 'package:azurose/features/library/application/library_selection_controller.dart';
import 'package:azurose/features/library/presentation/sections/album_detail_header_section.dart';
import 'package:azurose/features/library/presentation/sections/album_tracks_selection_bar_section.dart';
import 'package:azurose/features/library/presentation/widgets/album_track_row.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// One list entry: the header, its selection bar, a disc heading, or a track.
sealed class _AlbumEntry {
  const _AlbumEntry();
}

final class _HeaderEntry extends _AlbumEntry {
  const _HeaderEntry();
}

final class _SelectionBarEntry extends _AlbumEntry {
  const _SelectionBarEntry();
}

final class _DiscEntry extends _AlbumEntry {
  const _DiscEntry(this.disc);

  final int disc;
}

final class _TrackEntry extends _AlbumEntry {
  const _TrackEntry(this.index);

  final int index;
}

/// The scrolling body of the album detail page.
class AlbumTrackListSection extends ConsumerWidget {
  const AlbumTrackListSection({
    required this.state,
    required this.albumKey,
    required this.selection,
    required this.onTapRow,
    required this.onToggleRow,
    required this.onClearSelection,
    required this.menuControllerFor,
    this.summary,
    this.playingKey,
    super.key,
  });

  final AlbumTracksState state;
  final String albumKey;
  final AlbumSummary? summary;
  final String? playingKey;
  final LibrarySelection selection;

  /// Modifier-aware row tap (play, or select with Ctrl/Shift) by shown index.
  final ValueChanged<int> onTapRow;
  final ValueChanged<int> onToggleRow;
  final VoidCallback onClearSelection;
  final ActionMenuController Function(String trackKey) menuControllerFor;

  /// Prefetch the next page when this many pixels of list remain below.
  static const double _loadMoreThreshold = 600;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ThemeData theme = Theme.of(context);
    final bool selecting = selection.ordered.any(
      (int i) => i < state.tracks.length,
    );
    final Set<int> discs = <int>{
      for (final TrackRow track in state.tracks)
        track.discNumber > 0 ? track.discNumber : 1,
    };
    final bool multiDisc = discs.length > 1;
    final List<_AlbumEntry> entries = <_AlbumEntry>[
      const _HeaderEntry(),
      if (selecting) const _SelectionBarEntry(),
    ];
    int? currentDisc;
    for (int i = 0; i < state.tracks.length; i++) {
      final int disc = state.tracks[i].discNumber > 0
          ? state.tracks[i].discNumber
          : 1;
      if (multiDisc && disc != currentDisc) {
        entries.add(_DiscEntry(disc));
        currentDisc = disc;
      }
      entries.add(_TrackEntry(i));
    }
    final TrackRow first = state.tracks.first;
    final bool mixedQuality = state.tracks.any(
      (TrackRow t) => t.quality != first.quality,
    );
    return NotificationListener<ScrollNotification>(
      onNotification: (ScrollNotification notification) {
        if (notification.metrics.extentAfter < _loadMoreThreshold) {
          ref.read(albumTracksProvider(albumKey).notifier).loadMore().ignore();
        }
        return false;
      },
      child: LayoutBuilder(
        builder: (BuildContext context, BoxConstraints constraints) {
          final bool compact = constraints.maxWidth < 600;
          final double horizontal = compact ? 16 : 24;
          return ListView.builder(
            scrollCacheExtent: ScrollCacheExtent.pixels(compact ? 256 : 640),
            padding: EdgeInsets.fromLTRB(
              compact ? 0 : horizontal,
              compact ? 0 : 16,
              compact ? 0 : horizontal,
              24,
            ),
            addAutomaticKeepAlives: false,
            itemCount: entries.length,
            itemBuilder: (BuildContext context, int index) {
              return switch (entries[index]) {
                _HeaderEntry() => Padding(
                  padding: EdgeInsets.only(bottom: compact ? 8 : 16),
                  child: AlbumDetailHeaderSection(
                    state: state,
                    albumKey: albumKey,
                    summary: summary,
                    showMenu: !compact,
                  ),
                ),
                _SelectionBarEntry() => Padding(
                  padding: EdgeInsets.fromLTRB(
                    compact ? horizontal : 0,
                    0,
                    compact ? horizontal : 0,
                    8,
                  ),
                  child: AlbumTracksSelectionBarSection(
                    state: state,
                    selection: selection,
                    onClear: onClearSelection,
                  ),
                ),
                _DiscEntry(:final int disc) => Padding(
                  padding: EdgeInsets.fromLTRB(
                    compact ? horizontal : 0,
                    20,
                    compact ? horizontal : 0,
                    8,
                  ),
                  child: Row(
                    children: <Widget>[
                      Text(
                        l10n.albumDisc(disc),
                        style: theme.textTheme.titleSmall?.copyWith(
                          fontWeight: FontWeight.w600,
                          color: theme.colorScheme.onSurfaceVariant,
                        ),
                      ),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Divider(
                          height: 1,
                          thickness: 1,
                          color: theme.colorScheme.outlineVariant,
                        ),
                      ),
                    ],
                  ),
                ),
                // ListView.builder adds a RepaintBoundary per row automatically.
                _TrackEntry(index: final int trackIndex) => Padding(
                  padding: EdgeInsets.symmetric(
                    horizontal: compact ? 4 : 0,
                    vertical: 1,
                  ),
                  child: AlbumTrackRow(
                    track: state.tracks[trackIndex],
                    index: trackIndex,
                    albumKey: albumKey,
                    albumArtist: first.artist,
                    mixedQuality: mixedQuality,
                    isPlaying: playingKey == state.tracks[trackIndex].key,
                    isSelected: selection.contains(trackIndex),
                    onTap: () => onTapRow(trackIndex),
                    onToggleSelected: () => onToggleRow(trackIndex),
                    // A selected row drags the whole selection (WP5.14); an
                    // unselected one drags only itself.
                    dragTrackKeys: selection.contains(trackIndex)
                        ? <String>[
                            for (final int index in selection.ordered)
                              if (index < state.tracks.length)
                                state.tracks[index].key,
                          ]
                        : null,
                    menuController: menuControllerFor(
                      state.tracks[trackIndex].key,
                    ),
                  ),
                ),
              };
            },
          );
        },
      ),
    );
  }
}
