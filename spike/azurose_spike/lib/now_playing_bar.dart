import 'dart:async';
import 'dart:io';

import 'package:flutter/physics.dart';
import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import 'src/rust/api/player.dart';
import 'window_chrome.dart';

/// Projection of the Rust player state. Position ticks arrive every 250 ms and are
/// interpolated per frame by a ticker that only runs while playing (§7.3 rule 4).
class PlayerModel {
  final track = ValueNotifier<PlayerEvent_Track?>(null);
  final paused = ValueNotifier<bool>(true);
  final duration = ValueNotifier<double>(0);
  final position = ValueNotifier<double>(0);
  final peq = ValueNotifier<bool>(false);
  final volume = ValueNotifier<double>(1);

  StreamSubscription<PlayerEvent>? _sub;
  Ticker? _ticker;
  double _basePos = 0;
  Duration _baseAt = Duration.zero;
  Duration _now = Duration.zero;

  void attach() {
    _sub = playerEvents().listen(_on);
    // AZUROSE_SPIKE_NO_TICKER=1: no per-frame interpolation, the bar moves on the 250 ms ticks
    // only (CPU experiment for the playing state).
    if (Platform.environment['AZUROSE_SPIKE_NO_TICKER'] == '1') return;
    _ticker = Ticker((elapsed) {
      _now = elapsed;
      final secs = _basePos + (_now - _baseAt).inMicroseconds / 1e6;
      position.value = duration.value > 0
          ? secs.clamp(0, duration.value)
          : secs;
    });
  }

  void _on(PlayerEvent ev) {
    switch (ev) {
      case PlayerEvent_Position(:final secs):
        _basePos = secs;
        _baseAt = _now;
        if (paused.value || _ticker == null) position.value = secs;
      case PlayerEvent_Duration(:final secs):
        duration.value = secs;
      case PlayerEvent_Paused(paused: final p):
        paused.value = p;
        _baseAt = _now;
        _basePos = position.value;
        if (p) {
          _ticker?.stop();
        } else if (!(_ticker?.isActive ?? true)) {
          _now = Duration.zero;
          _baseAt = Duration.zero;
          _ticker?.start();
        }
      case PlayerEvent_Track():
        track.value = ev;
        _basePos = 0;
        _baseAt = _now;
        position.value = 0;
      case PlayerEvent_Ended():
        paused.value = true;
        _ticker?.stop();
      case PlayerEvent_Error(:final message):
        stderr.writeln('player error: $message');
      case PlayerEvent_Window(:final action):
        // Tray / MPRIS window requests (WP1.3).
        if (action == 'quit') exit(0);
        WindowChrome.call(action);
    }
  }

  void dispose() {
    _sub?.cancel();
    _ticker?.dispose();
  }
}

class NowPlayingBar extends StatefulWidget {
  const NowPlayingBar({super.key, required this.model});

  final PlayerModel model;

  @override
  State<NowPlayingBar> createState() => _NowPlayingBarState();
}

class _NowPlayingBarState extends State<NowPlayingBar>
    with SingleTickerProviderStateMixin {
  // The bar springs in on the first track (Expressive motion via the official `Springs`).
  late final _reveal = AnimationController.unbounded(vsync: this);

  @override
  void initState() {
    super.initState();
    widget.model.track.addListener(_onTrack);
  }

  void _onTrack() {
    if (widget.model.track.value != null && _reveal.value < 1) {
      _reveal.animateWith(
        SpringSimulation(Springs.expressiveDefaultSpatial, _reveal.value, 1, 0),
      );
    }
  }

  @override
  void dispose() {
    widget.model.track.removeListener(_onTrack);
    _reveal.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final m = widget.model;
    final scheme = Theme.of(context).colorScheme;
    final text = Theme.of(context).textTheme;
    return AnimatedBuilder(
      animation: _reveal,
      builder: (context, child) => ClipRect(
        child: Align(
          alignment: Alignment.topCenter,
          heightFactor: _reveal.value.clamp(0, 1.2),
          child: child,
        ),
      ),
      child: Material(
        color: scheme.surfaceContainer,
        child: SafeArea(
          top: false,
          child: SizedBox(
            height: 96,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16),
              child: ValueListenableBuilder(
                valueListenable: m.track,
                builder: (context, t, _) => Row(
                  children: [
                    ClipRRect(
                      borderRadius: BorderRadius.circular(12),
                      child: SizedBox.square(
                        dimension: 64,
                        child: t?.thumbPath == null
                            ? ColoredBox(color: scheme.surfaceContainerHighest)
                            : Image.file(
                                File(t!.thumbPath!),
                                cacheWidth:
                                    (64 *
                                            MediaQuery.devicePixelRatioOf(
                                              context,
                                            ))
                                        .round(),
                                fit: BoxFit.cover,
                              ),
                      ),
                    ),
                    const SizedBox(width: 16),
                    SizedBox(
                      width: 220,
                      child: Column(
                        mainAxisAlignment: MainAxisAlignment.center,
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            t?.title ?? 'Nothing playing',
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: text.titleMedium,
                          ),
                          Text(
                            t == null ? '' : '${t.artist} · ${t.album}',
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: text.bodySmall?.copyWith(
                              color: scheme.onSurfaceVariant,
                            ),
                          ),
                          if (t != null)
                            Text(
                              t.format,
                              style: text.labelSmall?.copyWith(
                                color: scheme.primary,
                              ),
                            ),
                        ],
                      ),
                    ),
                    IconButton(
                      tooltip: 'Previous',
                      onPressed: previous,
                      icon: const Icon(Icons.skip_previous),
                    ),
                    ValueListenableBuilder(
                      valueListenable: m.paused,
                      builder: (context, p, _) => IconButton.filled(
                        tooltip: p ? 'Play' : 'Pause',
                        onPressed: togglePause,
                        icon: Icon(p ? Icons.play_arrow : Icons.pause),
                      ),
                    ),
                    IconButton(
                      tooltip: 'Next',
                      onPressed: next,
                      icon: const Icon(Icons.skip_next),
                    ),
                    const SizedBox(width: 8),
                    Expanded(
                      child: RepaintBoundary(child: _SeekBar(model: m)),
                    ),
                    const SizedBox(width: 8),
                    ValueListenableBuilder(
                      valueListenable: m.peq,
                      builder: (context, on, _) => FilterChip(
                        label: const Text('PEQ'),
                        selected: on,
                        onSelected: (v) {
                          m.peq.value = v;
                          setPeq(enabled: v);
                        },
                      ),
                    ),
                    SizedBox(
                      width: 140,
                      child: ValueListenableBuilder(
                        valueListenable: m.volume,
                        builder: (context, v, _) => Slider(
                          value: v,
                          onChanged: (nv) {
                            m.volume.value = nv;
                            setVolume(volume01: nv);
                          },
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _SeekBar extends StatefulWidget {
  const _SeekBar({required this.model});

  final PlayerModel model;

  @override
  State<_SeekBar> createState() => _SeekBarState();
}

class _SeekBarState extends State<_SeekBar> {
  double? _drag;

  @override
  Widget build(BuildContext context) {
    final m = widget.model;
    return ValueListenableBuilder(
      valueListenable: m.duration,
      builder: (context, dur, _) => ValueListenableBuilder(
        valueListenable: m.position,
        builder: (context, pos, _) {
          final max = dur > 0 ? dur : 1.0;
          return Row(
            children: [
              Text(_fmt(_drag ?? pos)),
              Expanded(
                child: Slider(
                  value: (_drag ?? pos).clamp(0, max),
                  max: max,
                  onChanged: dur > 0 ? (v) => setState(() => _drag = v) : null,
                  onChangeEnd: (v) {
                    setState(() => _drag = null);
                    seek(secs: v);
                  },
                ),
              ),
              Text(_fmt(dur)),
            ],
          );
        },
      ),
    );
  }

  static String _fmt(double s) {
    final t = s.isFinite ? s.round() : 0;
    return '${t ~/ 60}:${(t % 60).toString().padLeft(2, '0')}';
  }
}
