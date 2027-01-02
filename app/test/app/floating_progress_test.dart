import 'package:azurose/app/shell/background_jobs_banner.dart';
import 'package:azurose/app/shell/notice_localizer.dart';
import 'package:azurose/app/shell/scan_banner.dart';
import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/l10n/gen/app_localizations_en.dart';
import 'package:azurose/core/l10n/gen/app_localizations_vi.dart';
import 'package:azurose/core/state/background_jobs_controller.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

void main() {
  Widget wrap(FakeBridge bridge, Widget child) => ProviderScope(
    overrides: [bridgeProvider.overrideWithValue(bridge)],
    child: MaterialApp(
      theme: buildTheme(
        seed: const Color(0xFF4C7EFF),
        brightness: Brightness.dark,
      ),
      localizationsDelegates: AppLocalizations.localizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      home: Scaffold(body: Center(child: child)),
    ),
  );

  testWidgets('ScanBanner cancels ReplayGain via cancelReplayGain', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    addTearDown(bridge.dispose);

    await tester.pumpWidget(wrap(bridge, const ScanBanner()));
    await tester.pump();

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        scanProgress: ScanProgress(phase: 'replaygain', scanned: 3, total: 10),
      ),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));

    expect(find.text('30%'), findsOneWidget);
    await tester.tap(find.text('Cancel scan'));
    await tester.pump();

    expect(
      bridge.calls.any((BridgeCall c) => c.name == 'cancelReplayGain'),
      isTrue,
    );
    expect(bridge.calls.any((BridgeCall c) => c.name == 'cancelScan'), isFalse);
  });

  testWidgets('ReplayGain scan preserves MissingTracks banner state', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    addTearDown(bridge.dispose);

    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);

    container.read(projectionProvider);
    await tester.pump();

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        missingTracks: MissingTracks(count: 2, roots: <String>['/music']),
      ),
    );
    await tester.pump();
    expect(container.read(projectionProvider).missingTracks?.count, 2);

    bridge.emit(
      const ProjectionEvent(
        seq: 3,
        scanProgress: ScanProgress(phase: 'replaygain', scanned: 1, total: 5),
      ),
    );
    await tester.pump();
    expect(container.read(projectionProvider).missingTracks?.count, 2);

    bridge.emit(const ProjectionEvent(seq: 4, scanFinishedCancelled: false));
    await tester.pump();
    expect(container.read(projectionProvider).missingTracks?.count, 2);
  });

  testWidgets('BackgroundJobsBanner shows and clears active jobs', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    addTearDown(bridge.dispose);

    await tester.pumpWidget(wrap(bridge, const BackgroundJobsBanner()));
    await tester.pump();
    expect(find.byType(StatusBannerCard), findsNothing);

    final ProviderContainer container = ProviderScope.containerOf(
      tester.element(find.byType(BackgroundJobsBanner)),
    );
    container
        .read(backgroundJobsProvider.notifier)
        .start(
          id: BackgroundJobIds.listenImport,
          title: 'Importing history.json…',
        );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));

    expect(find.byType(StatusBannerCard), findsOneWidget);
    expect(find.text('Importing history.json…'), findsOneWidget);

    container
        .read(backgroundJobsProvider.notifier)
        .finish(BackgroundJobIds.listenImport);
    await tester.pump();
    expect(find.byType(StatusBannerCard), findsNothing);
  });

  test(
    'localizeEngineNotice localizes coded notices and suppresses silent ones',
    () {
      final AppLocalizations en = AppLocalizationsEn();
      final AppLocalizations vi = AppLocalizationsVi();

      expect(
        localizeEngineNotice(
          const Notice(
            level: NoticeLevel.error,
            text: 'Tag save failed',
            code: NoticeCode.tagsSaveFailed,
          ),
          en,
        ),
        isNull,
      );
      expect(
        localizeEngineNotice(
          const Notice(
            level: NoticeLevel.success,
            text: 'Lyrics saved',
            code: NoticeCode.lyricsSaved,
          ),
          en,
        ),
        isNull,
      );
      expect(
        localizeEngineNotice(
          const Notice(
            level: NoticeLevel.info,
            text: 'ReplayGain cancelled',
            code: NoticeCode.replayGainCancelled,
            params: <NoticeParam>[NoticeParam(key: 'tagged', value: '0')],
          ),
          vi,
        ),
        vi.noticeReplayGainCancelled,
      );
      expect(
        localizeEngineNotice(
          const Notice(
            level: NoticeLevel.success,
            text: 'Imported Road Trip',
            code: NoticeCode.playlistImported,
            params: <NoticeParam>[NoticeParam(key: 'name', value: 'Road Trip')],
          ),
          vi,
        ),
        vi.noticePlaylistImported('Road Trip'),
      );
    },
  );

  testWidgets(
    'AppSnackBarHost forwards localized notices, suppresses silent codes, and clears jobs',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1280, 800),
      );
      final ProviderContainer container = containerOf(tester);

      // Silent notices never show a toast.
      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          notice: Notice(
            level: NoticeLevel.error,
            text: 'Tag save failed',
            code: NoticeCode.tagsSaveFailed,
          ),
        ),
      );
      await tester.pump();
      expect(container.read(actionSnackBarProvider).current.value, isNull);

      // Backup export completion clears the floating job and shows a localized toast.
      container
          .read(backgroundJobsProvider.notifier)
          .start(id: BackgroundJobIds.backupExport, title: 'Exporting backup…');
      await tester.pump();
      expect(
        container
            .read(backgroundJobsProvider.notifier)
            .isActive(BackgroundJobIds.backupExport),
        isTrue,
      );

      bridge.emit(
        const ProjectionEvent(
          seq: 3,
          notice: Notice(
            level: NoticeLevel.success,
            text: 'Backup exported',
            code: NoticeCode.backupExported,
          ),
        ),
      );
      await tester.pump();
      expect(
        container
            .read(backgroundJobsProvider.notifier)
            .isActive(BackgroundJobIds.backupExport),
        isFalse,
      );
      expect(
        container.read(actionSnackBarProvider).current.value?.text,
        'Backup exported',
      );
      final ActionSnackBarService snackService = container.read(
        actionSnackBarProvider,
      );
      snackService.completed(snackService.current.value!);
      await tester.pump();

      // A busy import warning keeps the active listenImport job visible.
      container
          .read(backgroundJobsProvider.notifier)
          .start(id: BackgroundJobIds.listenImport, title: 'Importing a.json…');
      await tester.pump();

      bridge.emit(
        const ProjectionEvent(
          seq: 4,
          notice: Notice(
            level: NoticeLevel.warn,
            text: 'Listens import busy',
            code: NoticeCode.importInProgress,
          ),
        ),
      );
      await tester.pump();
      expect(
        container
            .read(backgroundJobsProvider.notifier)
            .isActive(BackgroundJobIds.listenImport),
        isTrue,
      );
      expect(
        snackService.current.value?.text,
        'Another import is already running',
      );
      snackService.completed(snackService.current.value!);
      await tester.pump();

      bridge.emit(
        const ProjectionEvent(
          seq: 5,
          notice: Notice(
            level: NoticeLevel.success,
            text: 'Imported 12 listens',
            code: NoticeCode.listensImported,
            params: <NoticeParam>[NoticeParam(key: 'added', value: '12')],
          ),
        ),
      );
      await tester.pump();
      expect(
        container
            .read(backgroundJobsProvider.notifier)
            .isActive(BackgroundJobIds.listenImport),
        isFalse,
      );
      expect(snackService.current.value?.text, 'Imported 12 listens');
    },
  );
}
