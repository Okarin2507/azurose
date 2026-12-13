/// Theme goldens for `azurose_ui` (WP4.5): the official components under the built theme, light
/// and dark, with the bundled Roboto and Material Symbols fonts loaded.
///
/// This is a small gallery, not a component kit: it only renders widgets the package's theme
/// styles, so a theme-token regression shows up as a picture.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'dart:io';

import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/package_root.dart';

void main() {
  setUpAll(() async {
    TestWidgetsFlutterBinding.ensureInitialized();
    final Directory root = resolvePackageRoot();
    await _loadFamily('packages/azurose_ui/Roboto', <String>[
      '${root.path}/fonts/roboto/Roboto-Regular.ttf',
      '${root.path}/fonts/roboto/Roboto-Medium.ttf',
    ]);
    await _loadFamily('packages/azurose_ui/MaterialSymbolsRounded', <String>[
      '${root.path}/fonts/material_symbols/MaterialSymbolsRounded.ttf',
    ]);
  });

  for (final Brightness brightness in Brightness.values) {
    testWidgets('theme gallery ${brightness.name}', (
      WidgetTester tester,
    ) async {
      tester.view.devicePixelRatio = 1;
      tester.view.physicalSize = const Size(640, 480);
      addTearDown(tester.view.reset);
      final GlobalKey boundaryKey = GlobalKey(debugLabel: 'golden');
      await tester.pumpWidget(
        RepaintBoundary(
          key: boundaryKey,
          child: _Gallery(brightness: brightness),
        ),
      );
      await tester.pumpAndSettle();

      await expectLater(
        find.byKey(boundaryKey),
        matchesGoldenFile('theme_${brightness.name}.png'),
      );
    });
  }
}

Future<void> _loadFamily(String family, List<String> paths) async {
  final FontLoader loader = FontLoader(family);
  for (final String path in paths) {
    final Uint8List bytes = await File(path).readAsBytes();
    loader.addFont(Future<ByteData>.value(ByteData.sublistView(bytes)));
  }
  await loader.load();
}

/// A few official components under [buildTheme].
class _Gallery extends StatelessWidget {
  const _Gallery({required this.brightness});

  final Brightness brightness;

  @override
  Widget build(BuildContext context) {
    final ThemeData theme = buildTheme(
      seed: const Color(0xFF6750A4),
      brightness: brightness,
    );
    return MaterialApp(
      theme: theme,
      debugShowCheckedModeBanner: false,
      home: Builder(
        builder: (BuildContext context) {
          final TextTheme text = Theme.of(context).textTheme;
          final ColorScheme scheme = Theme.of(context).colorScheme;
          return Scaffold(
            body: Padding(
              padding: const EdgeInsets.all(24),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  Text('Azurose', style: text.displaySmall),
                  Text(
                    'Material 3 Expressive · Tonal Spot · ${brightness.name}',
                    style: text.bodyMedium?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: 24),
                  Wrap(
                    spacing: 12,
                    runSpacing: 12,
                    children: <Widget>[
                      FilledButton(onPressed: () {}, child: const Text('Play')),
                      FilledButton.tonal(
                        onPressed: () {},
                        child: const Text('Shuffle'),
                      ),
                      OutlinedButton(
                        onPressed: () {},
                        child: const Text('Queue'),
                      ),
                      ElevatedButton(
                        onPressed: () {},
                        child: const Text('Lyrics'),
                      ),
                      IconButton.filled(
                        icon: const Icon(AzuroseIcons.skipNext),
                        tooltip: 'Next',
                        onPressed: () {},
                      ),
                    ],
                  ),
                  const SizedBox(height: 24),
                  Card.filled(
                    child: ListTile(
                      leading: const Icon(AzuroseIcons.album),
                      title: const Text('Afterglow'),
                      subtitle: const Text('The Lanterns'),
                      trailing: IconButton(
                        icon: const Icon(AzuroseIcons.moreVert),
                        onPressed: () {},
                      ),
                    ),
                  ),
                  const SizedBox(height: 24),
                  LinearProgressIndicator(
                    value: 0.4,
                    color: scheme.primary,
                    backgroundColor: scheme.surfaceContainerHighest,
                  ),
                ],
              ),
            ),
          );
        },
      ),
    );
  }
}
