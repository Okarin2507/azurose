/// Desktop multi-select state for the library lists (UX_SPEC §4.2, UX-D11).
///
/// A plain value object the section widgets own in their `State`: indices
/// into the rows currently shown, plus the anchor a Shift-range starts from.
/// The widgets forward clicks (with the Ctrl/Shift modifiers they observe)
/// and the rows' Space/long-press toggles here; this class decides the new
/// set. It never holds the whole library: only shown rows have indices.
library;

/// The selected rows of one library list, by shown index.
final class LibrarySelection {
  const LibrarySelection({this.selected = const <int>{}, this.anchor});

  /// Shown indices currently selected.
  final Set<int> selected;

  /// The last plain/clicked index a Shift range extends from.
  final int? anchor;

  bool get isEmpty => selected.isEmpty;
  bool get isNotEmpty => selected.isNotEmpty;
  int get length => selected.length;
  bool contains(int index) => selected.contains(index);

  /// Selected shown indices in shown order (selection-bar commands keep the
  /// list's order, not the click order).
  List<int> get ordered => selected.toList()..sort();

  /// A plain click: replace the selection with just this row.
  LibrarySelection selectOnly(int index) =>
      LibrarySelection(selected: <int>{index}, anchor: index);

  /// Ctrl+click or Space: toggle one row; the anchor follows it.
  LibrarySelection toggled(int index) {
    final Set<int> next = <int>{...selected};
    if (!next.remove(index)) {
      next.add(index);
    }
    return LibrarySelection(selected: next, anchor: index);
  }

  /// Shift+click: select the inclusive range from the anchor (or just this
  /// row when nothing anchored yet), keeping the anchor where it was.
  /// When [isSelectable] is supplied, non-selectable indices are skipped.
  LibrarySelection rangeTo(
    int index, {
    bool Function(int index)? isSelectable,
  }) {
    final int start = anchor ?? index;
    final int lo = start < index ? start : index;
    final int hi = start < index ? index : start;
    return LibrarySelection(
      selected: <int>{
        for (int i = lo; i <= hi; i++)
          if (isSelectable == null || isSelectable(i)) i,
      },
      anchor: start,
    );
  }

  /// Ctrl+A: every shown row (or every selectable shown row when [isSelectable]
  /// is supplied).
  LibrarySelection selectAll(
    int shownCount, {
    bool Function(int index)? isSelectable,
  }) => LibrarySelection(
    selected: <int>{
      for (int i = 0; i < shownCount; i++)
        if (isSelectable == null || isSelectable(i)) i,
    },
    anchor: anchor,
  );

  /// Esc or the selection bar's close button.
  LibrarySelection cleared() => const LibrarySelection();

  /// Drops indices past the end of a shrunk list (a filter change).
  LibrarySelection clamped(int shownCount) {
    if (selected.every((int i) => i < shownCount)) {
      return this;
    }
    return LibrarySelection(
      selected: <int>{
        for (final int i in selected)
          if (i < shownCount) i,
      },
      anchor: anchor != null && anchor! < shownCount ? anchor : null,
    );
  }
}
