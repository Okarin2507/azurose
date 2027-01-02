/// The shared empty-library state of the three Library tabs (UX_SPEC §4.10
/// UX-D26, §8.1 S2): one set of parts for Albums, Artists and Tracks.
///
/// Idle: "Library is empty" with "Add music" (the folder picker) and a
/// "Rescan library" secondary. While a scan runs the same parts show
/// "Scanning" instead of "Add music" (§4.10) — the scan banner above carries
/// the counts and the Cancel action, so this state needs no buttons.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The empty library, with its Add music / Rescan actions supplied by the tab.
class LibraryEmptyState extends ConsumerWidget {
  const LibraryEmptyState({
    required this.onAddMusic,
    required this.onRescan,
    super.key,
  });

  /// Opens the folder picker (the tab's playback controller picks + scans).
  final VoidCallback onAddMusic;

  /// Rescans the configured folders.
  final VoidCallback onRescan;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool scanning = ref.watch(
      projectionProvider.select((ProjectionState s) => s.scanProgress != null),
    );
    if (scanning) {
      return StateMessage(
        icon: AzuroseIcons.folderOpen,
        title: l10n.libraryEmptyScanning,
        body: l10n.libraryEmptyScanningBody,
      );
    }
    return StateMessage(
      icon: AzuroseIcons.folderOpen,
      title: l10n.libraryEmpty,
      actionLabel: l10n.libraryAddMusic,
      onAction: onAddMusic,
      secondaryLabel: l10n.libraryRescan,
      onSecondary: onRescan,
    );
  }
}
