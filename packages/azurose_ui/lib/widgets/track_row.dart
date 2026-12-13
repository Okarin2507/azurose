/// A track row, on the official `ListTile` (WP5.0, UX_SPEC §4.2 S2c and §4.3).
///
/// One row for the Tracks tab, album and playlist detail, search and the
/// queue. The app passes every label and the catalogue's menu widget, so the
/// package stays free of the app's localisations, bridge models and commands.
/// Selection is `ListTile.selected`; the playing state uses the equaliser
/// glyph and the `primary` role (UX_SPEC §4.2).
library;

import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

/// A dense track row.
class TrackRow extends StatefulWidget {
  const TrackRow({
    required this.title,
    this.subtitle,
    this.number,
    this.coverPath,
    this.coverLetter,
    this.coverSemanticLabel,
    this.playingSemanticLabel,
    this.durationLabel,
    this.isPlaying = false,
    this.isSelected = false,
    this.onTap,
    this.onPlay,
    this.onToggleSelected,
    this.onPlayNext,
    this.onAddToQueue,
    this.onToggleFavorite,
    this.menu,
    this.actions = const <Widget>[],
    this.focusNode,
    super.key,
  });

  final String title;

  /// The second line (artist, album, or both), already localised.
  final String? subtitle;

  /// The track number; when null and [coverPath] is null, a music-note glyph
  /// is shown.
  final int? number;
  final String? coverPath;
  final String? coverLetter;
  final String? coverSemanticLabel;

  /// The playing indicator's accessibility label ("Playing").
  final String? playingSemanticLabel;

  /// The duration or another trailing label, already formatted.
  final String? durationLabel;

  final bool isPlaying;
  final bool isSelected;

  /// Single click. The playing surfaces pass their play callback here.
  final VoidCallback? onTap;

  /// Enter, and the row's play affordance.
  final VoidCallback? onPlay;

  /// Space and long-press: selection in multi-select mode.
  final VoidCallback? onToggleSelected;

  /// `Ctrl+Enter` (UX_SPEC §7.1).
  final VoidCallback? onPlayNext;

  /// `Shift+Enter` (UX_SPEC §7.1).
  final VoidCallback? onAddToQueue;

  /// `Ctrl+L` (UX_SPEC §7.1).
  final VoidCallback? onToggleFavorite;

  /// The catalogue's `ActionMenuButton`; always visible so it is keyboard
  /// reachable (UX_SPEC §9: every action is in the menu).
  final Widget? menu;

  /// Row buttons such as the heart and the add-to-playlist button. They appear
  /// on hover, on focus and on the playing row (UX_SPEC §4.2).
  final List<Widget> actions;

  /// Optional external focus node, so a list can own keyboard traversal.
  final FocusNode? focusNode;

  @override
  State<TrackRow> createState() => _TrackRowState();
}

class _TrackRowState extends State<TrackRow> {
  late FocusNode _focusNode;
  bool _ownsFocusNode = false;
  bool _hovered = false;
  bool _focused = false;

  @override
  void initState() {
    super.initState();
    _attach(widget.focusNode);
  }

  @override
  void didUpdateWidget(covariant TrackRow oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.focusNode != widget.focusNode) {
      _detach();
      _attach(widget.focusNode);
    }
  }

  void _attach(FocusNode? node) {
    _ownsFocusNode = node == null;
    _focusNode = node ?? FocusNode();
    _focusNode.addListener(_onFocusChange);
  }

  void _detach() {
    _focusNode.removeListener(_onFocusChange);
    if (_ownsFocusNode) {
      _focusNode.dispose();
    }
  }

  void _onFocusChange() {
    if (mounted) {
      setState(() => _focused = _focusNode.hasFocus);
    }
  }

  @override
  void dispose() {
    _detach();
    super.dispose();
  }

  bool get _showActions =>
      _hovered || _focused || widget.isPlaying || widget.isSelected;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final List<Widget> trailing = <Widget>[
      if (widget.durationLabel != null)
        Text(widget.durationLabel!, style: text.labelMedium),
      if (_showActions) ...widget.actions,
      if (widget.menu != null) widget.menu!,
    ];
    final Widget tile = ListTile(
      focusNode: _focusNode,
      selected: widget.isSelected,
      onTap: widget.onTap,
      onLongPress: widget.onToggleSelected,
      leading: SizedBox(
        width: 40,
        height: 40,
        child: _Leading(
          number: widget.number,
          coverPath: widget.coverPath,
          coverLetter: widget.coverLetter,
          coverSemanticLabel: widget.coverSemanticLabel,
          playingSemanticLabel: widget.playingSemanticLabel,
          isPlaying: widget.isPlaying,
        ),
      ),
      title: Text(
        widget.title,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: widget.isPlaying
            ? text.bodyLarge?.copyWith(color: scheme.primary)
            : null,
      ),
      subtitle: widget.subtitle == null
          ? null
          : Text(
              widget.subtitle!,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
            ),
      trailing: trailing.isEmpty
          ? null
          : Row(mainAxisSize: MainAxisSize.min, children: trailing),
    );
    final Map<ShortcutActivator, VoidCallback> bindings =
        <ShortcutActivator, VoidCallback>{
          if (widget.onPlay != null)
            const SingleActivator(LogicalKeyboardKey.enter): widget.onPlay!,
          if (widget.onPlay != null)
            const SingleActivator(LogicalKeyboardKey.numpadEnter):
                widget.onPlay!,
          if (widget.onToggleSelected != null)
            const SingleActivator(LogicalKeyboardKey.space):
                widget.onToggleSelected!,
          if (widget.onPlayNext != null)
            const SingleActivator(LogicalKeyboardKey.enter, control: true):
                widget.onPlayNext!,
          if (widget.onAddToQueue != null)
            const SingleActivator(LogicalKeyboardKey.enter, shift: true):
                widget.onAddToQueue!,
          if (widget.onToggleFavorite != null)
            const SingleActivator(LogicalKeyboardKey.keyL, control: true):
                widget.onToggleFavorite!,
        };
    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: CallbackShortcuts(bindings: bindings, child: tile),
    );
  }
}

class _Leading extends StatelessWidget {
  const _Leading({
    required this.number,
    required this.coverPath,
    required this.coverLetter,
    required this.coverSemanticLabel,
    required this.playingSemanticLabel,
    required this.isPlaying,
  });

  final int? number;
  final String? coverPath;
  final String? coverLetter;
  final String? coverSemanticLabel;
  final String? playingSemanticLabel;
  final bool isPlaying;

  @override
  Widget build(BuildContext context) {
    if (isPlaying) {
      return Icon(AzuroseIcons.equalizer, semanticLabel: playingSemanticLabel);
    }
    if (coverPath != null) {
      return CoverImage(
        path: coverPath,
        letter: coverLetter,
        semanticLabel: coverSemanticLabel,
      );
    }
    if (number != null) {
      return Center(
        child: Text(
          '${number!}',
          textAlign: TextAlign.end,
          style: Theme.of(context).textTheme.labelMedium,
        ),
      );
    }
    return const Icon(AzuroseIcons.musicNote);
  }
}
