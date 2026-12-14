/// The Library tab request shared by the tabs, the shell and the keyboard
/// map (UX_SPEC §9.2, WP5.9).
///
/// The tab bar owns local UI state and the URL only seeds it, so a plain
/// navigation to the same location cannot switch tabs. [serial] makes every
/// request an edge: pressing `Alt+1` while Albums is already selected still
/// reaches [LibraryLayout] after a local tap moved to Tracks.
library;

import 'package:flutter_riverpod/flutter_riverpod.dart';

/// One tab request: the target [index] and a monotonically growing [serial].
final class LibraryTabRequest {
  const LibraryTabRequest({required this.index, required this.serial});

  /// 0 = Albums, 1 = Artists, 2 = Tracks.
  final int index;

  /// Increases on every request, even for the same index.
  final int serial;
}

/// Requests a Library tab switch.
final class LibraryTabController extends Notifier<LibraryTabRequest> {
  int _serial = 0;

  @override
  LibraryTabRequest build() => const LibraryTabRequest(index: 0, serial: 0);

  void select(int index) {
    if (index < 0 || index > 2) {
      return;
    }
    _serial++;
    state = LibraryTabRequest(index: index, serial: _serial);
  }
}

/// The current Library tab request.
final NotifierProvider<LibraryTabController, LibraryTabRequest>
libraryTabProvider = NotifierProvider<LibraryTabController, LibraryTabRequest>(
  LibraryTabController.new,
  name: 'libraryTab',
);
