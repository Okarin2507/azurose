/// The O6 lyrics batch dialog (WP5.6, UX_SPEC §4.11): targets, save target, providers and
/// "Skip tracks that already have lyrics".
///
/// While it runs the dialog shows a `LinearProgressIndicator` and the last reported track from
/// `Lyrics::BatchProgress`; closing it leaves the run alive, and the shell's banner keeps the
/// progress visible with a Cancel action. The summary arrives as `Lyrics::BatchFinished`.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/ios_documents.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/application/lyrics_batch_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_text_entry_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Opens the O6 dialog.
Future<void> showLyricsBatchDialog(BuildContext context) {
  final Widget body = const LyricsBatchDialog();
  if (MediaQuery.sizeOf(context).width < 600) {
    return showDialog<void>(
      context: context,
      builder: (BuildContext dialogContext) => Dialog.fullscreen(child: body),
    );
  }
  return showDialog<void>(
    context: context,
    builder: (BuildContext dialogContext) => Dialog(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 620, maxHeight: 720),
        child: body,
      ),
    ),
  );
}

/// The batch dialog's content.
class LyricsBatchDialog extends ConsumerStatefulWidget {
  const LyricsBatchDialog({super.key});

  @override
  ConsumerState<LyricsBatchDialog> createState() => _LyricsBatchDialogState();
}

class _LyricsBatchDialogState extends ConsumerState<LyricsBatchDialog> {
  List<String> _targets = const <String>[];
  LyricsSaveMode _mode = LyricsSaveMode.sidecarLrc;
  bool _skipExisting = true;
  bool _starting = false;
  bool _loaded = false;
  int? _jobId;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) async {
      final List<String> folders = await ref
          .read(lyricsBatchActionsProvider)
          .libraryFolders();
      if (mounted) {
        setState(() {
          _targets = folders;
          _loaded = true;
        });
      }
    });
  }

  Future<void> _addFolder() async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final LyricsBatchActions actions = ref.read(lyricsBatchActionsProvider);
    List<String> picked;
    try {
      picked = await actions.pickFolders();
    } on PickerUnavailable {
      if (!mounted) {
        return;
      }
      final String? typed = await SettingsTextEntryDialog.show(
        context,
        title: l10n.pickerTypeFolderPath,
        label: l10n.pickerFolderPathLabel,
        confirmLabel: l10n.commonSave,
      );
      picked = typed == null ? const <String>[] : <String>[typed];
    }
    if (!mounted || picked.isEmpty) {
      return;
    }
    setState(() {
      _targets = <String>{..._targets, ...picked}.toList(growable: false);
    });
  }

  Future<void> _start() async {
    if (_starting || _targets.isEmpty) {
      return;
    }
    setState(() => _starting = true);
    final int? jobId = await ref
        .read(lyricsBatchActionsProvider)
        .start(targets: _targets, saveMode: _mode, skipExisting: _skipExisting);
    if (!mounted) {
      return;
    }
    setState(() {
      _starting = false;
      _jobId = jobId;
    });
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ThemeData theme = Theme.of(context);
    final ({LyricsBatchProgress? progress, LyricsBatchSummary? summary}) batch =
        ref.watch(
          projectionProvider.select(
            (ProjectionState s) => (
              progress: s.lyricsBatchProgress,
              summary: s.lyricsBatchFinished,
            ),
          ),
        );
    final LyricsBatchProgress? progress = batch.progress;
    final LyricsBatchSummary? summary = batch.summary;
    final AppSettings? settings = ref
        .watch(settingsForLyricsBatchProvider)
        .value;
    final bool providersOn =
        settings == null ||
        settings.lyricsLrclib ||
        settings.lyricsNetease ||
        settings.lyricsKugou ||
        settings.lyricsOvh;
    final bool running = progress != null;
    return SafeArea(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(20, 12, 20, 16),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Row(
              children: <Widget>[
                Expanded(
                  child: Text(
                    l10n.lyricsBatchTitle,
                    style: theme.textTheme.titleLarge,
                  ),
                ),
                IconButton(
                  icon: const Icon(AzuroseIcons.close),
                  tooltip: l10n.commonClose,
                  onPressed: () => Navigator.of(context).pop(),
                ),
              ],
            ),
            Flexible(
              child: SingleChildScrollView(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    Text(
                      l10n.lyricsBatchBody,
                      style: theme.textTheme.bodySmall,
                    ),
                    const SizedBox(height: 12),
                    Text(
                      l10n.lyricsBatchFolders,
                      style: theme.textTheme.titleSmall,
                    ),
                    for (final String target in _targets)
                      ListTile(
                        dense: true,
                        leading: const Icon(AzuroseIcons.folderOpen),
                        title: Text(
                          libraryFolderLabel(l10n, target),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                        trailing: IconButton(
                          icon: const Icon(AzuroseIcons.close),
                          tooltip: l10n.commonRemove,
                          onPressed: running
                              ? null
                              : () => setState(
                                  () => _targets = _targets
                                      .where((String t) => t != target)
                                      .toList(growable: false),
                                ),
                        ),
                      ),
                    Align(
                      alignment: Alignment.centerLeft,
                      child: TextButton.icon(
                        icon: const Icon(AzuroseIcons.add),
                        label: Text(l10n.lyricsBatchAddFolder),
                        onPressed: running ? null : _addFolder,
                      ),
                    ),
                    if (!_loaded) const LinearProgressIndicator(),
                    if (_targets.isEmpty && _loaded)
                      Text(
                        l10n.lyricsBatchNoTargets,
                        style: TextStyle(color: theme.colorScheme.error),
                      ),
                    if (!providersOn)
                      Text(
                        l10n.lyricsBatchNoProviders,
                        style: TextStyle(color: theme.colorScheme.error),
                      ),
                    const SizedBox(height: 12),
                    Text(
                      l10n.lyricsBatchSaveTarget,
                      style: theme.textTheme.titleSmall,
                    ),
                    SegmentedButton<LyricsSaveMode>(
                      segments: <ButtonSegment<LyricsSaveMode>>[
                        ButtonSegment<LyricsSaveMode>(
                          value: LyricsSaveMode.sidecarLrc,
                          label: Text(l10n.lyricsBatchSidecar),
                        ),
                        ButtonSegment<LyricsSaveMode>(
                          value: LyricsSaveMode.embedTag,
                          label: Text(l10n.lyricsBatchEmbed),
                        ),
                        ButtonSegment<LyricsSaveMode>(
                          value: LyricsSaveMode.both,
                          label: Text(l10n.lyricsBatchBoth),
                        ),
                      ],
                      selected: <LyricsSaveMode>{_mode},
                      onSelectionChanged: running
                          ? null
                          : (Set<LyricsSaveMode> value) =>
                                setState(() => _mode = value.single),
                    ),
                    SwitchListTile(
                      contentPadding: EdgeInsets.zero,
                      title: Text(l10n.lyricsBatchSkip),
                      value: _skipExisting,
                      onChanged: running
                          ? null
                          : (bool value) =>
                                setState(() => _skipExisting = value),
                    ),
                    if (running) ...<Widget>[
                      const SizedBox(height: 12),
                      LinearProgressIndicator(
                        value: progress.discoveredTotal > 0
                            ? progress.processed / progress.discoveredTotal
                            : null,
                      ),
                      const SizedBox(height: 6),
                      Text(
                        progress.discoveredTotal > 0
                            ? l10n.lyricsBatchRunning(
                                progress.processed,
                                progress.discoveredTotal,
                              )
                            : l10n.lyricsBatchDiscovering,
                      ),
                      if (progress.latest != null)
                        Text(
                          progress.latest!.trackLabel,
                          style: theme.textTheme.bodySmall,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                    ],
                    if (summary != null &&
                        _jobId != null &&
                        summary.jobId == _jobId &&
                        !running)
                      Padding(
                        padding: const EdgeInsets.only(top: 12),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: <Widget>[
                            Text(
                              summary.cancelled
                                  ? l10n.lyricsBatchCancelledTitle
                                  : l10n.lyricsBatchFinishedTitle,
                              style: theme.textTheme.titleSmall,
                            ),
                            Text(
                              l10n.lyricsBatchSummary(
                                summary.foundSynced,
                                summary.foundPlain,
                                summary.skipped,
                                summary.notFound,
                                summary.failed,
                              ),
                            ),
                          ],
                        ),
                      ),
                  ],
                ),
              ),
            ),
            const SizedBox(height: 12),
            OverflowBar(
              alignment: MainAxisAlignment.end,
              overflowAlignment: OverflowBarAlignment.end,
              children: <Widget>[
                if (running)
                  TextButton(
                    onPressed: () =>
                        ref.read(lyricsBatchActionsProvider).cancel(),
                    child: Text(l10n.lyricsBatchCancel),
                  )
                else
                  TextButton(
                    onPressed: () => Navigator.of(context).pop(),
                    child: Text(l10n.commonCancel),
                  ),
                const SizedBox(width: 8),
                FilledButton(
                  onPressed:
                      _starting || running || _targets.isEmpty || !providersOn
                      ? null
                      : _start,
                  child: Text(l10n.lyricsBatchStart),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
