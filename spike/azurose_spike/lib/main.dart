// P1 spike (WP1.2). Throwaway: optimized for measurement fidelity, not structure.
import 'dart:io';

import 'package:material_ui/material_ui.dart';

import 'album_grid.dart';
import 'now_playing_bar.dart';
import 'perf.dart';
import 'src/rust/api/player.dart';
import 'src/rust/frb_generated.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  // §7.3 rule 3: cap the decoded-image cache.
  PaintingBinding.instance.imageCache.maximumSizeBytes = 48 << 20;
  await RustLib.init();
  final info = await initSpike();
  Perf.instance.start();
  runApp(SpikeApp(info: info));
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
  const SpikeApp({super.key, required this.info});

  final SpikeInfo info;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Azurose spike',
      debugShowCheckedModeBanner: false,
      theme: _theme(Brightness.light),
      darkTheme: _theme(Brightness.dark),
      home: SpikeHome(info: info),
    );
  }
}

class SpikeHome extends StatefulWidget {
  const SpikeHome({super.key, required this.info});

  final SpikeInfo info;

  @override
  State<SpikeHome> createState() => _SpikeHomeState();
}

class _SpikeHomeState extends State<SpikeHome> {
  final _scroll = ScrollController();
  final _player = PlayerModel();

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
        title: const Text('Albums'),
        actions: [
          Padding(
            padding: const EdgeInsets.only(right: 16),
            child: Center(
              child: Text(
                '${info.albumCount} albums · ${info.trackCount} tracks · '
                'pid $pid',
                style: Theme.of(context).textTheme.labelMedium,
              ),
            ),
          ),
        ],
      ),
      body: AlbumGrid(
        controller: _scroll,
        count: info.albumCount,
        onPlay: (index) => playAlbum(albumIndex: index, trackIndex: 0),
      ),
      bottomNavigationBar: NowPlayingBar(model: _player),
    );
  }
}
