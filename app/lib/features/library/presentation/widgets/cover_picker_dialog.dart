/// The O5 album cover picker (WP5.6, UX_SPEC §3.2 O5, §4.11).
///
/// Searches the enabled artwork providers for the album, lists candidates, and applies the one
/// the user taps (the engine downloads the first URL that yields a sane image). "Choose image…"
/// uses a local file, and "Reset cover" drops the cached cover so the file's own art returns.
/// A `Dialog` on Medium and up; `Dialog.fullscreen` on Compact.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/library/application/cover_picker_controller.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Opens the cover picker for one album.
Future<void> showCoverPicker(
  BuildContext context, {
  required String albumKey,
  required String albumName,
  required String artistName,
}) {
  final Widget body = CoverPickerDialog(
    albumKey: albumKey,
    albumName: albumName,
    artistName: artistName,
  );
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

/// The picker's content.
class CoverPickerDialog extends ConsumerStatefulWidget {
  const CoverPickerDialog({
    required this.albumKey,
    required this.albumName,
    required this.artistName,
    super.key,
  });

  final String albumKey;
  final String albumName;
  final String artistName;

  @override
  ConsumerState<CoverPickerDialog> createState() => _CoverPickerDialogState();
}

class _CoverPickerDialogState extends ConsumerState<CoverPickerDialog> {
  late final TextEditingController _artist = TextEditingController(
    text: widget.artistName,
  );
  late final TextEditingController _album = TextEditingController(
    text: widget.albumName,
  );

  List<OnlineCoverCandidate> _candidates = const <OnlineCoverCandidate>[];
  bool _searching = false;
  bool _searched = false;
  bool _searchFailed = false;
  bool _busy = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        _search();
      }
    });
  }

  @override
  void dispose() {
    _artist.dispose();
    _album.dispose();
    super.dispose();
  }

  Future<void> _search() async {
    if (_searching) {
      return;
    }
    setState(() {
      _searching = true;
      _searched = true;
    });
    final CoverSearchResult found = await ref
        .read(coverPickerActionsProvider)
        .search(artist: _artist.text.trim(), album: _album.text.trim());
    if (!mounted) {
      return;
    }
    setState(() {
      _candidates = found.candidates;
      _searchFailed = found.failed;
      _searching = false;
    });
  }

  Future<void> _apply(Future<bool> Function() action) async {
    if (_busy) {
      return;
    }
    setState(() => _busy = true);
    final bool ok = await action();
    if (!mounted) {
      return;
    }
    setState(() => _busy = false);
    if (ok) {
      Navigator.of(context).pop();
    }
  }

  Future<void> _chooseFile() async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    String? path;
    try {
      path = await ref.read(coverPickerActionsProvider).pickImage();
    } on PickerUnavailable {
      if (!mounted) {
        return;
      }
      path = await SettingsTextEntryDialog.show(
        context,
        title: l10n.pickerTypeImagePath,
        label: l10n.pickerImagePathLabel,
        confirmLabel: l10n.commonSave,
      );
    }
    if (path == null || !mounted) {
      return;
    }
    final String chosen = path;
    await _apply(
      () => ref
          .read(coverPickerActionsProvider)
          .applyFile(widget.albumKey, chosen),
    );
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ThemeData theme = Theme.of(context);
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
                  child: Text(
                    l10n.coverPickerTitle,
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
            const SizedBox(height: 8),
            Row(
              children: <Widget>[
                Expanded(
                  flex: 2,
                  child: TextField(
                    controller: _artist,
                    decoration: InputDecoration(
                      labelText: l10n.coverPickerArtist,
                    ),
                    onSubmitted: (_) => _search(),
                  ),
                ),
                const SizedBox(width: 12),
                Expanded(
                  flex: 3,
                  child: TextField(
                    controller: _album,
                    decoration: InputDecoration(
                      labelText: l10n.coverPickerAlbum,
                    ),
                    onSubmitted: (_) => _search(),
                  ),
                ),
                const SizedBox(width: 8),
                IconButton.filledTonal(
                  icon: const Icon(AzuroseIcons.search),
                  tooltip: l10n.coverPickerSearch,
                  onPressed: _searching ? null : _search,
                ),
              ],
            ),
            const SizedBox(height: 8),
            Wrap(
              spacing: 8,
              runSpacing: 4,
              children: <Widget>[
                TextButton.icon(
                  icon: const Icon(AzuroseIcons.folderOpen),
                  label: Text(l10n.coverPickerChooseFile),
                  onPressed: _busy ? null : _chooseFile,
                ),
                TextButton.icon(
                  icon: const Icon(AzuroseIcons.close),
                  label: Text(l10n.coverPickerReset),
                  onPressed: _busy
                      ? null
                      : () => _apply(
                          () => ref
                              .read(coverPickerActionsProvider)
                              .reset(widget.albumKey),
                        ),
                ),
              ],
            ),
            if (_busy || _searching) const LinearProgressIndicator(),
            const SizedBox(height: 8),
            Flexible(
              child: _searching
                  ? Center(child: Text(l10n.coverPickerSearching))
                  : _candidates.isEmpty
                  ? Center(
                      child: Text(
                        _searchFailed
                            ? l10n.coverPickerSearchFailed
                            : _searched
                            ? l10n.coverPickerFound(0)
                            : l10n.coverPickerSearch,
                        textAlign: TextAlign.center,
                      ),
                    )
                  : ListView.builder(
                      shrinkWrap: true,
                      itemCount: _candidates.length,
                      itemBuilder: (BuildContext context, int index) {
                        final OnlineCoverCandidate candidate =
                            _candidates[index];
                        return ListTile(
                          leading: SizedBox.square(
                            dimension: 48,
                            child: candidate.thumbUrl.isEmpty
                                ? const Icon(AzuroseIcons.album)
                                : Image.network(
                                    candidate.thumbUrl,
                                    fit: BoxFit.cover,
                                    cacheWidth:
                                        (48 *
                                                MediaQuery.devicePixelRatioOf(
                                                  context,
                                                ))
                                            .round(),
                                    errorBuilder: (
                                      BuildContext context,
                                      Object error,
                                      StackTrace? stack,
                                    ) => const Icon(AzuroseIcons.album),
                                  ),
                          ),
                          title: Text(candidate.title),
                          subtitle: Text(
                            <String>[
                              if (candidate.artist.isNotEmpty) candidate.artist,
                              if (candidate.year != null) '${candidate.year}',
                              candidate.source,
                            ].join(' · '),
                          ),
                          onTap: _busy
                              ? null
                              : () => _apply(
                                  () => ref
                                      .read(coverPickerActionsProvider)
                                      .applyUrls(
                                        widget.albumKey,
                                        candidate.fullUrls,
                                      ),
                                ),
                        );
                      },
                    ),
            ),
            if (_searched && !_searching && _candidates.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Text(
                  l10n.coverPickerFound(_candidates.length),
                  style: theme.textTheme.bodySmall,
                ),
              ),
          ],
        ),
      ),
    );
  }
}
