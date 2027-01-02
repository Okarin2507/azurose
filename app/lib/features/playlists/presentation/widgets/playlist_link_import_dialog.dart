/// The Spotify / YouTube Music link import dialog (GAP-B4, UX_SPEC §4.4 header menu).
///
/// One public playlist URL and an optional name: the bridge previews the link, matches its tracks
/// against the library and creates the playlist. Missing or private links, empty matches and
/// create failures stay in the dialog with a reason; success closes it and the page posts the
/// confirmation snackbar.
library;

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/playlists/application/playlist_import_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/adaptive_dialog.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Opens the link import dialog; returns the created playlist name, or null when cancelled.
Future<String?> showPlaylistLinkImportDialog(BuildContext context) =>
    showDialog<String>(
      context: context,
      animationStyle: azuroseDialogAnimationStyle(context),
      builder: (BuildContext dialogContext) => const PlaylistLinkImportDialog(),
    );

/// The dialog's content.
class PlaylistLinkImportDialog extends ConsumerStatefulWidget {
  const PlaylistLinkImportDialog({super.key});

  @override
  ConsumerState<PlaylistLinkImportDialog> createState() =>
      _PlaylistLinkImportDialogState();
}

class _PlaylistLinkImportDialogState
    extends ConsumerState<PlaylistLinkImportDialog> {
  final TextEditingController _url = TextEditingController();
  final TextEditingController _name = TextEditingController();
  String? _error;
  bool _busy = false;

  @override
  void dispose() {
    _url.dispose();
    _name.dispose();
    super.dispose();
  }

  Future<void> _import() async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String url = _url.text.trim();
    if (url.isEmpty) {
      setState(() => _error = l10n.playlistLinkUrlRequired);
      return;
    }
    setState(() {
      _busy = true;
      _error = null;
    });
    final PlaylistImportActions actions = ref.read(
      playlistImportActionsProvider,
    );
    try {
      final RemotePlaylistPreview preview = await actions.previewLink(url);
      if (!mounted) {
        return;
      }
      if (preview.matched.isEmpty) {
        setState(() {
          _busy = false;
          _error = l10n.playlistLinkImportEmpty;
        });
        ref
            .read(actionSnackBarProvider)
            .show(
              SnackMessage(text: l10n.playlistLinkImportEmpty, isError: true),
            );
        return;
      }
      final String name = _name.text.trim().isEmpty
          ? (preview.name.trim().isEmpty
                ? l10n.playlistLinkDefaultName
                : preview.name.trim())
          : _name.text.trim();
      final bool created = await actions.createFromLink(
        name: name,
        trackIds: preview.matched
            .map((MatchedRemoteTrack track) => track.localTrackId)
            .toList(growable: false),
      );
      if (!mounted) {
        return;
      }
      setState(() => _busy = false);
      if (!created) {
        setState(() => _error = l10n.playlistLinkImportFailed);
        return;
      }
      Navigator.of(context).pop(name);
    } on Object catch (error) {
      debugPrint('PlaylistLinkImportDialog failed: $error');
      if (!mounted) {
        return;
      }
      setState(() {
        _busy = false;
        _error = l10n.playlistLinkImportFailed;
      });
      ref
          .read(actionSnackBarProvider)
          .show(
            SnackMessage(text: l10n.playlistLinkImportFailed, isError: true),
          );
    }
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return AlertDialog(
      icon: const Icon(AzuroseIcons.playlistPlay),
      title: Text(l10n.playlistLinkImportTitle),
      content: SizedBox(
        width: 420,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Text(l10n.playlistLinkImportBody),
            const SizedBox(height: 16),
            TextField(
              controller: _url,
              autofocus: true,
              enabled: !_busy,
              keyboardType: TextInputType.url,
              decoration: InputDecoration(
                labelText: l10n.playlistLinkUrlLabel,
                hintText: 'https://open.spotify.com/playlist/…',
                errorText: _error,
              ),
              onSubmitted: (_) => _import(),
            ),
            const SizedBox(height: 12),
            TextField(
              controller: _name,
              enabled: !_busy,
              decoration: InputDecoration(
                labelText: l10n.playlistName,
                helperText: l10n.playlistLinkNameHelper,
              ),
            ),
            if (_busy) ...<Widget>[
              const SizedBox(height: 16),
              const AzuroseLinearProgress(),
              const SizedBox(height: 8),
              Text(l10n.playlistLinkImporting),
            ],
          ],
        ),
      ),
      actions: <Widget>[
        TextButton(
          onPressed: _busy ? null : () => Navigator.of(context).pop(),
          child: Text(l10n.commonCancel),
        ),
        FilledButton(
          onPressed: _busy ? null : _import,
          child: Text(l10n.playlistLinkImportAction),
        ),
      ],
    );
  }
}
