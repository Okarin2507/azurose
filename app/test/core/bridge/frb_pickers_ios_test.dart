import 'package:azurose/core/bridge/api/bridge_error_format.dart';
import 'package:azurose/core/bridge/frb/frb_bridge.dart';
import 'package:azurose/core/platform/ios_platform.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

/// On iOS the bridge's pickers go through the Swift plugin, never through the Rust portal
/// pickers (which would need the native library this test does not load).
void main() {
  final TestWidgetsFlutterBinding binding =
      TestWidgetsFlutterBinding.ensureInitialized();
  final FrbBridge bridge = FrbBridge();
  final List<MethodCall> calls = <MethodCall>[];
  Object? answer;

  void answerWith(Object? value) => answer = value;

  setUp(() {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    calls.clear();
    answerWith(<String>['/picked']);
    binding.defaultBinaryMessenger.setMockMethodCallHandler(
      IosPlatform.channel,
      (MethodCall call) async {
        calls.add(call);
        final Object? value = answer;
        if (value is PlatformException) {
          throw value;
        }
        return value;
      },
    );
  });

  tearDown(() {
    debugDefaultTargetPlatformOverride = null;
    binding.defaultBinaryMessenger.setMockMethodCallHandler(
      IosPlatform.channel,
      null,
    );
  });

  /// Every single-file picker with the channel call it must make.
  final Map<String, (Future<String?> Function(), String, Map<String, Object>)>
  single = <String, (Future<String?> Function(), String, Map<String, Object>)>{
    'cover': (
      bridge.pickCoverImage,
      'pickIosDocuments',
      <String, Object>{'kind': 'image', 'multiple': false},
    ),
    'playlist or backup import': (
      bridge.pickPlaylistImportFile,
      'pickIosDocuments',
      <String, Object>{'kind': 'playlist', 'multiple': false},
    ),
    'PEQ import': (
      bridge.pickPeqImportFile,
      'pickIosDocuments',
      <String, Object>{'kind': 'peq', 'multiple': false},
    ),
    'backup export': (
      () => bridge.pickBackupExportFile('azurose-backup.zip'),
      'pickIosExportFile',
      <String, Object>{'name': 'azurose-backup.zip'},
    ),
    'playlist export': (
      () => bridge.pickPlaylistExportFile('Mix.m3u8', isZip: false),
      'pickIosExportFile',
      <String, Object>{'name': 'Mix.m3u8'},
    ),
    'history export': (
      () => bridge.pickListenExportFile('azurose-listens.csv', csv: true),
      'pickIosExportFile',
      <String, Object>{'name': 'azurose-listens.csv'},
    ),
    'PEQ export': (
      () => bridge.pickPeqExportFile('Flat.txt'),
      'pickIosExportFile',
      <String, Object>{'name': 'Flat.txt'},
    ),
  };

  for (final MapEntry<
        String,
        (Future<String?> Function(), String, Map<String, Object>)
      >
      entry
      in single.entries) {
    final (Future<String?> Function() pick, String method, Object arguments) =
        entry.value;
    test('${entry.key} uses the iOS picker', () async {
      expect(await pick(), '/picked');
      expect(calls.single.method, method);
      expect(calls.single.arguments, arguments);

      answerWith(<String>[]);
      expect(await pick(), isNull, reason: 'cancelled');
    });
  }

  test('listening history and folders are multi-select', () async {
    answerWith(<String>['/a', '/b']);
    expect(await bridge.pickListenHistoryFiles(), <String>['/a', '/b']);
    expect(calls.single.arguments, <String, Object>{
      'kind': 'history',
      'multiple': true,
    });
    expect(await bridge.pickMusicFolders(), <String>['/a', '/b']);
    expect(calls.last.method, 'pickIosMusicFolders');
  });

  test(
    'a failed pick keeps its error, a missing plugin is no picker',
    () async {
      answerWith(PlatformException(code: 'access_denied'));
      await expectLater(
        bridge.pickBackupExportFile('b.zip'),
        throwsA(
          isA<PlatformException>().having(
            isFolderPickerUnavailable,
            'unavailable',
            isFalse,
          ),
        ),
      );

      binding.defaultBinaryMessenger.setMockMethodCallHandler(
        IosPlatform.channel,
        null,
      );
      await expectLater(
        bridge.pickCoverImage(),
        throwsA(predicate<Object>(isFolderPickerUnavailable)),
      );
    },
  );
}
