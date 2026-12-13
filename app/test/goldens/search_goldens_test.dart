/// Search-page golden (WP4.5) at the primary desktop size.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/features/search/search.dart';
import 'package:flutter_test/flutter_test.dart';

import '../support/golden_harness.dart';
import '../support/pump_app.dart';

void main() {
  setUpAll(loadGoldenFonts);

  testWidgets('search page, 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
    );
    containerOf(tester).read(routerProvider).go(SearchRoutes.search);
    await tester.pumpAndSettle();

    await app.expectGolden(tester, 'search/search_page.png');
  });
}
