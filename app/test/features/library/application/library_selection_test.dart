/// The library multi-select logic (UX-D11): plain, Ctrl toggle, Shift range.
library;

import 'package:azurose/features/library/application/library_selection_controller.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('a plain click replaces the selection and anchors it', () {
    const LibrarySelection empty = LibrarySelection();
    expect(empty.selectOnly(2).selected, <int>{2});
    expect(empty.selectOnly(2).anchor, 2);
    expect(
      const LibrarySelection(selected: <int>{1, 2}).selectOnly(0).selected,
      <int>{0},
    );
  });

  test('Ctrl+click toggles one row and moves the anchor', () {
    LibrarySelection selection = const LibrarySelection().selectOnly(1);
    selection = selection.toggled(3);
    expect(selection.selected, <int>{1, 3});
    expect(selection.anchor, 3);
    selection = selection.toggled(1);
    expect(selection.selected, <int>{3});
  });

  test('Shift+click selects the range from the anchor, either direction', () {
    LibrarySelection selection = const LibrarySelection().selectOnly(2);
    selection = selection.rangeTo(4);
    expect(selection.selected, <int>{2, 3, 4});
    expect(selection.anchor, 2, reason: 'the anchor stays for the next range');
    selection = selection.rangeTo(0);
    expect(selection.selected, <int>{0, 1, 2});
  });

  test('Shift+click without an anchor selects just that row', () {
    expect(const LibrarySelection().rangeTo(5).selected, <int>{5});
  });

  test('select all, clear, and clamp after the list shrinks', () {
    final LibrarySelection all = const LibrarySelection().selectAll(4);
    expect(all.ordered, <int>[0, 1, 2, 3]);
    expect(all.cleared().isEmpty, isTrue);
    final LibrarySelection clamped = all.clamped(2);
    expect(clamped.selected, <int>{0, 1});
    expect(all.clamped(9), same(all), reason: 'no shrink, no new value');
  });
}
