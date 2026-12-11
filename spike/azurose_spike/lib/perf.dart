import 'dart:io';

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import 'src/rust/api/player.dart';

// WP1.5 instrumentation. Everything is off unless `AZUROSE_PERF_LOG` is set.
//
// Log lines (one per line, appended to `$AZUROSE_PERF_LOG`):
//   first_frame <epoch_ns>                    read by tools/perf/linux-measure.sh. Marked in the
//                                             first post-frame callback: after build/layout,
//                                             before raster and before covers decode. The iced
//                                             patch (spike/tools/iced-first-frame.patch) marks the
//                                             first view() with a non-empty library, the same point.
//   ping_async n=<n> p50_us=<us> ...          the same hop through the frb worker pool
//   frames n=<n> p50=<ms> p95=<ms> p99=<ms> max=<ms> over16=<n>   build+raster per frame
//   ping n=<n> p50_us=<us> p95_us=<us>        Dart → Rust → Dart sync hop
//   seek n=<n> p50=<ms> p95=<ms> max=<ms>     command → playback restarted (bench_seek)
//
// Optional scripted checks, run after the first frame:
//   AZUROSE_SPIKE_SCROLL=1        scroll the grid top → bottom → top, recording frame timings
//   AZUROSE_SPIKE_SEEK=<file>     run bench_seek on <file> (50 seeks); AZUROSE_SPIKE_AO picks the ao
//   AZUROSE_SPIKE_PLAY=1         start album 0 (for the "playing" memory sample)
//   AZUROSE_SPIKE_EXIT=1          exit when the scripted checks are done
class Perf {
  Perf._();

  static final instance = Perf._();

  final _env = Platform.environment;
  IOSink? _log;
  final _frames = <double>[];
  bool _recording = false;

  void start() {
    final path = _env['AZUROSE_PERF_LOG'];
    if (path == null || path.isEmpty) return;
    _log = File(path).openWrite(mode: FileMode.append);
    SchedulerBinding.instance.addTimingsCallback(_onTimings);
  }

  void mark(String name) {
    final ns = DateTime.now().microsecondsSinceEpoch * 1000;
    _write('$name $ns');
  }

  void _write(String line) {
    _log?.writeln(line);
    stdout.writeln('[perf] $line');
  }

  void _onTimings(List<FrameTiming> timings) {
    if (!_recording) return;
    for (final t in timings) {
      _frames.add((t.buildDuration + t.rasterDuration).inMicroseconds / 1000);
    }
  }

  Future<void> runScriptedChecks(ScrollController scroll) async {
    if (_log == null) return;
    _pingBench();
    await _pingAsyncBench();
    if (_env['AZUROSE_SPIKE_PLAY'] == '1') {
      await playAlbum(albumIndex: 0, trackIndex: 0);
    }
    if (_env['AZUROSE_SPIKE_FAIL'] == '1') {
      for (final panic in [false, true]) {
        try {
          await failTest(panic: panic);
        } catch (e) {
          _write('fail_test panic=$panic caught=${e.runtimeType}');
        }
      }
    }
    if (_env['AZUROSE_SPIKE_SCROLL'] == '1') {
      await Future<void>.delayed(const Duration(seconds: 2));
      await _scrollBench(scroll);
    }
    final seekFile = _env['AZUROSE_SPIKE_SEEK'];
    if (seekFile != null && seekFile.isNotEmpty) {
      try {
        final ms = await benchSeek(
          path: seekFile,
          count: 50,
          ao: _env['AZUROSE_SPIKE_AO'] ?? 'pipewire,pulse,alsa',
        );
        _write(
          'seek n=${ms.length} ${_stats(ms.toList(), ['p50', 'p95', 'max'])}',
        );
      } catch (e) {
        _write('seek error=${e.toString().replaceAll('\n', ' ')}');
      }
    }
    await _log!.flush();
    if (_env['AZUROSE_SPIKE_EXIT'] == '1') exit(0);
  }

  void _pingBench() {
    final us = <double>[];
    final sw = Stopwatch()..start();
    for (var i = 0; i < 2000; i++) {
      final t0 = sw.elapsedMicroseconds;
      ping(x: BigInt.from(i));
      us.add((sw.elapsedMicroseconds - t0).toDouble());
    }
    us.sort();
    _write('ping n=${us.length} p50_us=${_pct(us, 50)} p95_us=${_pct(us, 95)}');
  }

  // seek / set_volume / set_peq are async frb calls through the worker pool, not sync calls.
  Future<void> _pingAsyncBench() async {
    final us = <double>[];
    final sw = Stopwatch()..start();
    for (var i = 0; i < 500; i++) {
      final t0 = sw.elapsedMicroseconds;
      await pingAsync(x: BigInt.from(i));
      us.add((sw.elapsedMicroseconds - t0).toDouble());
    }
    us.sort();
    _write(
      'ping_async n=${us.length} p50_us=${_pct(us, 50)} '
      'p95_us=${_pct(us, 95)} max_us=${us.last}',
    );
  }

  Future<void> _scrollBench(ScrollController scroll) async {
    _frames.clear();
    _recording = true;
    final end = scroll.position.maxScrollExtent;
    // ~1,000 covers at ~2,500 px/s: a fast but realistic fling speed.
    final ms = (end / 2.5).round();
    await scroll.animateTo(
      end,
      duration: Duration(milliseconds: ms),
      curve: Curves.linear,
    );
    await scroll.animateTo(
      0,
      duration: Duration(milliseconds: ms),
      curve: Curves.linear,
    );
    // Frame timings are delivered in batches (about once a second in release builds); wait for
    // the batch that holds the last scroll frames before closing the window.
    await Future<void>.delayed(const Duration(milliseconds: 1500));
    _recording = false;
    final over = _frames.where((f) => f > 16).length;
    _write(
      'frames n=${_frames.length} '
      '${_stats(List.of(_frames), ['p50', 'p95', 'p99', 'max'])} over16=$over',
    );
  }

  static String _stats(List<double> v, List<String> keys) {
    if (v.isEmpty) return 'empty';
    v.sort();
    return keys
        .map((k) {
          final x = k == 'max' ? v.last : _pct(v, int.parse(k.substring(1)));
          return '$k=${x.toStringAsFixed(2)}';
        })
        .join(' ');
  }

  static double _pct(List<double> sorted, int p) =>
      sorted[((sorted.length - 1) * p / 100).round()];
}
