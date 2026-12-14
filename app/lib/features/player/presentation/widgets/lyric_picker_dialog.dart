/// The O5 lyric picker (WP5.6, GAP-B2, UX_SPEC §4.11): searches the enabled providers for one
/// track, previews a candidate and applies the chosen text as a sidecar `.lrc` (desktop) or into
/// the lyrics cache (mobile).
library;

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/application/lyric_picker_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Opens the lyric picker for [track].
Future<void> showLyricPicker(
  BuildContext context, {
  required Track track,
  LyricsSaveTarget target = LyricsSaveTarget.sidecar,
}) {
  final Widget body = LyricPickerDialog(track: track, target: target);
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
        constraints: const BoxConstraints(maxWidth: 720, maxHeight: 760),
        child: body,
      ),
    ),
  );
}

/// The picker's content.
class LyricPickerDialog extends ConsumerStatefulWidget {
  const LyricPickerDialog({
    required this.track,
    this.target = LyricsSaveTarget.sidecar,
    super.key,
  });

  final Track track;
  final LyricsSaveTarget target;

  @override
  ConsumerState<LyricPickerDialog> createState() => _LyricPickerDialogState();
}

class _LyricPickerDialogState extends ConsumerState<LyricPickerDialog> {
  List<OnlineLyricCandidate> _candidates = const <OnlineLyricCandidate>[];
  OnlineLyricCandidate? _selected;
  bool _searching = false;
  bool _searched = false;
  bool _searchFailed = false;
  bool _applying = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        _search();
      }
    });
  }

  Future<void> _search() async {
    if (_searching) {
      return;
    }
    setState(() {
      _searching = true;
      _searched = true;
    });
    final LyricSearchResult found = await ref
        .read(lyricPickerActionsProvider)
        .search(
          title: widget.track.title,
          artist: widget.track.artist,
          album: widget.track.album,
          durationS: widget.track.durationS > 0 ? widget.track.durationS : null,
        );
    if (!mounted) {
      return;
    }
    setState(() {
      _candidates = found.candidates;
      _searchFailed = found.failed;
      _selected = found.candidates.isEmpty ? null : found.candidates.first;
      _searching = false;
    });
  }

  Future<void> _apply() async {
    final OnlineLyricCandidate? candidate = _selected;
    final String? text = candidate?.text;
    if (candidate == null || text == null || text.isEmpty || _applying) {
      return;
    }
    setState(() => _applying = true);
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool ok = await ref
        .read(lyricPickerActionsProvider)
        .apply(trackId: widget.track.key, text: text, target: widget.target);
    if (!mounted) {
      return;
    }
    setState(() => _applying = false);
    if (!ok) {
      return;
    }
    ref
        .read(actionSnackBarProvider)
        .show(SnackMessage(text: l10n.lyricPickerApplied));
    Navigator.of(context).pop();
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ThemeData theme = Theme.of(context);
    final OnlineLyricCandidate? selected = _selected;
    return SafeArea(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 12, 16, 16),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Row(
              children: <Widget>[
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Text(
                        l10n.lyricPickerTitle,
                        style: theme.textTheme.titleLarge,
                      ),
                      Text(
                        widget.track.album.isEmpty
                            ? '${widget.track.title} · ${widget.track.artist}'
                            : '${widget.track.title} · ${widget.track.artist} · ${widget.track.album}',
                        style: theme.textTheme.bodySmall,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ],
                  ),
                ),
                IconButton(
                  icon: const Icon(AzuroseIcons.search),
                  tooltip: l10n.commonSearchOnline,
                  onPressed: _searching ? null : _search,
                ),
                IconButton(
                  icon: const Icon(AzuroseIcons.close),
                  tooltip: l10n.commonClose,
                  onPressed: () => Navigator.of(context).pop(),
                ),
              ],
            ),
            if (_searching || _applying) const LinearProgressIndicator(),
            const SizedBox(height: 8),
            Expanded(
              child: _searching
                  ? const SizedBox.shrink()
                  : _candidates.isEmpty
                  ? Center(
                      child: Text(
                        _searchFailed
                            ? l10n.lyricPickerSearchFailed
                            : _searched
                            ? l10n.lyricPickerNoResults
                            : l10n.commonSearchOnline,
                        textAlign: TextAlign.center,
                      ),
                    )
                  : LayoutBuilder(
                      builder:
                          (BuildContext context, BoxConstraints constraints) {
                            final Widget list = ListView.builder(
                              itemCount: _candidates.length,
                              itemBuilder: (BuildContext context, int index) {
                                final OnlineLyricCandidate candidate =
                                    _candidates[index];
                                return ListTile(
                                  selected: candidate == selected,
                                  title: Text(
                                    candidate.title,
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                  ),
                                  subtitle: Text(
                                    <String>[
                                      if (candidate.artist.isNotEmpty)
                                        candidate.artist,
                                      candidate.source,
                                      if (candidate.instrumental)
                                        l10n.lyricPickerInstrumental
                                      else if (candidate.synced)
                                        l10n.lyricPickerSynced
                                      else
                                        l10n.lyricPickerPlain,
                                    ].join(' · '),
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                  ),
                                  onTap: () =>
                                      setState(() => _selected = candidate),
                                );
                              },
                            );
                            final Widget preview = SingleChildScrollView(
                              padding: const EdgeInsets.all(12),
                              child: Text(
                                selected?.text ?? l10n.lyricPickerNoResults,
                                style: theme.textTheme.bodyMedium,
                              ),
                            );
                            if (constraints.maxWidth < 600) {
                              return Column(
                                crossAxisAlignment: CrossAxisAlignment.stretch,
                                children: <Widget>[
                                  Flexible(child: list),
                                  const Divider(height: 1),
                                  Expanded(child: preview),
                                ],
                              );
                            }
                            return Row(
                              crossAxisAlignment: CrossAxisAlignment.stretch,
                              children: <Widget>[
                                SizedBox(width: 280, child: list),
                                const VerticalDivider(width: 1),
                                Expanded(child: preview),
                              ],
                            );
                          },
                    ),
            ),
            const SizedBox(height: 8),
            OverflowBar(
              alignment: MainAxisAlignment.end,
              overflowAlignment: OverflowBarAlignment.end,
              children: <Widget>[
                TextButton(
                  onPressed: () => Navigator.of(context).pop(),
                  child: Text(l10n.commonCancel),
                ),
                const SizedBox(width: 8),
                FilledButton(
                  onPressed:
                      selected?.text == null ||
                          selected!.text!.isEmpty ||
                          _applying
                      ? null
                      : _apply,
                  child: Text(l10n.lyricPickerApply),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
