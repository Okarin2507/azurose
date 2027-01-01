/// The S6 track list (UX_SPEC §4.4): header, then editable rows (reordered by
/// press-and-hold drag or via `⋮`), or a smart playlist's read-only rows.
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
    this.showHeaderMenu = true,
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
  final bool showHeaderMenu;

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

  /// A playlist may hold the same track id twice; key each row (and its menu
  /// controller) by the id and its occurrence so Flutter never sees a duplicate
  /// key.
  List<({TrackRow track, int occurrence})> _entries() {
    final List<({TrackRow track, int occurrence})> entries =
        <({TrackRow track, int occurrence})>[];
    final Map<String, int> seen = <String, int>{};
    for (final TrackRow track in widget.state.tracks) {
      final int occurrence = seen[track.key] ?? 0;
      seen[track.key] = occurrence + 1;
      entries.add((track: track, occurrence: occurrence));
    }
    return entries;
  }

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

  /// `Alt+↑` / `Alt+↓`: move one row by keyboard (UX_SPEC §9.3).
  void _move(int oldIndex, int newIndex) {
    final List<String> keys = widget.state.tracks
        .map((TrackRow row) => row.key)
        .toList(growable: true);
    if (newIndex < 0 || newIndex >= keys.length) {
      return;
    }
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

  List<String> _trackCovers() {
    final List<String> covers = <String>[];
    for (final TrackRow track in widget.state.tracks) {
      final String? path = track.coverThumbPath;
      if (path != null && path.isNotEmpty && !covers.contains(path)) {
        covers.add(path);
        if (covers.length == 4) {
          break;
        }
      }
    }
    return covers;
  }

  Widget _header() => PlaylistDetailHeaderSection(
    playlist: widget.playlist,
    name: widget.name,
    trackCount: widget.state.total,
    durationS: widget.state.durationS,
    target: widget.target,
    coverArt: widget.coverArt,
    trackCovers: _trackCovers(),
    smartRules: widget.smartRules,
    showMenu: widget.showHeaderMenu,
  );

  Widget _row(int index, int occurrence) {
    final TrackRow track = widget.state.tracks[index];
    final bool editable = !widget.playlist.isSmart;
    return PlaylistTrackRow(
      track: track,
      index: index,
      playlist: widget.playlist,
      isPlaying: widget.playingKey == track.key,
      onTap: () => _play(index),
      onRemove: editable ? () => _remove(track) : null,
      onMoveUp: editable && index > 0 ? () => _move(index, index - 1) : null,
      onMoveDown: editable && index < widget.state.tracks.length - 1
          ? () => _move(index, index + 1)
          : null,
      menuController: _menuControllerFor('${track.key}#$occurrence'),
    );
  }

  @override
  Widget build(BuildContext context) {
    final List<({TrackRow track, int occurrence})> entries = _entries();
    final int count = entries.length;
    if (widget.playlist.isSmart) {
      return NotificationListener<ScrollNotification>(
        onNotification: _onScroll,
        child: ListView.builder(
          addAutomaticKeepAlives: false,
          padding: const EdgeInsets.only(bottom: 16),
          scrollCacheExtent: const ScrollCacheExtent.pixels(640),
          itemCount: count + 1,
          itemBuilder: (BuildContext context, int index) => index == 0
              ? _header()
              : _row(index - 1, entries[index - 1].occurrence),
        ),
      );
    }
    // The official reorderable list owns the drag: editable rows wrap in
    // `ReorderableDelayedDragStartListener` so press-and-hold reorders
    // without cluttering rows with inline drag handles.
    return NotificationListener<ScrollNotification>(
      onNotification: _onScroll,
      child: ReorderableListView.builder(
        padding: const EdgeInsets.only(bottom: 16),
        scrollCacheExtent: const ScrollCacheExtent.pixels(640),
        header: _header(),
        buildDefaultDragHandles: false,
        itemCount: count,
        onReorderItem: _reorder,
        itemBuilder: (BuildContext context, int index) => KeyedSubtree(
          key: ValueKey<(String, int)>((
            entries[index].track.key,
            entries[index].occurrence,
          )),
          child: _row(index, entries[index].occurrence),
        ),
      ),
    );
  }
}
