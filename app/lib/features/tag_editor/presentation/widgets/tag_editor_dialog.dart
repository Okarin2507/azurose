/// The O5 tag editor (WP5.6, UX_SPEC §4.11): Title, Artist, Album, Album artist, Year, Track
/// number, Disc number, cover and lyrics for one track or a whole album.
///
/// Only changed fields are written; the cover can be picked from a local file or removed, and a
/// closing dialog with unsaved edits asks "Discard your changes?" first. Save is `Tags::Save`;
/// `Tags::Saved { failed }` lists failures under the fields, never in a toast.
library;

import 'package:azurose/core/actions/confirm_dialog.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose/features/tag_editor/application/tag_editor_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The values the editor starts with; null means "leave the file's value".
final class TagEditorSeed {
  const TagEditorSeed({
    this.title,
    this.artist,
    this.album,
    this.albumArtist,
    this.year,
    this.track,
    this.disc,
  });

  final String? title;
  final String? artist;
  final String? album;
  final String? albumArtist;
  final int? year;
  final int? track;
  final int? disc;
}

/// Opens the tag editor for [paths] (one track, or every track of an album).
Future<void> showTagEditor(
  BuildContext context, {
  required List<String> paths,
  String? albumKey,
  TagEditorSeed? seed,
  int trackCount = 1,
}) {
  final Widget body = TagEditorDialog(
    paths: paths,
    albumKey: albumKey,
    seed: seed ?? const TagEditorSeed(),
    trackCount: trackCount,
  );
  if (MediaQuery.sizeOf(context).width < 600) {
    return showDialog<void>(
      context: context,
      barrierDismissible: false,
      builder: (BuildContext dialogContext) => Dialog.fullscreen(child: body),
    );
  }
  return showDialog<void>(
    context: context,
    barrierDismissible: false,
    builder: (BuildContext dialogContext) => Dialog(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 640, maxHeight: 760),
        child: body,
      ),
    ),
  );
}

/// The editor's content.
class TagEditorDialog extends ConsumerStatefulWidget {
  const TagEditorDialog({
    required this.paths,
    required this.seed,
    this.albumKey,
    this.trackCount = 1,
    super.key,
  });

  final List<String> paths;
  final String? albumKey;
  final TagEditorSeed seed;
  final int trackCount;

  @override
  ConsumerState<TagEditorDialog> createState() => _TagEditorDialogState();
}

class _TagEditorDialogState extends ConsumerState<TagEditorDialog> {
  late final Map<String, TextEditingController> _fields =
      <String, TextEditingController>{
        'title': TextEditingController(text: widget.seed.title ?? ''),
        'artist': TextEditingController(text: widget.seed.artist ?? ''),
        'album': TextEditingController(text: widget.seed.album ?? ''),
        'albumArtist': TextEditingController(
          text: widget.seed.albumArtist ?? '',
        ),
        'year': TextEditingController(text: _number(widget.seed.year)),
        'track': TextEditingController(text: _number(widget.seed.track)),
        'disc': TextEditingController(text: _number(widget.seed.disc)),
        'lyrics': TextEditingController(),
      };

  String? _coverPath;
  bool _removeCover = false;
  bool _saving = false;
  int _tagSavedSeqAtSave = 0;
  List<String> _failures = const <String>[];
  String? _numberError;

  static String _number(int? value) =>
      value == null || value <= 0 ? '' : '$value';

  @override
  void dispose() {
    for (final TextEditingController controller in _fields.values) {
      controller.dispose();
    }
    super.dispose();
  }

  bool get _dirty =>
      _coverPath != null ||
      _removeCover ||
      _fields.entries.any(
        (MapEntry<String, TextEditingController> entry) =>
            entry.value.text.trim() != _initial(entry.key).trim(),
      );

  String _initial(String field) => switch (field) {
    'title' => widget.seed.title ?? '',
    'artist' => widget.seed.artist ?? '',
    'album' => widget.seed.album ?? '',
    'albumArtist' => widget.seed.albumArtist ?? '',
    'year' => _number(widget.seed.year),
    'track' => _number(widget.seed.track),
    'disc' => _number(widget.seed.disc),
    _ => '',
  };

  Future<void> _close() async {
    if (_saving) {
      return;
    }
    if (_dirty) {
      final AppLocalizations l10n = AppLocalizations.of(context);
      final bool discard = await showConfirmDialog(
        context,
        title: l10n.tagDiscardTitle,
        body: l10n.tagDiscardBody,
        confirmLabel: l10n.commonDiscard,
        cancelLabel: l10n.tagDiscardKeep,
        destructive: true,
      );
      if (!discard || !mounted) {
        return;
      }
    }
    if (mounted) {
      Navigator.of(context).pop();
    }
  }

  int? _numberField(String field) {
    final String value = _fields[field]!.text.trim();
    if (value == _initial(field).trim()) {
      return null;
    }
    return int.tryParse(value);
  }

  Future<void> _pickCover() async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    String? path;
    try {
      path = await ref.read(tagEditorActionsProvider).pickCoverImage();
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
    setState(() {
      _coverPath = path;
      _removeCover = false;
    });
  }

  Future<void> _save() async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    for (final String field in <String>['year', 'track', 'disc']) {
      final String text = _fields[field]!.text.trim();
      if (text.isEmpty) {
        continue;
      }
      final int? parsed = int.tryParse(text);
      if (parsed == null || parsed <= 0) {
        setState(() => _numberError = l10n.tagInvalidNumber);
        return;
      }
    }
    setState(() {
      _numberError = null;
      _failures = const <String>[];
    });
    String? changed(String field) {
      final String value = _fields[field]!.text.trim();
      return value == _initial(field).trim() ? null : value;
    }

    final TagEditDraft edit = TagEditDraft(
      title: changed('title'),
      artist: changed('artist'),
      album: changed('album'),
      albumArtist: changed('albumArtist'),
      year: _numberField('year'),
      track: _numberField('track'),
      disc: _numberField('disc'),
      coverImage: _coverPath,
      removeCover: _removeCover,
      lyrics: changed('lyrics'),
    );
    if (edit.isEmpty) {
      setState(() => _failures = <String>[l10n.tagNothingChanged]);
      return;
    }
    _tagSavedSeqAtSave = ref.read(projectionProvider).tagSavedSeq;
    setState(() => _saving = true);
    final bool accepted = await ref
        .read(tagEditorActionsProvider)
        .save(paths: widget.paths, albumKey: widget.albumKey, edit: edit);
    if (!mounted) {
      return;
    }
    if (!accepted) {
      setState(() {
        _saving = false;
        _failures = <String>[l10n.commonSaveFailed];
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    ref.listen<ProjectionState>(projectionProvider, (
      ProjectionState? previous,
      ProjectionState next,
    ) {
      if (!_saving) {
        return;
      }
      final TagSaved? saved = next.tagSaved;
      if (saved == null || next.tagSavedSeq <= _tagSavedSeqAtSave) {
        return;
      }
      setState(() {
        _saving = false;
        _failures = saved.failed;
      });
      if (saved.failed.isEmpty) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted) {
            Navigator.of(context).pop();
          }
        });
      }
    });
    final String title = widget.trackCount > 1
        ? l10n.tagEditorTitleCount(widget.trackCount)
        : l10n.tagEditorTitle;
    return PopScope(
      canPop: !_saving && !_dirty,
      onPopInvokedWithResult: (bool didPop, Object? result) {
        if (!didPop) {
          _close();
        }
      },
      child: SafeArea(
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
                      title,
                      style: Theme.of(context).textTheme.titleLarge,
                    ),
                  ),
                  IconButton(
                    icon: const Icon(AzuroseIcons.close),
                    tooltip: l10n.commonClose,
                    onPressed: _saving ? null : _close,
                  ),
                ],
              ),
              Flexible(
                child: SingleChildScrollView(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: <Widget>[
                      Text(
                        l10n.tagEditorDescription,
                        style: Theme.of(context).textTheme.bodySmall,
                      ),
                      const SizedBox(height: 12),
                      _field('title', l10n.tagFieldTitle),
                      _field('artist', l10n.tagFieldArtist),
                      _field('album', l10n.tagFieldAlbum),
                      _field('albumArtist', l10n.tagFieldAlbumArtist),
                      Row(
                        children: <Widget>[
                          Expanded(
                            child: _field(
                              'year',
                              l10n.tagFieldYear,
                              keyboard: TextInputType.number,
                            ),
                          ),
                          const SizedBox(width: 12),
                          Expanded(
                            child: _field(
                              'track',
                              l10n.tagFieldTrack,
                              keyboard: TextInputType.number,
                            ),
                          ),
                          const SizedBox(width: 12),
                          Expanded(
                            child: _field(
                              'disc',
                              l10n.tagFieldDisc,
                              keyboard: TextInputType.number,
                            ),
                          ),
                        ],
                      ),
                      if (_numberError != null)
                        Text(
                          _numberError!,
                          style: TextStyle(
                            color: Theme.of(context).colorScheme.error,
                          ),
                        ),
                      const SizedBox(height: 12),
                      Text(
                        l10n.tagFieldCover,
                        style: Theme.of(context).textTheme.titleSmall,
                      ),
                      Wrap(
                        spacing: 8,
                        runSpacing: 4,
                        crossAxisAlignment: WrapCrossAlignment.center,
                        children: <Widget>[
                          TextButton.icon(
                            icon: const Icon(AzuroseIcons.folderOpen),
                            label: Text(l10n.coverPickerChooseFile),
                            onPressed: _saving ? null : _pickCover,
                          ),
                          TextButton.icon(
                            icon: const Icon(AzuroseIcons.close),
                            label: Text(l10n.actionRemoveCover),
                            onPressed: _saving
                                ? null
                                : () => setState(() {
                                    _coverPath = null;
                                    _removeCover = true;
                                  }),
                          ),
                          if (_coverPath != null)
                            ConstrainedBox(
                              constraints: const BoxConstraints(maxWidth: 280),
                              child: Text(
                                _coverPath!,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                              ),
                            ),
                        ],
                      ),
                      const SizedBox(height: 12),
                      Text(
                        l10n.tagFieldLyrics,
                        style: Theme.of(context).textTheme.titleSmall,
                      ),
                      _field('lyrics', l10n.tagFieldLyrics, lines: 3),
                      if (_failures.isNotEmpty)
                        Padding(
                          padding: const EdgeInsets.only(top: 12),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: <Widget>[
                              Text(
                                l10n.tagSaveFailed,
                                style: TextStyle(
                                  color: Theme.of(context).colorScheme.error,
                                ),
                              ),
                              for (final String line in _failures)
                                Text(
                                  line,
                                  style: Theme.of(context).textTheme.bodySmall,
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
                  TextButton(
                    onPressed: _saving ? null : _close,
                    child: Text(l10n.commonCancel),
                  ),
                  const SizedBox(width: 8),
                  FilledButton(
                    onPressed: _saving ? null : _save,
                    child: _saving
                        ? const SizedBox.square(
                            dimension: 18,
                            child: AzuroseCircularProgress(strokeWidth: 2),
                          )
                        : Text(l10n.commonSave),
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _field(
    String key,
    String label, {
    TextInputType? keyboard,
    int lines = 1,
  }) => Padding(
    padding: const EdgeInsets.only(bottom: 8),
    child: TextField(
      controller: _fields[key],
      keyboardType: keyboard,
      minLines: lines,
      maxLines: lines,
      decoration: InputDecoration(labelText: label),
      onChanged: (_) => setState(() {}),
    ),
  );
}
