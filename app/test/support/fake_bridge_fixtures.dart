part of 'fake_bridge.dart';

/// The canned flat profile the fake serves (0 dB, five zero-gain bands).
const PeqProfile fakeFlatProfile = PeqProfile(
  name: 'FLAT',
  preamp: 0,
  autoPreamp: true,
  effectivePreamp: 0,
  bands: <PeqBand>[
    PeqBand(
      enabled: true,
      filterType: PeqFilterType.lsq,
      freq: 105,
      gain: 0,
      q: 0.71,
    ),
    PeqBand(
      enabled: true,
      filterType: PeqFilterType.pk,
      freq: 1000,
      gain: 0,
      q: 1.41,
    ),
    PeqBand(
      enabled: true,
      filterType: PeqFilterType.hsq,
      freq: 10000,
      gain: 0,
      q: 0.71,
    ),
  ],
);

/// The canned non-flat preset the fake serves, with a visible bump at 1 kHz.
const PeqProfile fakePresetProfile = PeqProfile(
  name: 'HARMAN',
  preamp: -5.5,
  autoPreamp: true,
  effectivePreamp: -5.5,
  bands: <PeqBand>[
    PeqBand(
      enabled: true,
      filterType: PeqFilterType.lsq,
      freq: 105,
      gain: 5.5,
      q: 0.71,
    ),
    PeqBand(
      enabled: true,
      filterType: PeqFilterType.pk,
      freq: 1000,
      gain: 3,
      q: 1.41,
    ),
    PeqBand(
      enabled: true,
      filterType: PeqFilterType.hsq,
      freq: 10000,
      gain: -1,
      q: 0.71,
    ),
  ],
);

/// The profile [FakeBridge.importPeqFile] pretends an APO file contained.
const PeqProfile fakeImportedProfile = PeqProfile(
  name: 'Imported',
  preamp: -3,
  autoPreamp: false,
  effectivePreamp: -3,
  bands: <PeqBand>[
    PeqBand(
      enabled: true,
      filterType: PeqFilterType.pk,
      freq: 250,
      gain: 4,
      q: 1.2,
    ),
  ],
);

/// The fake's auto-preamp computation, mirroring the core rule: headroom under the peak
/// of the summed (preamp-excluded) curve, rounded down to the next 0.1 dB.
double fakeEffectivePreamp(PeqProfile profile) {
  if (!profile.autoPreamp) {
    return math.max(-24.0, math.min(12.0, profile.preamp));
  }
  // The core probes band centers and a 400-point sweep; the fake's own curve peak over
  // its sampled points is the same quantity at fake fidelity.
  double peak = 0;
  for (final PeqCurvePoint point in fakePeqCurve(profile, points: 400)) {
    peak = math.max(peak, point.db);
  }
  if (peak <= 0.05) {
    return 0;
  }
  final double db = -((peak * 10).ceil() / 10);
  return math.max(-24.0, math.min(0.0, db));
}

/// A deterministic stand-in for the Rust response curve: log-spaced points, each enabled
/// peaking/shelf band a Gaussian bump in log-frequency (preamp excluded, like Rust).
List<PeqCurvePoint> fakePeqCurve(
  PeqProfile profile, {
  int points = 160,
  double minHz = 20,
  double maxHz = 20000,
}) {
  final double lo = math.log(minHz);
  final double hi = math.log(maxHz);
  return List<PeqCurvePoint>.generate(points, (int i) {
    final double t = points <= 1 ? 0 : i / (points - 1);
    final double freq = math.exp(lo + (hi - lo) * t);
    double db = 0;
    for (final PeqBand band in profile.bands) {
      if (!band.enabled || !band.filterType.usesGain) {
        continue;
      }
      final double sigma = math.log(2) / (2 * band.q);
      final double d = math.log(freq) - math.log(band.freq);
      db += band.gain * math.exp(-(d * d) / (2 * sigma * sigma));
    }
    return PeqCurvePoint(freqHz: freq, db: db);
  }, growable: false);
}

/// A snapshot with neutral values; override what a test cares about.
///
/// [libraryFolderCount] defaults to 1 (an upgraded install with folders), so
/// the onboarding gate stays out of tests that are not about first run; the
/// WP5.13 tests pass 0 explicitly for the fresh-install state.
AppSnapshot testSnapshot({
  int seq = 1,
  Track? current,
  bool playing = false,
  double positionS = 0,
  double durationS = 0,
  int libraryGeneration = 1,
  int albumCount = 0,
  int libraryFolderCount = 1,
  int libraryTrackCount = 0,
  bool restoredFromBackup = false,
  QueueState? queue,
  AudioState? audio,
  PlatformState platform = const PlatformState.empty(),
  bool ytmCompiled = false,
  YtmAuthState ytmAuth = YtmAuthState.signedOut,
  String? ytmResolving,
  YtmVideoInfo ytmVideo = YtmVideoInfo.none,
}) => AppSnapshot(
  seq: seq,
  playback: PlaybackState(
    current: current,
    playing: playing,
    positionS: positionS,
    durationS: durationS,
    buffering: false,
  ),
  queue:
      queue ??
      const QueueState(
        revision: 0,
        playNextLen: 0,
        sourceLen: 0,
        playNextPos: 0,
        shuffle: false,
        repeat: RepeatMode.off,
        canNext: false,
        canPrevious: false,
      ),
  audio:
      audio ??
      const AudioState(
        volume: 1,
        muted: false,
        isDirect: false,
        bitPerfectKind: BitPerfect.inactive,
      ),
  libraryMeta: LibraryMeta(
    generation: libraryGeneration,
    albumCount: albumCount,
    trackCount: libraryTrackCount,
    restoredFromBackup: restoredFromBackup,
    folderCount: libraryFolderCount,
  ),
  settingsGeneration: 0,
  collectionsGeneration: 0,
  statsGeneration: 0,
  platform: platform,
  ytmCompiled: ytmCompiled,
  ytmAuth: ytmAuth,
  ytmResolving: ytmResolving,
  ytmVideo: ytmVideo,
);
