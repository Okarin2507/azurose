import 'package:desktop_drop/desktop_drop.dart';
import 'package:material_ui/material_ui.dart';

import 'src/rust/api/desktop.dart';

/// WP1.3 probes the owner walks through by hand: IME in a TextField, XDG portal chooser, OS
/// drag-and-drop, MPRIS/tray status. Results show in the panel so they can be noted in the report.
class ProbePanel extends StatefulWidget {
  const ProbePanel({super.key, required this.desktopStatus});

  final List<String> desktopStatus;

  @override
  State<ProbePanel> createState() => _ProbePanelState();
}

class _ProbePanelState extends State<ProbePanel> {
  final _search = TextEditingController();
  String _picked = 'none yet';
  String _dropped = 'none yet';
  bool _hover = false;

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  Future<void> _pick() async {
    try {
      final files = await pickMusicFiles();
      setState(() => _picked = files.isEmpty ? 'cancelled' : files.join('\n'));
    } catch (e) {
      setState(() => _picked = 'error: $e');
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final text = Theme.of(context).textTheme;
    return DropTarget(
      onEnter: (_) => setState(() => _hover = true),
      onLeave: () => setState(() => _hover = false),
      onDrop: (details) {
        final paths = details.items
            .whereType<DropFileItem>()
            .map((f) => f.localPath ?? f.name)
            .toList();
        setState(() {
          _hover = false;
          _dropped = paths.isEmpty ? '(no files)' : paths.join('\n');
        });
      },
      child: Material(
        color: _hover ? scheme.secondaryContainer : scheme.surfaceContainerLow,
        child: ListView(
          padding: const EdgeInsets.all(16),
          children: [
            Text('WP1.3 probes', style: text.titleMedium),
            const SizedBox(height: 12),
            TextField(
              controller: _search,
              decoration: const InputDecoration(
                labelText: 'Search (type Vietnamese with fcitx5/ibus)',
                prefixIcon: Icon(Icons.search),
              ),
            ),
            const SizedBox(height: 4),
            ValueListenableBuilder(
              valueListenable: _search,
              builder: (context, v, _) => Text(
                'text: "${v.text}"  composing: ${v.composing.isValid ? v.composing.textInside(v.text) : '-'}',
                style: text.bodySmall,
              ),
            ),
            const SizedBox(height: 16),
            FilledButton.tonal(
              onPressed: _pick,
              child: const Text('Open files (XDG portal)'),
            ),
            Text('picked: $_picked', style: text.bodySmall),
            const SizedBox(height: 16),
            Text(
              'Drop audio files anywhere on this panel',
              style: text.labelLarge,
            ),
            Text('dropped: $_dropped', style: text.bodySmall),
            const SizedBox(height: 16),
            Text('Desktop services', style: text.labelLarge),
            for (final s in widget.desktopStatus)
              Text(s, style: text.bodySmall),
            Text(
              'MPRIS: try playerctl status / play-pause / next, and the media keys.\n'
              'Tray: left click toggles the window; "Exit" quits.',
              style: text.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
            ),
          ],
        ),
      ),
    );
  }
}
