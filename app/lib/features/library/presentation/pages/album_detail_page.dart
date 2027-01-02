/// Album detail (S3, UX_SPEC §4.3, §7.1 Album).
///
/// The header (cover, artist link, Play/Shuffle, the Album catalogue menu
/// with its ReplayGain scan) over the track list, grouped by disc on
/// multi-disc albums. Rows stay inside a 960 dp content column, so a 1920 px
/// window never stretches them edge to edge (P4 carry-over). Multi-select
/// works as in the library lists (Ctrl/Shift/Space), with the track
/// selection bar in place of the header actions when rows are selected.
///
/// The page is dumb (§3.8 Dart rule 2): it reads the track notifier and the
/// cached album summary, and calls Library's play controller.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_track_support.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/state/transient_back_controller.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/application/album_tracks_controller.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/application/library_selection_controller.dart';
import 'package:azurose/features/library/presentation/sections/album_detail_header_section.dart';
import 'package:azurose/features/library/presentation/sections/album_track_list_section.dart';
import 'package:azurose/features/library/presentation/widgets/selection_shortcuts.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The album detail route, keyed by the album's percent-encoded opaque key.
class AlbumDetailPage extends ConsumerStatefulWidget {
  const AlbumDetailPage({required this.albumKey, super.key});

  /// The opaque `AlbumSummary.key`, already decoded exactly once by go_router.
  final String albumKey;

  /// Content column cap (the P4 carry-over: no full-1920 rows).
  static const double _maxContentWidth = 960;

  @override
  ConsumerState<AlbumDetailPage> createState() => _AlbumDetailPageState();
}

class _AlbumDetailPageState extends ConsumerState<AlbumDetailPage> {
  late final TransientBackController _back;

  /// One menu controller per track, so an `itemBuilder` rebuild never reallocates it.
  final Map<String, ActionMenuController> _menuControllers =
      <String, ActionMenuController>{};

  LibrarySelection _selection = const LibrarySelection();

  @override
  void initState() {
    super.initState();
    _back = ref.read(transientBackProvider);
  }

  ActionMenuController _menuControllerFor(String trackKey) =>
      _menuControllers.putIfAbsent(trackKey, ActionMenuController.new);

  String get albumKey => widget.albumKey;

  void _play({int? start, bool shuffle = false}) => ref
      .read(libraryPlaybackProvider)
      .playAlbum(albumKey, start: start, shuffle: shuffle)
      .ignore();

  void _onRowTap(int index) {
    final HardwareKeyboard keyboard = HardwareKeyboard.instance;
    if (!keyboard.isAltPressed && keyboard.isShiftPressed) {
      final PlatformCapabilities caps = ref.read(capabilitiesProvider);
      final List<TrackRow>? rows = ref
          .read(albumTracksProvider(albumKey))
          .value
          ?.tracks;
      setState(
        () => _selection = _selection.rangeTo(
          index,
          isSelectable: rows == null
              ? null
              : (int i) =>
                    i >= rows.length || !isIosUnsupportedTrack(caps, rows[i]),
        ),
      );
      return;
    }
    if (!keyboard.isAltPressed && keyboard.isControlPressed) {
      setState(() => _selection = _selection.toggled(index));
      return;
    }
    if (_selection.isNotEmpty && !keyboard.isAltPressed) {
      setState(() => _selection = _selection.toggled(index));
      return;
    }
    _play(start: index);
  }

  @override
  void dispose() {
    _back.unregister(this);
    _menuControllers.clear();
    super.dispose();
  }

  /// Selection mode is a §2.3 transient layer on compact/Android.
  void _syncBackLayer() {
    final TransientBackController back = _back;
    if (_selection.isNotEmpty) {
      back.register(this, () {
        if (!mounted) {
          return false;
        }
        setState(() => _selection = _selection.cleared());
        return true;
      });
    } else {
      back.unregister(this);
    }
  }

  @override
  Widget build(BuildContext context) {
    _syncBackLayer();
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AsyncValue<AlbumTracksState> tracks = ref.watch(
      albumTracksProvider(albumKey),
    );
    final String? playingKey = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.playback.current?.key,
      ),
    );
    // The cached grid summary (when the album was opened from a list) gives
    // the header its year/quality/large cover; rows alone are the fallback.
    // A library change can shrink the album: drop stale selection indices.
    ref.listen<int>(libraryGenerationProvider, (int? previous, int next) {
      if (!mounted ||
          previous == null ||
          previous == next ||
          _selection.isEmpty) {
        return;
      }
      setState(() => _selection = _selection.cleared());
    });
    final AlbumSummary? summary = ref.watch(
      albumsProvider.select((AsyncValue<AlbumsState> s) {
        final List<AlbumSummary>? albums = s.value?.albums;
        if (albums == null) {
          return null;
        }
        for (final AlbumSummary album in albums) {
          if (album.key == albumKey) {
            return album;
          }
        }
        return null;
      }),
    );
    final AlbumTracksState? loadedTracks = tracks.value;
    final List<TrackRow>? rows = loadedTracks?.tracks;
    final String albumName = rows == null || rows.isEmpty
        ? (summary?.name ?? l10n.libraryAlbumsTab)
        : rows.first.album;
    final bool compact = MediaQuery.sizeOf(context).width < 600;
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(AzuroseIcons.arrowBack),
          // UX_SPEC §2.3: one back template, labelled with the parent's name.
          tooltip: l10n.backTo(l10n.navLibrary),
          onPressed: () =>
              context.canPop() ? context.pop() : context.go('/library'),
        ),
        title: Text(
          albumName.isEmpty ? l10n.libraryAlbumsTab : albumName,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
        ),
        actions: <Widget>[
          if (compact && loadedTracks != null && loadedTracks.tracks.isNotEmpty)
            buildAlbumDetailMenuButton(
              context: context,
              ref: ref,
              state: loadedTracks,
              albumKey: albumKey,
              summary: summary,
            ),
        ],
      ),
      body: SelectionShortcuts(
        onSelectAll: () {
          final AlbumTracksState? state = tracks.value;
          if (state != null) {
            final PlatformCapabilities caps = ref.read(capabilitiesProvider);
            setState(
              () => _selection = _selection.selectAll(
                state.tracks.length,
                isSelectable: (int i) =>
                    !isIosUnsupportedTrack(caps, state.tracks[i]),
              ),
            );
          }
        },
        onClear: () => setState(() => _selection = _selection.cleared()),
        clearEnabled: () => _selection.isNotEmpty,
        child: tracks.when(
          // A library generation bump keeps the list while the new page loads.
          skipLoadingOnReload: true,
          loading: () => const SizedBox.expand(),
          error: (Object error, StackTrace stack) => StateMessage(
            icon: AzuroseIcons.close,
            title: l10n.libraryLoadError,
            body: l10n.libraryLoadErrorBody,
            actionLabel: l10n.libraryRetry,
            onAction: () => ref
                .read(albumTracksProvider(albumKey).notifier)
                .refresh()
                .ignore(),
            detail: formatBridgeError(
              error,
              libraryPath: libraryPathFor(ref.watch(bridgeInfoProvider)),
            ),
            copyDetailLabel: l10n.commonCopyDetails,
          ),
          data: (AlbumTracksState state) {
            if (state.tracks.isEmpty) {
              final int generation = ref.watch(libraryGenerationProvider);
              // Same "not loaded yet" rule as the grid: a page from generation 0, or an
              // old page kept while the current generation reloads, is not an empty album.
              if (generation == 0 || state.generation != generation) {
                return const SizedBox.expand();
              }
              return StateMessage(
                icon: AzuroseIcons.album,
                title: l10n.albumEmpty,
                actionLabel: l10n.backTo(l10n.libraryAlbumsTab),
                onAction: () => context.go('/library'),
              );
            }
            return Align(
              alignment: Alignment.topCenter,
              child: ConstrainedBox(
                constraints: const BoxConstraints(
                  maxWidth: AlbumDetailPage._maxContentWidth,
                ),
                child: AlbumTrackListSection(
                  state: state,
                  albumKey: albumKey,
                  summary: summary,
                  playingKey: playingKey,
                  selection: _selection,
                  onTapRow: _onRowTap,
                  onToggleRow: (int index) =>
                      setState(() => _selection = _selection.toggled(index)),
                  onClearSelection: () =>
                      setState(() => _selection = _selection.cleared()),
                  menuControllerFor: _menuControllerFor,
                ),
              ),
            );
          },
        ),
      ),
    );
  }
}
