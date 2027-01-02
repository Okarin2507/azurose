/// The O3 add-to-playlist picker (WP5.6, UX_SPEC §3.2 O3 and §4.11).
///
/// A `Dialog` on Medium and up, a modal bottom sheet on Compact: a search field, "New playlist…"
/// first, then every playlist as a `CheckboxListTile` with its track count. A checked row means
/// "already in this playlist"; toggling adds or removes and the subtitle reports the change.
/// The picker stays open until `Esc` or the close button.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/playlists/application/collections_controller.dart';
import 'package:azurose_ui/adaptive/window_size_class.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/adaptive_dialog.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';

import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Opens the O3 picker for [trackKeys] (one or many tracks).
Future<void> showAddToPlaylist(
  BuildContext context,
  WidgetRef ref, {
  required List<String> trackKeys,
}) async {
  final bool compact =
      WindowSizeClass.fromWidth(MediaQuery.sizeOf(context).width) ==
      WindowSizeClass.compact;
  final Widget body = AddToPlaylistPicker(
    trackKeys: trackKeys,
    autofocusSearch: !compact,
  );
  if (compact) {
    await showAzuroseBottomSheet<void>(
      context,
      maxHeightFraction: 0.8,
      builder: (BuildContext sheetContext) => body,
    );
    return;
  }
  await showDialog<void>(
    context: context,
    animationStyle: azuroseDialogAnimationStyle(context),
    builder: (BuildContext dialogContext) => Dialog(
      clipBehavior: Clip.antiAlias,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 520),
        child: body,
      ),
    ),
  );
}

/// The picker's content.
class AddToPlaylistPicker extends ConsumerStatefulWidget {
  const AddToPlaylistPicker({
    required this.trackKeys,
    this.autofocusSearch = true,
    super.key,
  });

  final List<String> trackKeys;
  final bool autofocusSearch;

  @override
  ConsumerState<AddToPlaylistPicker> createState() =>
      _AddToPlaylistPickerState();
}

class _AddToPlaylistPickerState extends ConsumerState<AddToPlaylistPicker> {
  final TextEditingController _search = TextEditingController();

  /// Playlist id → the confirmation the row shows after the last toggle.
  final Map<int, String> _feedback = <int, String>{};

  /// Optimistic checked state per playlist, applied before the engine event arrives.
  final Map<int, bool> _overrides = <int, bool>{};

  bool _busy = false;

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  Future<void> _toggle(PlaylistData playlist) async {
    if (_busy) {
      return;
    }
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool single = widget.trackKeys.length == 1;
    final bool wasAdded =
        _overrides[playlist.id] ??
        (single && playlist.trackIds.contains(widget.trackKeys.single));
    final CollectionsActions actions = ref.read(collectionsActionsProvider);
    setState(() {
      _busy = true;
      // Optimistic: the row flips before the engine answers.
      _overrides[playlist.id] = !wasAdded;
      _feedback.remove(playlist.id);
    });
    final bool ok = single
        ? await actions.toggleTracks(playlist.id, widget.trackKeys)
        : wasAdded
        ? await actions.removeTracks(playlist.id, widget.trackKeys)
        : await actions.addTracks(playlist.id, widget.trackKeys);
    if (!mounted) {
      return;
    }
    setState(() {
      _busy = false;
      if (!ok) {
        // Revert the optimistic flip; the row keeps the engine's state.
        _overrides[playlist.id] = wasAdded;
        return;
      }
      _feedback[playlist.id] = wasAdded ? l10n.commonRemoved : l10n.commonAdded;
    });
  }

  Future<void> _createPlaylist() async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String? name = await showPlaylistNameDialog(
      context,
      title: l10n.playlistCreateTitle,
      initial: '',
    );
    if (!mounted || name == null || name.trim().isEmpty) {
      return;
    }
    final CollectionsActions actions = ref.read(collectionsActionsProvider);
    final CollectionsController controller = ref.read(
      collectionsProvider.notifier,
    );
    final bool ok = await actions.createWithTracks(
      name.trim(),
      widget.trackKeys,
    );
    if (!mounted || !ok) {
      return;
    }
    await controller.refresh();
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AsyncValue<CollectionsSnapshot> collections = ref.watch(
      collectionsProvider,
    );
    final String query = _search.text.trim().toLowerCase();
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
                    l10n.addToPlaylistTitle,
                    style: Theme.of(context).textTheme.titleLarge,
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
            TextField(
              controller: _search,
              autofocus: widget.autofocusSearch,
              decoration: InputDecoration(
                prefixIcon: const Icon(AzuroseIcons.search),
                hintText: l10n.addToPlaylistSearch,
              ),
              onChanged: (_) => setState(() {}),
            ),
            const SizedBox(height: 8),
            if (_busy) const AzuroseLinearProgress(),
            Flexible(
              child: collections.when(
                loading: () => const Padding(
                  padding: EdgeInsets.all(24),
                  child: Center(child: AzuroseCircularProgress()),
                ),
                error: (Object error, StackTrace stack) => Padding(
                  padding: const EdgeInsets.all(16),
                  child: Text(l10n.commonSaveFailed),
                ),
                data: (CollectionsSnapshot data) {
                  final List<PlaylistData> playlists = data.playlists
                      .where(
                        (PlaylistData playlist) =>
                            query.isEmpty ||
                            playlist.name.toLowerCase().contains(query),
                      )
                      .toList(growable: false);
                  return ListView(
                    shrinkWrap: true,
                    children: <Widget>[
                      ListTile(
                        leading: const Icon(AzuroseIcons.add),
                        title: Text(l10n.addToPlaylistNew),
                        onTap: _createPlaylist,
                      ),
                      const Divider(),
                      if (playlists.isEmpty)
                        Padding(
                          padding: const EdgeInsets.all(16),
                          child: Text(l10n.commonNoMatches),
                        ),
                      for (final PlaylistData playlist in playlists)
                        CheckboxListTile(
                          value:
                              _overrides[playlist.id] ??
                              (widget.trackKeys.length == 1 &&
                                  playlist.trackIds.contains(
                                    widget.trackKeys.single,
                                  )),
                          title: Text(playlist.name),
                          subtitle: Semantics(
                            liveRegion: true,
                            child: Text(
                              _feedback[playlist.id] ??
                                  l10n.playlistSongs(playlist.trackIds.length),
                            ),
                          ),
                          onChanged: (_) => _toggle(playlist),
                        ),
                    ],
                  );
                },
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// One-field playlist name dialog (O7 create / rename); null on Cancel.
Future<String?> showPlaylistNameDialog(
  BuildContext context, {
  required String title,
  required String initial,
}) {
  return showDialog<String>(
    context: context,
    animationStyle: azuroseDialogAnimationStyle(context),
    builder: (BuildContext dialogContext) =>
        _PlaylistNameDialog(title: title, initial: initial),
  );
}

class _PlaylistNameDialog extends StatefulWidget {
  const _PlaylistNameDialog({required this.title, required this.initial});

  final String title;
  final String initial;

  @override
  State<_PlaylistNameDialog> createState() => _PlaylistNameDialogState();
}

class _PlaylistNameDialogState extends State<_PlaylistNameDialog> {
  late final TextEditingController _name = TextEditingController(
    text: widget.initial,
  );

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  void _submit() {
    final String name = _name.text.trim();
    if (name.isNotEmpty) {
      Navigator.of(context).pop(name);
    }
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return AlertDialog(
      title: Text(widget.title),
      content: TextField(
        controller: _name,
        autofocus: true,
        decoration: InputDecoration(labelText: l10n.playlistName),
        onSubmitted: (_) => _submit(),
      ),
      actions: <Widget>[
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: Text(l10n.commonCancel),
        ),
        TextButton(onPressed: _submit, child: Text(l10n.commonSave)),
      ],
    );
  }
}
