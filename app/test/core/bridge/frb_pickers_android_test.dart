import 'package:azurose/core/bridge/api/bridge_error_format.dart';
import 'package:azurose/core/bridge/frb/frb_bridge.dart';
import 'package:azurose/core/platform/android_platform.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

/// On Android the bridge's pickers go through the Kotlin plugin (`AndroidDocumentPicker`),
/// never through the Rust portal pickers (which only exist on Linux).
void main() {
  final TestWidgetsFlutterBinding binding =
      TestWidgetsFlutterBinding.ensureInitialized();
  final FrbBridge bridge = FrbBridge();
  final List<MethodCall> calls = <MethodCall>[];
  Object? answer;

  void answerWith(Object? value) => answer = value;

  setUp(() {
    debugDefaultTargetPlatformOverride = TargetPlatform.android;
    calls.clear();
    answerWith(<String>['/cache/picked']);
    binding.defaultBinaryMessenger.setMockMethodCallHandler(
      AndroidPlatform.channel,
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
      AndroidPlatform.channel,
      null,
    );
  });

  /// Every single-file picker with the channel call it must make.
  final Map<String, (Future<String?> Function(), String, Map<String, Object>)>
  single = <String, (Future<String?> Function(), String, Map<String, Object>)>{
    'cover': (
      bridge.pickCoverImage,
      'pickAndroidDocuments',
      <String, Object>{'kind': 'image', 'multiple': false},
    ),
    'playlist or backup import': (
      bridge.pickPlaylistImportFile,
      'pickAndroidDocuments',
      <String, Object>{'kind': 'playlist', 'multiple': false},
    ),
    'PEQ import': (
      bridge.pickPeqImportFile,
      'pickAndroidDocuments',
      <String, Object>{'kind': 'peq', 'multiple': false},
    ),
    'backup export': (
      () => bridge.pickBackupExportFile('azurose-backup.zip'),
      'pickAndroidExportFile',
      <String, Object>{
        'name': 'azurose-backup.zip',
        'mimeType': 'application/zip',
      },
    ),
    'playlist M3U8 export': (
      () => bridge.pickPlaylistExportFile('Mix.m3u8', isZip: false),
      'pickAndroidExportFile',
      <String, Object>{'name': 'Mix.m3u8', 'mimeType': 'audio/x-mpegurl'},
    ),
    'playlist ZIP export': (
      () => bridge.pickPlaylistExportFile('Mix.zip', isZip: true),
      'pickAndroidExportFile',
      <String, Object>{'name': 'Mix.zip', 'mimeType': 'application/zip'},
    ),
    'history CSV export': (
      () => bridge.pickListenExportFile('azurose-listens.csv', csv: true),
      'pickAndroidExportFile',
      <String, Object>{'name': 'azurose-listens.csv', 'mimeType': 'text/csv'},
    ),
    'history JSONL export': (
      () => bridge.pickListenExportFile('azurose-listens.jsonl', csv: false),
      'pickAndroidExportFile',
      <String, Object>{
        'name': 'azurose-listens.jsonl',
        'mimeType': 'application/x-ndjson',
      },
    ),
    'PEQ export': (
      () => bridge.pickPeqExportFile('Flat.txt'),
      'pickAndroidExportFile',
      <String, Object>{'name': 'Flat.txt', 'mimeType': 'text/plain'},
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
    test('${entry.key} uses the Android picker', () async {
      expect(await pick(), '/cache/picked');
      expect(calls.single.method, method);
      expect(calls.single.arguments, arguments);

      answerWith(<String>[]);
      expect(await pick(), isNull, reason: 'cancelled');
    });
  }

  test(
    'listening history, music files and folders use Android pickers',
    () async {
      answerWith(<String>['/a', '/b']);
      expect(await bridge.pickListenHistoryFiles(), <String>['/a', '/b']);
      expect(calls.last.method, 'pickAndroidDocuments');
      expect(calls.last.arguments, <String, Object>{
        'kind': 'history',
        'multiple': true,
      });

      expect(await bridge.pickMusicFiles(), <String>['/a', '/b']);
      expect(calls.last.method, 'pickAndroidDocuments');
      expect(calls.last.arguments, <String, Object>{
        'kind': 'audio',
        'multiple': true,
      });

      expect(await bridge.pickMusicFolders(), <String>['/a', '/b']);
      expect(calls.last.method, 'pickAndroidMusicFolder');
    },
  );

  test(
    'a failed pick keeps its error, a missing plugin is no picker',
    () async {
      answerWith(PlatformException(code: 'import_failed'));
      await expectLater(
        bridge.pickPlaylistImportFile(),
        throwsA(
          isA<PlatformException>().having(
            isFolderPickerUnavailable,
            'unavailable',
            isFalse,
          ),
        ),
      );

      binding.defaultBinaryMessenger.setMockMethodCallHandler(
        AndroidPlatform.channel,
        null,
      );
      await expectLater(
        bridge.pickCoverImage(),
        throwsA(predicate<Object>(isFolderPickerUnavailable)),
      );
    },
  );
}
