/// The S6 track list (UX_SPEC §4.4): header, then editable rows with a drag handle and remove, or
/// a smart playlist's read-only rows.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/playlists/application/playlist_detail_controller.dart';
import 'package:azurose/features/playlists/application/playlist_detail_state.dart';
import 'package:azurose/features/playlists/application/playlist_tracks_controller.dart';
import 'package:azurose/features/playlists/presentation/sections/playlist_detail_header_section.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlist_track_row.dart';
import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The scrolling body of the playlist detail page.
class PlaylistTrackListSection extends ConsumerStatefulWidget {
  const PlaylistTrackListSection({
    required this.state,
    required this.playlist,
    required this.name,
    required this.target,
    this.playingKey,
    this.coverArt,
    this.smartRules,
    super.key,
  });

  final PlaylistTracksState state;
  final PlaylistRef playlist;
  final String name;

  /// The header's menu target (already resolved by the page).
  final PlaylistTarget target;
  final String? playingKey;
  final String? coverArt;
  final List<SmartRuleData>? smartRules;

  @override
  ConsumerState<PlaylistTrackListSection> createState() =>
      _PlaylistTrackListSectionState();
}

class _PlaylistTrackListSectionState
    extends ConsumerState<PlaylistTrackListSection> {
  final Map<String, ActionMenuController> _menuControllers =
      <String, ActionMenuController>{};

  /// Prefetch the next page when this many pixels of list remain below.
  static const double _loadMoreThreshold = 600;

  ActionMenuController _menuControllerFor(String trackKey) =>
      _menuControllers.putIfAbsent(trackKey, ActionMenuController.new);

  @override
  void dispose() {
    _menuControllers.clear();
    super.dispose();
  }

  PlaylistDetailActions get _actions => ref.read(playlistDetailActionsProvider);

  void _play(int index) => fire(_actions.play(widget.playlist, start: index));

  void _remove(TrackRow track) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    fire(
      _actions
          .removeTrack(
            playlist: widget.playlist,
            track: track,
            shownOrder: widget.state.tracks
                .map((TrackRow row) => row.key)
                .toList(growable: false),
            confirmation: l10n.snackRemovedFromPlaylist(widget.name),
            undoLabel: l10n.snackUndo,
          )
          .then((_) {}),
    );
  }

  void _reorder(int oldIndex, int newIndex) {
    final List<String> keys = widget.state.tracks
        .map((TrackRow row) => row.key)
        .toList(growable: true);
    final String moved = keys.removeAt(oldIndex);
    keys.insert(newIndex, moved);
    fire(_actions.reorder(widget.playlist, keys));
  }

  bool _onScroll(ScrollNotification notification) {
    if (notification.metrics.extentAfter < _loadMoreThreshold) {
      ref.read(playlistTracksProvider(widget.playlist).notifier).loadMore();
    }
    return false;
  }

  Widget _header() => PlaylistDetailHeaderSection(
    playlist: widget.playlist,
    name: widget.name,
    trackCount: widget.state.total,
    durationS: widget.state.durationS,
    target: widget.target,
    coverArt: widget.coverArt,
    smartRules: widget.smartRules,
  );

  Widget _row(int index) {
    final TrackRow track = widget.state.tracks[index];
    return PlaylistTrackRow(
      track: track,
      index: index,
      playlist: widget.playlist,
      isPlaying: widget.playingKey == track.key,
      onTap: () => _play(index),
      onRemove: widget.playlist.isSmart ? null : () => _remove(track),
      menuController: _menuControllerFor(track.key),
    );
  }

  @override
  Widget build(BuildContext context) {
    final int count = widget.state.tracks.length;
    if (widget.playlist.isSmart) {
      return NotificationListener<ScrollNotification>(
        onNotification: _onScroll,
        child: ListView.builder(
          padding: const EdgeInsets.only(bottom: 16),
          itemCount: count + 1,
          itemBuilder: (BuildContext context, int index) =>
              index == 0 ? _header() : _row(index - 1),
        ),
      );
    }
    // The official reorderable list owns the drag: a row's handle is a
    // `ReorderableDragStartListener`, so desktop drags start immediately and
    // no long-press is needed (UX_SPEC §4.4).
    return NotificationListener<ScrollNotification>(
      onNotification: _onScroll,
      child: ReorderableListView.builder(
        padding: const EdgeInsets.only(bottom: 16),
        header: _header(),
        buildDefaultDragHandles: false,
        itemCount: count,
        onReorderItem: _reorder,
        itemBuilder: (BuildContext context, int index) => KeyedSubtree(
          key: ValueKey<String>(widget.state.tracks[index].key),
          child: _row(index),
        ),
      ),
    );
  }
}
