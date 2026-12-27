/// WP5.16b: the app-side library query model helpers (FakeBridge mock self-tests removed; real
/// query semantics are covered in Rust engine/bridge tests).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('track scopes carry the one key or id their kind needs', () {
    expect(const TrackScope.all().kind, TrackScopeKind.all);
    expect(const TrackScope.all().key, isNull);
    expect(const TrackScope.album('a\u001Fb').key, 'a\u001Fb');
    expect(const TrackScope.artist('ado').key, 'ado');
    expect(const TrackScope.playlist(7).id, 7);
    expect(const TrackScope.liked().kind, TrackScopeKind.liked);
    expect(const TrackScope.smartPlaylist(11).id, 11);
    expect(
      const TrackScope.albums(sort: LibrarySort.yearDesc).sort,
      LibrarySort.yearDesc,
    );
    expect(const TrackScope.albumKeys(<String>['a', 'b']).keys, <String>[
      'a',
      'b',
    ]);
    expect(const AlbumFilter().hasChips, isFalse);
    expect(const AlbumFilter(hiRes: true).hasChips, isTrue);
    expect(const TrackFilter().hasChips, isFalse);
    expect(const TrackFilter(dsd: true).hasChips, isTrue);
  });
}
