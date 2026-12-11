// P1 spike (WP1.2). Throwaway: optimized for measurement fidelity, not structure.
import 'dart:io';

import 'package:material_ui/material_ui.dart';

import 'album_grid.dart';
import 'now_playing_bar.dart';
import 'window_chrome.dart';
import 'perf.dart';
import 'probes.dart';
import 'src/rust/api/desktop.dart';
import 'src/rust/api/player.dart';
import 'src/rust/frb_generated.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  // §7.3 rule 3: cap the decoded-image cache.
  PaintingBinding.instance.imageCache.maximumSizeBytes = 48 << 20;
  await RustLib.init();
  final SpikeInfo info;
  try {
    info = await initSpike();
  } catch (e) {
    // Refused app dir, broken library or libmpv failure: say why and exit instead of hanging.
    stderr.writeln('azurose_spike: $e');
    exit(2);
  }
  Perf.instance.start();
  final desktop = await startDesktopServices();
  final borderless = await WindowChrome.isBorderless();
  runApp(SpikeApp(info: info, desktop: desktop, borderless: borderless));
}

const _seed = Color(0xFF6750A4);

ThemeData _theme(Brightness brightness) {
  const expressive = StyleVariant.material3Expressive;
  return ThemeData(
    colorScheme: ColorScheme.fromSeed(seedColor: _seed, brightness: brightness),
    iconButtonTheme: const IconButtonThemeData(variant: expressive),
    filledButtonTheme: const FilledButtonThemeData(variant: expressive),
    elevatedButtonTheme: const ElevatedButtonThemeData(variant: expressive),
    outlinedButtonTheme: const OutlinedButtonThemeData(variant: expressive),
  );
}

class SpikeApp extends StatelessWidget {
  const SpikeApp({
    super.key,
    required this.info,
    required this.desktop,
    required this.borderless,
  });

  final SpikeInfo info;
  final List<String> desktop;
  final bool borderless;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Azurose spike',
      debugShowCheckedModeBanner: false,
      theme: _theme(Brightness.light),
      darkTheme: _theme(Brightness.dark),
      home: borderless
          ? BorderlessFrame(
              child: SpikeHome(info: info, desktop: desktop, borderless: true),
            )
          : SpikeHome(info: info, desktop: desktop, borderless: false),
    );
  }
}

class SpikeHome extends StatefulWidget {
  const SpikeHome({
    super.key,
    required this.info,
    required this.desktop,
    required this.borderless,
  });

  final SpikeInfo info;
  final List<String> desktop;
  final bool borderless;

  @override
  State<SpikeHome> createState() => _SpikeHomeState();
}

class _SpikeHomeState extends State<SpikeHome> {
  final _scroll = ScrollController();
  final _player = PlayerModel();
  bool _probes = false;

  @override
  void initState() {
    super.initState();
    _player.attach();
    WidgetsBinding.instance.addPostFrameCallback((_) async {
      Perf.instance.mark('first_frame');
      await Perf.instance.runScriptedChecks(_scroll);
    });
  }

  @override
  void dispose() {
    _scroll.dispose();
    _player.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final info = widget.info;
    return Scaffold(
      appBar: AppBar(
        title: widget.borderless
            ? const DragToMove(
                child: SizedBox(width: double.infinity, child: Text('Albums')),
              )
            : const Text('Albums'),
        actions: [
          Padding(
            padding: const EdgeInsets.only(right: 8),
            child: Center(
              child: Text(
                '${info.albumCount} albums · ${info.trackCount} tracks · '
                'pid $pid',
                style: Theme.of(context).textTheme.labelMedium,
              ),
            ),
          ),
          // Probes stay off by default so the measured UI is just grid + bar.
          IconButton(
            tooltip: 'WP1.3 probes',
            isSelected: _probes,
            onPressed: () => setState(() => _probes = !_probes),
            icon: const Icon(Icons.science_outlined),
            selectedIcon: const Icon(Icons.science),
          ),
          if (widget.borderless) const WindowButtons(),
        ],
      ),
      body: Row(
        children: [
          Expanded(
            child: AlbumGrid(
              controller: _scroll,
              count: info.albumCount,
              onPlay: (index) => playAlbum(albumIndex: index, trackIndex: 0),
            ),
          ),
          if (_probes)
            SizedBox(
              width: 360,
              child: ProbePanel(desktopStatus: widget.desktop),
            ),
        ],
      ),
      bottomNavigationBar: NowPlayingBar(model: _player),
    );
  }
}
