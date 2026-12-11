// WP1.4 proof UI: shows the Rust engine state the Kotlin service also drives.
import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'library_probe.dart';
import 'src/rust/api/proof.dart';
import 'src/rust/frb_generated.dart';

Future<void> main() async {
  await RustLib.init();
  final first = proofSnapshot();
  // Test (d): compare with the "engine instance (Kotlin view)" line in logcat.
  debugPrint(
    '[AzuroseProof] Dart attached: engine instance 0x'
    '${first.instance.toRadixString(16)} pid ${first.pid} seq ${first.seq}',
  );
  runApp(
    MaterialApp(
      theme: ThemeData(colorSchemeSeed: const Color(0xFF6750A4)),
      home: ProofHome(initial: first),
    ),
  );
}

class ProofHome extends StatefulWidget {
  const ProofHome({super.key, required this.initial});

  final ProofState initial;

  @override
  State<ProofHome> createState() => _ProofHomeState();
}

class _ProofHomeState extends State<ProofHome> {
  late ProofState _s = widget.initial;
  StreamSubscription<ProofState>? _sub;
  final List<ProbeAlbum>? _albums = loadProbeAlbums();
  bool _showProof = false;

  @override
  void initState() {
    super.initState();
    _sub = proofEvents().listen((s) => setState(() => _s = s));
  }

  @override
  void dispose() {
    _sub?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final albums = _albums;
    if (albums != null && !_showProof) {
      return LibraryProbe(
        albums: albums,
        state: _s,
        onOpenProof: () => setState(() => _showProof = true),
      );
    }
    final text = Theme.of(context).textTheme;
    return Scaffold(
      appBar: AppBar(
        title: const Text('Azurose WP1.4 proof'),
        leading: albums == null
            ? null
            : BackButton(onPressed: () => setState(() => _showProof = false)),
      ),
      body: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(_s.title, style: text.headlineSmall),
            Text(_s.playing ? 'Playing' : 'Paused', style: text.titleMedium),
            const SizedBox(height: 16),
            Text('seq ${_s.seq} · track ${_s.index + 1}/3'),
            Text('engine 0x${_s.instance.toRadixString(16)} · pid ${_s.pid}'),
            Text(
              'backend attached: ${_s.backendAttached} '
              '(${_s.backendAttachCount}×)',
            ),
            const SizedBox(height: 24),
            Row(
              children: [
                IconButton(
                  onPressed: () => proofCommand(action: 'prev'),
                  icon: const Icon(Icons.skip_previous),
                ),
                IconButton.filled(
                  onPressed: () => proofCommand(action: 'toggle'),
                  icon: Icon(_s.playing ? Icons.pause : Icons.play_arrow),
                ),
                IconButton(
                  onPressed: () => proofCommand(action: 'next'),
                  icon: const Icon(Icons.skip_next),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
