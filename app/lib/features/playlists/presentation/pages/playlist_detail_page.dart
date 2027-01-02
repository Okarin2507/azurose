/// Playlist detail (S6, UX_SPEC §4.4): Favorites, a custom playlist or a smart playlist.
///
/// The page is dumb (§3.8 Dart rule 2): it reads the collections and the paged track notifier,
/// and calls the feature's `application/` commands. It serves both the Compact/Medium pushed
/// route and the Expanded list-detail pane, which is why [embedded] skips the Scaffold.
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/playlist_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/playlists/application/collections_controller.dart';
import 'package:azurose/features/playlists/application/playlist_detail_controller.dart';
import 'package:azurose/features/playlists/application/playlist_detail_state.dart';
import 'package:azurose/features/playlists/application/playlist_tracks_controller.dart';
import 'package:azurose/features/playlists/presentation/sections/playlist_detail_header_section.dart';
import 'package:azurose/features/playlists/presentation/sections/playlist_track_list_section.dart';
import 'package:azurose/features/playlists/presentation/widgets/smart_playlist_dialog.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// One playlist's page (S6).
class PlaylistDetailPage extends ConsumerStatefulWidget {
  const PlaylistDetailPage({
    required this.playlist,
    this.embedded = false,
    this.onResetSelection,
    super.key,
  });

  /// Which playlist to show.
  final PlaylistRef playlist;

  /// True inside the Expanded master-detail pane: no Scaffold or back button.
  final bool embedded;

  /// Expanded pane only: reset the master selection when the playlist disappears.
  final VoidCallback? onResetSelection;

  @override
  ConsumerState<PlaylistDetailPage> createState() => _PlaylistDetailPageState();
}

class _PlaylistDetailPageState extends ConsumerState<PlaylistDetailPage> {
  /// The collection row for a custom or smart playlist, or null when it is gone.
  ({String name, String? cover, int count})? _summary(
    CollectionsSnapshot? data,
    AppLocalizations l10n,
  ) {
    if (data == null) {
      return null;
    }
    if (widget.playlist.isLiked) {
      return (
        name: l10n.playlistsFavorites,
        cover: null,
        count: data.liked.length,
      );
    }
    if (widget.playlist.isCustom) {
      for (final PlaylistData playlist in data.playlists) {
        if (playlist.id == widget.playlist.id) {
          return (
            name: playlist.name,
            cover: playlist.coverArt,
            count: playlist.trackIds.length,
          );
        }
      }
      return null;
    }
    for (final SmartPlaylistData playlist
        in data.smart ?? const <SmartPlaylistData>[]) {
      if (playlist.id == widget.playlist.id) {
        return (name: playlist.name, cover: null, count: -1);
      }
    }
    return null;
  }

  List<SmartRuleData>? _smartRules(CollectionsSnapshot? data) {
    if (!widget.playlist.isSmart || data == null) {
      return null;
    }
    for (final SmartPlaylistData playlist
        in data.smart ?? const <SmartPlaylistData>[]) {
      if (playlist.id == widget.playlist.id) {
        return playlist.rules;
      }
    }
    return null;
  }

  Future<void> _rename(String name) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String? next = await showPlaylistNameDialog(
      context,
      title: l10n.playlistRenameTitle,
      initial: name,
    );
    if (!mounted || next == null || next.trim().isEmpty) {
      return;
    }
    await ref
        .read(playlistDetailActionsProvider)
        .rename(widget.playlist, next.trim());
  }

  Future<void> _editRules() async {
    final CollectionsSnapshot? data = ref.read(collectionsProvider).value;
    final List<SmartPlaylistData> smart =
        data?.smart ?? const <SmartPlaylistData>[];
    for (final SmartPlaylistData playlist in smart) {
      if (playlist.id == widget.playlist.id) {
        await showSmartPlaylistDialog(context, existing: playlist);
        return;
      }
    }
  }

  PlaylistTarget _target(AppLocalizations l10n, String name, String? cover) {
    final PlaylistDetailActions actions = ref.read(
      playlistDetailActionsProvider,
    );
    return PlaylistTarget(
      name: name,
      kind: widget.playlist.catalogueKind,
      playlistId: widget.playlist.id,
      onPlay: () => fire(actions.play(widget.playlist)),
      onShuffle: () => fire(actions.play(widget.playlist, shuffle: true)),
      onPlayNext: () => fire(actions.playNext(widget.playlist, l10n)),
      onAddToQueue: () => fire(actions.addToQueue(widget.playlist, l10n)),
      onRename: widget.playlist.isCustom ? () => _rename(name) : null,
      onEditRules: widget.playlist.isSmart ? _editRules : null,
      onChangeCover: widget.playlist.isCustom
          ? () => fire(actions.changeCover(widget.playlist, l10n))
          : null,
      onRemoveCover: widget.playlist.isCustom && cover != null
          ? () => fire(actions.removeCover(widget.playlist))
          : null,
    );
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AsyncValue<CollectionsSnapshot> collections = ref.watch(
      collectionsProvider,
    );
    final AsyncValue<PlaylistTracksState> tracks = ref.watch(
      playlistTracksProvider(widget.playlist),
    );
    final Widget content = _content(
      context,
      l10n,
      collections,
      tracks,
      compactAppBarMenu: !widget.embedded && MediaQuery.sizeOf(context).width < 600,
    );
    if (widget.embedded) {
      return content;
    }
    final bool compact = MediaQuery.sizeOf(context).width < 600;
    final ({String name, String? cover, int count})? summary = compact
        ? _summary(collections.value, l10n)
        : null;
    final List<UiMenuSection> appBarMenuSections = summary == null
        ? const <UiMenuSection>[]
        : PlaylistActions.menu(
            ref.read(catalogueCommandsProvider),
            l10n,
            _target(l10n, summary.name, summary.cover),
          );
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(AzuroseIcons.arrowBack),
          tooltip: l10n.backTo(l10n.navPlaylists),
          onPressed: () => context.canPop()
              ? context.pop()
              : context.go(PlaylistsRoutes.playlists),
        ),
        actions: <Widget>[
          if (appBarMenuSections.isNotEmpty)
            ActionMenuButton(
              tooltip: l10n.actionMoreOptions,
              sections: appBarMenuSections,
            ),
        ],
      ),
      body: content,
    );
  }

  Widget _content(
    BuildContext context,
    AppLocalizations l10n,
    AsyncValue<CollectionsSnapshot> collections,
    AsyncValue<PlaylistTracksState> tracks, {
    required bool compactAppBarMenu,
  }) {
    if (collections.hasError || tracks.hasError) {
      return StateMessage(
        icon: AzuroseIcons.close,
        title: l10n.playlistDetailLoadError,
        body: l10n.playlistDetailLoadErrorBody,
        actionLabel: l10n.libraryRetry,
        onAction: () {
          if (collections.hasError) {
            ref.read(collectionsProvider.notifier).refresh().ignore();
          }
          if (tracks.hasError) {
            ref
                .read(playlistTracksProvider(widget.playlist).notifier)
                .refresh()
                .ignore();
          }
        },
      );
    }
    final CollectionsSnapshot? data = collections.value;
    if (data == null) {
      return const SizedBox.expand();
    }
    final ({String name, String? cover, int count})? summary = _summary(
      data,
      l10n,
    );
    if (summary == null) {
      return StateMessage(
        icon: AzuroseIcons.playlistPlay,
        title: l10n.playlistDetailNotFound,
        body: l10n.playlistDetailNotFoundBody,
        actionLabel: l10n.backTo(l10n.navPlaylists),
        onAction: () {
          if (widget.embedded && widget.onResetSelection != null) {
            widget.onResetSelection!();
          } else {
            context.go(PlaylistsRoutes.playlists);
          }
        },
      );
    }
    final PlaylistTracksState? rows = tracks.value;
    if (rows == null) {
      return const SizedBox.expand();
    }
    final PlaylistTarget target = _target(l10n, summary.name, summary.cover);
    final Widget body = rows.tracks.isEmpty && !rows.hasMore
        ? _empty(
            l10n,
            summary.name,
            target,
            summary.cover,
            data,
            showHeaderMenu: !compactAppBarMenu,
          )
        : PlaylistTrackListSection(
            state: rows,
            playlist: widget.playlist,
            name: summary.name,
            target: target,
            playingKey: ref.watch(
              projectionProvider.select(
                (ProjectionState state) =>
                    state.snapshot?.playback.current?.key,
              ),
            ),
            coverArt: summary.cover,
            smartRules: _smartRules(data),
            showHeaderMenu: !compactAppBarMenu,
          );
    return CallbackShortcuts(
      bindings: <ShortcutActivator, VoidCallback>{
        if (widget.playlist.isCustom)
          const SingleActivator(LogicalKeyboardKey.f2): () =>
              _rename(summary.name),
      },
      child: body,
    );
  }

  Widget _empty(
    AppLocalizations l10n,
    String name,
    PlaylistTarget target,
    String? cover,
    CollectionsSnapshot data, {
    required bool showHeaderMenu,
  }) {
    return Column(
      children: <Widget>[
        PlaylistDetailHeaderSection(
          playlist: widget.playlist,
          name: name,
          trackCount: 0,
          durationS: 0,
          target: target,
          coverArt: cover,
          smartRules: _smartRules(data),
          showMenu: showHeaderMenu,
        ),
        Expanded(
          child: StateMessage(
            icon: AzuroseIcons.playlistPlay,
            title: l10n.playlistDetailEmpty,
            body: widget.playlist.isSmart
                ? l10n.playlistDetailEmptySmartBody
                : l10n.playlistDetailEmptyBody,
            actionLabel: widget.playlist.isSmart
                ? null
                : l10n.playlistDetailAddSongs,
            onAction: widget.playlist.isSmart
                ? null
                : () => context.go(LibraryRoutes.library),
          ),
        ),
      ],
    );
  }
}
