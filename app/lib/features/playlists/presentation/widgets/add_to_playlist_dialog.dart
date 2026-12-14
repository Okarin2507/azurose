/// The O3 add-to-playlist picker (WP5.6, UX_SPEC §3.2 O3 and §4.11).
///
/// A `Dialog` on Medium and up, a modal bottom sheet on Compact: a search field, "New playlist…"
/// first, then every playlist as a `CheckboxListTile` with its track count. A checked row means
/// "already in this playlist"; toggling adds or removes and the subtitle reports the change.
/// The picker stays open until `Esc` or the close button.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/playlists/application/collections_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';

import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Opens the O3 picker for [trackKeys] (one or many tracks).
Future<void> showAddToPlaylist(
  BuildContext context,
  WidgetRef ref, {
  required List<String> trackKeys,
}) async {
  final bool compact = MediaQuery.sizeOf(context).width < 600;
  final Widget body = AddToPlaylistPicker(trackKeys: trackKeys);
  if (compact) {
    await showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      builder: (BuildContext sheetContext) => ConstrainedBox(
        constraints: BoxConstraints(
          maxHeight: MediaQuery.sizeOf(sheetContext).height * 0.8,
        ),
        child: body,
      ),
    );
    return;
  }
  await showDialog<void>(
    context: context,
    builder: (BuildContext dialogContext) => Dialog(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 520),
        child: body,
      ),
    ),
  );
}

/// The picker's content.
class AddToPlaylistPicker extends ConsumerStatefulWidget {
  const AddToPlaylistPicker({required this.trackKeys, super.key});

  final List<String> trackKeys;

  @override
  ConsumerState<AddToPlaylistPicker> createState() =>
      _AddToPlaylistPickerState();
}

class _AddToPlaylistPickerState extends ConsumerState<AddToPlaylistPicker> {
  final TextEditingController _search = TextEditingController();

  /// Playlist id → the confirmation the row shows after the last toggle.
  final Map<int, String> _feedback = <int, String>{};

  /// Playlists that received tracks in this session (checked even before the event lands).
  final Set<int> _added = <int>{};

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
    setState(() => _busy = true);
    final AppLocalizations l10n = AppLocalizations.of(context);
    final Bridge bridge = ref.read(bridgeProvider);
    final bool single = widget.trackKeys.length == 1;
    final bool wasAdded =
        _added.contains(playlist.id) ||
        (single && playlist.trackIds.contains(widget.trackKeys.single));
    try {
      if (single) {
        await bridge.togglePlaylistTracks(playlist.id, widget.trackKeys);
      } else if (wasAdded) {
        for (final String key in widget.trackKeys) {
          await bridge.removeTrackFromPlaylist(playlist.id, key);
        }
      } else {
        await bridge.addTracksToPlaylist(playlist.id, widget.trackKeys);
      }
      if (!mounted) {
        return;
      }
      setState(() {
        if (wasAdded) {
          _added.remove(playlist.id);
          _feedback[playlist.id] = l10n.commonRemoved;
        } else {
          _added.add(playlist.id);
          _feedback[playlist.id] = l10n.commonAdded;
        }
      });
    } on Object {
      // The engine refuses silently in the UI; the row keeps its prior state.
    } finally {
      if (mounted) {
        setState(() => _busy = false);
      }
    }
  }

  Future<void> _createPlaylist() async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String? name = await showPlaylistNameDialog(
      context,
      title: l10n.playlistCreateTitle,
      initial: '',
    );
    if (name == null || name.trim().isEmpty) {
      return;
    }
    try {
      await ref
          .read(bridgeProvider)
          .createPlaylistWithTracks(
            name: name.trim(),
            trackIds: widget.trackKeys,
          );
    } on Object {
      return;
    }
    ref.read(collectionsProvider.notifier).refresh().ignore();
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
              autofocus: true,
              decoration: InputDecoration(
                prefixIcon: const Icon(AzuroseIcons.search),
                hintText: l10n.addToPlaylistSearch,
              ),
              onChanged: (_) => setState(() {}),
            ),
            const SizedBox(height: 8),
            if (_busy) const LinearProgressIndicator(),
            Flexible(
              child: collections.when(
                loading: () => const Padding(
                  padding: EdgeInsets.all(24),
                  child: Center(child: CircularProgressIndicator()),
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
                              _added.contains(playlist.id) ||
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
