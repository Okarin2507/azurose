/// Drop-target resolution unit tests (WP5.4 review finding 1).
///
/// Pure gap arithmetic: `onReorderItem`'s adjusted indices in, engine
/// `MoveInQueue` target ref out — covering the five cross-section
/// scenarios the reviewer enumerated plus within-section moves, appends
/// and show-more boundaries.
@TestOn('vm')
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/player/application/queue_controller.dart';
import 'package:azurose/features/player/presentation/widgets/queue/queue_drop_target.dart';
import 'package:azurose/features/player/presentation/widgets/queue/queue_flat_entries.dart';
import 'package:flutter_test/flutter_test.dart';

Track _track(String key) => Track(
  key: key,
  title: key,
  artist: 'Artist',
  album: 'Album',
  durationS: 180,
);

QueueItem _item(QueueSection section, int index) => QueueItem(
  ref: QueueRef(section: section, index: index),
  track: _track('t$index-${section.name}'),
);

/// Source track 2 of 4 playing; two user tracks upcoming.
/// Entries: [NP, PNHeader, PN0, PN1, SrcHeader, S2, S3] (indices 0..6).
({QueueState queue, QueuePaneState pane, List<QueueFlatEntry> entries})
_fixtureA() {
  const QueueState queue = QueueState(
    revision: 1,
    playNextLen: 2,
    sourceLen: 4,
    playNextPos: 0,
    shuffle: false,
    repeat: RepeatMode.off,
    canNext: true,
    canPrevious: true,
    sourceTitle: 'Afterglow',
    sourceCursor: 1,
    upcomingSourceStart: 2,
    currentRef: QueueRef(section: QueueSection.source, index: 1),
  );
  const QueuePaneState pane = QueuePaneState(
    playNextItems: <QueueItem>[
      QueueItem(
        ref: QueueRef(section: QueueSection.playNext, index: 0),
        track: demonstrateTrack,
      ),
      QueueItem(
        ref: QueueRef(section: QueueSection.playNext, index: 1),
        track: demonstrateTrack,
      ),
    ],
    sourceItems: <QueueItem>[
      QueueItem(
        ref: QueueRef(section: QueueSection.source, index: 2),
        track: demonstrateTrack,
      ),
      QueueItem(
        ref: QueueRef(section: QueueSection.source, index: 3),
        track: demonstrateTrack,
      ),
    ],
    playNextStart: 0,
    sourceStart: 2,
    playNextTotal: 2,
    sourceTotal: 2,
    revision: 1,
  );
  return (
    queue: queue,
    pane: pane,
    entries: buildQueueFlatEntries(queue, _track('playing'), pane),
  );
}

const Track demonstrateTrack = Track(
  key: '/music/t.flac',
  title: 'T',
  artist: 'Artist',
  album: 'Album',
  durationS: 180,
);

void main() {
  QueueRef? resolve(
    ({QueueState queue, QueuePaneState pane, List<QueueFlatEntry> entries}) f,
    int oldIndex,
    int newIndex,
  ) => resolveQueueDropTarget(f.entries, oldIndex, newIndex, f.queue, f.pane);

  test('scenario 1: Play next past Source(2) lands after it, append works', () {
    final f = _fixtureA();
    expect(f.entries[2].item!.ref.section, QueueSection.playNext);
    // Gap between Source(2) and Source(3): adjusted newIndex 5.
    expect(
      resolve(f, 2, 5),
      const QueueRef(section: QueueSection.source, index: 3),
    );
    // Gap at the very bottom appends at sourceLen.
    expect(
      resolve(f, 2, 6),
      const QueueRef(section: QueueSection.source, index: 4),
    );
  });

  test(
    'scenario 2: Now playing down past PlayNext(0) and onto SourceHeader',
    () {
      final f = _fixtureA();
      // Gap between PlayNext(0) and PlayNext(1): adjusted newIndex 2.
      expect(
        resolve(f, 0, 2),
        const QueueRef(section: QueueSection.playNext, index: 1),
      );
      // Gap above SourceHeader (after PlayNext(1)): appends to Play next,
      // it does not become a source move to cursor + 1.
      expect(
        resolve(f, 0, 3),
        const QueueRef(section: QueueSection.playNext, index: 2),
      );
    },
  );

  test('scenario 3: Source upward into the gap above SourceHeader', () {
    final f = _fixtureA();
    // Source(3) (flat 6) to the gap after PlayNext(1): adjusted 4.
    expect(
      resolve(f, 6, 4),
      const QueueRef(section: QueueSection.playNext, index: 2),
    );
  });

  test('scenario 4: Play next upward onto Now playing stays in Play next', () {
    final f = _fixtureA();
    // PlayNext(1) (flat 3) to the very top: adjusted 0. It must resolve
    // to the first Play next index, not eject into the source section.
    expect(
      resolve(f, 3, 0),
      const QueueRef(section: QueueSection.playNext, index: 0),
    );
  });

  test('within-section moves keep final-index semantics', () {
    final f = _fixtureA();
    // PlayNext(0) down past PlayNext(1): final index 1.
    expect(
      resolve(f, 2, 3),
      const QueueRef(section: QueueSection.playNext, index: 1),
    );
    // Source(3) up before Source(2): final index 2.
    expect(
      resolve(f, 6, 5),
      const QueueRef(section: QueueSection.source, index: 2),
    );
    // Now playing Source(1) dropped back below SourceHeader is a no-op
    // at its own ref (the widget suppresses the call).
    expect(
      resolve(f, 0, 4),
      const QueueRef(section: QueueSection.source, index: 1),
    );
  });

  test('scenario 5: show-more boundaries append at section length', () {
    // Play next has 5 upcoming but only 2 loaded: entries gain a
    // show-more entry after PlayNext(1).
    const QueueState queue = QueueState(
      revision: 1,
      playNextLen: 5,
      sourceLen: 4,
      playNextPos: 0,
      shuffle: false,
      repeat: RepeatMode.off,
      canNext: true,
      canPrevious: true,
      sourceTitle: 'Afterglow',
      sourceCursor: 1,
      upcomingSourceStart: 2,
      currentRef: QueueRef(section: QueueSection.source, index: 1),
    );
    final QueuePaneState pane = QueuePaneState(
      playNextItems: <QueueItem>[
        _item(QueueSection.playNext, 0),
        _item(QueueSection.playNext, 1),
      ],
      sourceItems: <QueueItem>[
        _item(QueueSection.source, 2),
        _item(QueueSection.source, 3),
      ],
      playNextStart: 0,
      sourceStart: 2,
      playNextTotal: 5,
      sourceTotal: 2,
      revision: 1,
    );
    final List<QueueFlatEntry> entries = buildQueueFlatEntries(
      queue,
      _track('playing'),
      pane,
    );
    // [NP, PNH, PN0, PN1, ShowMorePN, SrcH, S2, S3]
    expect(entries[4].kind, QueueEntryKind.showMore);
    // Source(2) (flat 6) up past the show-more entry: gap between it and
    // SourceHeader -> PlayNext(5) == playNextLen (append, cross-section).
    expect(
      resolveQueueDropTarget(entries, 6, 5, queue, pane),
      const QueueRef(section: QueueSection.playNext, index: 5),
    );
    // PlayNext(0) (flat 2) down past its own show-more entry: same-section
    // downward appends at the final index playNextLen - 1.
    expect(
      resolveQueueDropTarget(entries, 2, 4, queue, pane),
      const QueueRef(section: QueueSection.playNext, index: 4),
    );
  });
}
