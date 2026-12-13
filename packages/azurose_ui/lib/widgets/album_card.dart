/// The album card, on the official `Card` (WP5.0, UX_SPEC §4.2 S2a).
///
/// The card is app-agnostic: every label is passed in, so the package never
/// imports the app's localisations or bridge models. It draws only official
/// Material widgets and theme roles; the hover and focus state layers are the
/// ones `Card`/`InkWell` already provide, and there is no custom restyling.
library;

import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

/// A filled album card: cover, title, subtitle line and a hover play button.
class AlbumCard extends StatefulWidget {
  const AlbumCard({
    required this.title,
    this.subtitle,
    this.quality,
    this.coverPath,
    this.letter,
    this.playTooltip,
    this.coverSemanticLabel,
    this.onOpen,
    this.onPlay,
    this.onSecondaryTap,
    this.menu,
    this.selected = false,
    this.selectionMode = false,
    this.onSelectionChanged,
    this.focusNode,
    super.key,
  });

  /// The album name, one line.
  final String title;

  /// The artist and year line, already localised by the app ("Artist · 2024").
  final String? subtitle;

  /// The engine's quality string, shown verbatim as a data label.
  final String? quality;

  /// The cover thumb path, or null for a letter tile.
  final String? coverPath;

  /// The fallback letter (the album name's first letter).
  final String? letter;

  /// The play button's tooltip; required when [onPlay] is set.
  final String? playTooltip;

  /// The cover's accessibility label.
  final String? coverSemanticLabel;

  /// Card click: open the album's page.
  final VoidCallback? onOpen;

  /// The cover's play button; null hides it.
  final VoidCallback? onPlay;

  /// Right-click: the app opens the album catalogue menu.
  final VoidCallback? onSecondaryTap;

  /// An optional catalogue menu button, drawn over the cover.
  final Widget? menu;

  final bool selected;
  final bool selectionMode;
  final ValueChanged<bool>? onSelectionChanged;

  /// Optional external focus node for grids and tests.
  final FocusNode? focusNode;

  @override
  State<AlbumCard> createState() => _AlbumCardState();
}

class _AlbumCardState extends State<AlbumCard> {
  bool _hovered = false;
  bool _focused = false;

  bool get _showActions => _hovered || _focused || widget.selected;

  @override
  Widget build(BuildContext context) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool selection = widget.selectionMode || widget.selected;
    final Widget card = Card.filled(
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        focusNode: widget.focusNode,
        onTap: widget.onOpen,
        onSecondaryTap: widget.onSecondaryTap,
        onHover: (bool value) => setState(() => _hovered = value),
        onFocusChange: (bool value) => setState(() => _focused = value),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Expanded(
              child: Stack(
                fit: StackFit.expand,
                children: <Widget>[
                  CoverImage(
                    path: widget.coverPath,
                    letter: widget.letter ?? widget.title,
                    semanticLabel: widget.coverSemanticLabel,
                  ),
                  if (widget.onPlay != null)
                    Positioned(
                      right: 8,
                      bottom: 8,
                      child: Visibility(
                        visible: _showActions,
                        maintainSize: true,
                        maintainAnimation: true,
                        maintainState: true,
                        child: IconButton.filled(
                          icon: const Icon(AzuroseIcons.playArrow),
                          tooltip: widget.playTooltip,
                          onPressed: widget.onPlay,
                        ),
                      ),
                    ),
                  if (widget.menu != null)
                    Positioned(
                      right: 4,
                      top: 4,
                      child: Visibility(
                        visible: _showActions,
                        maintainSize: true,
                        maintainAnimation: true,
                        maintainState: true,
                        child: widget.menu!,
                      ),
                    ),
                  if (selection)
                    Positioned(
                      left: 4,
                      top: 4,
                      child: Checkbox(
                        value: widget.selected,
                        onChanged: widget.onSelectionChanged == null
                            ? null
                            : (bool? _) =>
                                  widget.onSelectionChanged!(!widget.selected),
                      ),
                    ),
                ],
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 8, 12, 12),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  Text(
                    widget.title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.titleSmall,
                  ),
                  if (widget.subtitle != null)
                    Text(
                      widget.subtitle!,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: text.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                  if (widget.quality != null)
                    Text(
                      widget.quality!,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: text.labelSmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
    return CallbackShortcuts(
      bindings: <ShortcutActivator, VoidCallback>{
        // UX_SPEC §9.3: Enter plays, Alt+Enter opens the detail page.
        const SingleActivator(LogicalKeyboardKey.enter):
            widget.onPlay ?? widget.onOpen ?? () {},
        const SingleActivator(LogicalKeyboardKey.numpadEnter):
            widget.onPlay ?? widget.onOpen ?? () {},
        const SingleActivator(LogicalKeyboardKey.enter, alt: true):
            widget.onOpen ?? () {},
        const SingleActivator(LogicalKeyboardKey.numpadEnter, alt: true):
            widget.onOpen ?? () {},
        if (widget.onSelectionChanged != null)
          const SingleActivator(LogicalKeyboardKey.space): () =>
              widget.onSelectionChanged!(!widget.selected),
      },
      child: MouseRegion(
        onEnter: (_) => setState(() => _hovered = true),
        onExit: (_) => setState(() => _hovered = false),
        child: card,
      ),
    );
  }
}
