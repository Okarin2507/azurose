/// The item catalogues' shared vocabulary (WP5.0, UX_SPEC §7).
///
/// One entry is defined once, with its ARB label key, icon, section and shortcut,
/// so every surface (row menu, selection bar, overflow, `?` sheet) draws the same
/// order. `gap` marks an entry the engine or bridge cannot serve yet: it stays in
/// the catalogue but the presenter hides it until the gap closes (UX_SPEC §15).
library;

import 'package:flutter/widgets.dart';

/// The menu sections of UX_SPEC §7.0, in drawing order.
enum CatalogueGroup { play, library, navigate, danger }

/// One catalogue entry's definition, without behaviour.
final class CatalogueAction {
  const CatalogueAction({
    required this.id,
    required this.labelKey,
    required this.icon,
    required this.group,
    this.shortcut,
    this.gap,
  });

  /// Stable id, also used by the shortcuts sheet and the tests.
  final String id;

  /// The ARB key of the label (`actionPlayNext`, `playerShuffle`, …).
  final String labelKey;

  final IconData icon;
  final CatalogueGroup group;

  /// The shortcut hint shown beside the label ("Ctrl+Enter", "Delete"); the
  /// shortcut itself is implemented by the row or the global shortcut map.
  final String? shortcut;

  /// A `GAP-…` id or the missing bridge call, when the entry has no support yet.
  /// A non-null value hides the entry today (UX_SPEC §15 fallback).
  final String? gap;
}
