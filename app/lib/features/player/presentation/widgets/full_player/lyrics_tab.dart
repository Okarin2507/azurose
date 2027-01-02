/// The Lyrics tab of the supporting pane (WP5.4, UX_SPEC §4.6 S10).
///
/// Shows the current track's synced or plain lyrics from the projection
/// store (`Lyrics::Updated`), highlights and follows the active line, and
/// seeks when a synced line is tapped. States follow §8.1 S10: loading
/// ("Loading lyrics"), load error ("Can't read the lyrics file" + Reload),
/// empty ("No lyrics for this track" + Search online), partial (plain
/// lyrics labelled "Not synced") and offline (the search snackbar).
/// Search online opens the O5 lyric picker (WP5.6): it lists the provider candidates, previews
/// the chosen text and applies it to a sidecar `.lrc`. Reload re-reads the file.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/player/application/lyrics_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/lyric_picker_dialog.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/synced_lyrics_view.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:azurose_ui/widgets/pane_switcher.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The lyrics tab: header (source + actions) over the lyrics view/states.
class LyricsTab extends ConsumerStatefulWidget {
  const LyricsTab({super.key});

  @override
  ConsumerState<LyricsTab> createState() => _LyricsTabState();
}

class _LyricsTabState extends ConsumerState<LyricsTab> {
  /// Track key whose lyrics load command failed (the error state).
  String? _loadFailedKey;

  @override
  void initState() {
    super.initState();
    final String? key = ref.read(snapshotProvider)?.playback.current?.key;
    if (key != null) {
      _ensureLyrics(key);
    }
  }

  Future<void> _ensureAndReport(String? currentKey) async {
    if (currentKey == null) {
      return;
    }
    final bool ok = await ref
        .read(lyricsControllerProvider)
        .ensureLyrics(currentKey);
    if (!mounted) {
      return;
    }
    setState(() {
      if (ok) {
        if (_loadFailedKey == currentKey) {
          _loadFailedKey = null;
        }
      } else {
        _loadFailedKey = currentKey;
      }
    });
  }

  void _ensureLyrics(String? currentKey) {
    SchedulerBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        unawaited(_ensureAndReport(currentKey));
      }
    });
  }

  void _openPicker(Track track) {
    unawaited(showLyricPicker(context, track: track));
  }

  Future<void> _reload(String? currentKey) async {
    if (currentKey == null) {
      return;
    }
    setState(() {
      if (_loadFailedKey == currentKey) {
        _loadFailedKey = null;
      }
    });
    ref.read(lyricsControllerProvider).forgetRequested();
    await _ensureAndReport(currentKey);
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final Track? current = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.playback.current,
      ),
    );
    final LyricsUpdated? lyrics = ref.watch(lyricsProvider);
    // Ask once per track for its lyrics (the snapshot carries none); the
    // controller dedupes, and a fresh `Lyrics::Updated` lands by event.
    ref.listen<String?>(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.playback.current?.key,
      ),
      (String? previous, String? next) => _ensureLyrics(next),
    );
    if (current == null) {
      return StateMessage(
        icon: AzuroseIcons.lyrics,
        title: l10n.playerNothingPlaying,
      );
    }
    final bool appliesToCurrent =
        lyrics?.trackId == current.key || lyrics?.trackId == null;
    final LyricsDoc? doc = appliesToCurrent ? lyrics?.doc : null;
    final bool resolved = appliesToCurrent && lyrics != null;

    final Widget content = _loadFailedKey == current.key && doc == null
        ? StateMessage(
            key: ValueKey<String>('lyrics-error:${current.key}'),
            icon: AzuroseIcons.lyrics,
            title: l10n.lyricsLoadError,
            actionLabel: l10n.lyricsReload,
            onAction: () => unawaited(_reload(current.key)),
          )
        : !resolved
        ? KeyedSubtree(
            key: ValueKey<String>('lyrics-loading:${current.key}'),
            child: _loading(l10n),
          )
        : doc == null
        ? StateMessage(
            key: ValueKey<String>('lyrics-empty:${current.key}'),
            icon: AzuroseIcons.lyrics,
            title: l10n.lyricsNoneTitle,
            actionLabel: l10n.lyricsSearchOnline,
            onAction: () => _openPicker(current),
            secondaryLabel: l10n.lyricsReload,
            onSecondary: () => unawaited(_reload(current.key)),
          )
        : SyncedLyricsView(
            key: ValueKey<String>('lyrics-doc:${current.key}'),
            doc: doc,
            positionListenable: ref.watch(playbackPositionProvider),
            onSeekLine: (LyricLine line) => unawaited(
              ref.read(playerControllerProvider).seek(line.seconds),
            ),
          );

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (doc != null) _header(l10n, doc, current.key, current),
        Expanded(child: PaneSwitcher(child: content)),
      ],
    );
  }

  Widget _header(
    AppLocalizations l10n,
    LyricsDoc doc,
    String currentKey,
    Track current,
  ) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 10, 8, 2),
      child: Row(
        children: <Widget>[
          Expanded(
            child: Text(
              l10n.lyricsSourceLine(
                doc.source,
                doc.isSynced ? l10n.lyricsSynced : l10n.lyricsNotSynced,
              ),
              style: text.labelMedium?.copyWith(color: scheme.onSurfaceVariant),
            ),
          ),
          IconButton(
            onPressed: () => _openPicker(current),
            icon: const Icon(AzuroseIcons.search, size: 20),
            tooltip: l10n.lyricsSearchOnline,
            visualDensity: VisualDensity.compact,
          ),
          IconButton(
            onPressed: () => unawaited(_reload(currentKey)),
            icon: const Icon(AzuroseIcons.refresh, size: 20),
            tooltip: l10n.lyricsReload,
            visualDensity: VisualDensity.compact,
          ),
        ],
      ),
    );
  }

  Widget _loading(AppLocalizations l10n) {
    final TextTheme text = Theme.of(context).textTheme;
    return Column(
      children: <Widget>[
        const AzuroseLinearProgress(),
        Expanded(
          child: Center(
            child: Text(l10n.lyricsLoading, style: text.bodyMedium),
          ),
        ),
      ],
    );
  }
}
