/// WP5.16c: the app-side online model helpers (FakeBridge mock self-tests removed; real online
/// flows are covered in Rust tests and widget tests).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('lyric candidate helpers count lines and gate applying', () {
    const OnlineLyricCandidate synced = OnlineLyricCandidate(
      id: 'lrclib:1',
      title: 'Song',
      artist: 'Artist',
      album: 'Album',
      source: 'LRCLIB',
      text: '[00:01.00]one\n[00:02.00]two',
      synced: true,
      best: true,
    );
    expect(synced.lineCount, 2);
    expect(synced.canApply, isTrue);

    const OnlineLyricCandidate empty = OnlineLyricCandidate(
      id: 'lrclib:2',
      title: 'Song',
      artist: 'Artist',
      album: 'Album',
      source: 'LRCLIB',
    );
    expect(empty.lineCount, 0);
    expect(empty.canApply, isFalse);
  });
}
