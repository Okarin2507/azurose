/// The Lyrics tab of the supporting pane (WP5.4, UX_SPEC §4.6 S10).
///
/// Shows the current track's synced or plain lyrics from the projection
/// store (`Lyrics::Updated`), highlights and follows the active line, and
/// seeks when a synced line is tapped. States follow §8.1 S10: loading
/// ("Loading lyrics"), load error ("Can't read the lyrics file" + Reload),
/// empty ("No lyrics for this track" + Search online), partial (plain
/// lyrics labelled "Not synced") and offline (the search snackbar).
/// Search online applies the best provider candidate (the lyric picker
/// dialog is WP5.6's); Reload re-reads the file. A search is bound to the
/// track it started on: switching tracks re-enables the button and the
/// stale outcome is dropped silently (WP5.4 review).
library;

import 'dart:async';

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/player/application/lyrics_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/synced_lyrics_view.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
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
  /// Track key a Search online attempt is running for, if any.
  String? _searchingKey;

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

  Future<void> _searchOnline(AppLocalizations l10n, String key) async {
    if (_searchingKey == key) {
      return;
    }
    setState(() => _searchingKey = key);
    final LyricsSearchOutcome outcome = await ref
        .read(lyricsControllerProvider)
        .searchOnlineAndApplyBest();
    if (!mounted) {
      return;
    }
    if (_searchingKey == key) {
      setState(() => _searchingKey = null);
    }
    // A stale outcome (track changed mid-search) never surfaces here.
    if (outcome == LyricsSearchOutcome.staleTrack ||
        ref.read(snapshotProvider)?.playback.current?.key != key) {
      return;
    }
    final ActionSnackBarService snackBar = ref.read(actionSnackBarProvider);
    switch (outcome) {
      case LyricsSearchOutcome.applied:
        break; // The engine announces the saved doc and a notice.
      case LyricsSearchOutcome.noneFound:
        snackBar.show(SnackMessage(text: l10n.lyricsSearchNone));
      case LyricsSearchOutcome.unreachable:
        snackBar.show(
          SnackMessage(text: l10n.lyricsSearchUnreachable, isError: true),
        );
      case LyricsSearchOutcome.staleTrack:
        break;
    }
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
    final bool searchingThis = _searchingKey == current.key;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (doc != null) _header(l10n, doc, current.key, searchingThis),
        Expanded(
          child: _loadFailedKey == current.key && doc == null
              ? StateMessage(
                  icon: AzuroseIcons.lyrics,
                  title: l10n.lyricsLoadError,
                  actionLabel: l10n.lyricsReload,
                  onAction: () => unawaited(_reload(current.key)),
                )
              : !resolved
              ? _loading(l10n)
              : doc == null
              ? StateMessage(
                  icon: AzuroseIcons.lyrics,
                  title: l10n.lyricsNoneTitle,
                  actionLabel: l10n.lyricsSearchOnline,
                  onAction: searchingThis
                      ? null
                      : () => unawaited(_searchOnline(l10n, current.key)),
                  secondaryLabel: l10n.lyricsReload,
                  onSecondary: () => unawaited(_reload(current.key)),
                )
              : SyncedLyricsView(
                  doc: doc,
                  positionListenable: ref.watch(playbackPositionProvider),
                  onSeekLine: (LyricLine line) => unawaited(
                    ref.read(playerControllerProvider).seek(line.seconds),
                  ),
                ),
        ),
      ],
    );
  }

  Widget _header(
    AppLocalizations l10n,
    LyricsDoc doc,
    String currentKey,
    bool searchingThis,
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
          TextButton(
            onPressed: searchingThis
                ? null
                : () => unawaited(_searchOnline(l10n, currentKey)),
            child: Text(l10n.lyricsSearchOnline),
          ),
          TextButton(
            onPressed: () => unawaited(_reload(currentKey)),
            child: Text(l10n.lyricsReload),
          ),
        ],
      ),
    );
  }

  Widget _loading(AppLocalizations l10n) {
    final TextTheme text = Theme.of(context).textTheme;
    return Column(
      children: <Widget>[
        const LinearProgressIndicator(),
        Expanded(
          child: Center(
            child: Text(l10n.lyricsLoading, style: text.bodyMedium),
          ),
        ),
      ],
    );
  }
}
