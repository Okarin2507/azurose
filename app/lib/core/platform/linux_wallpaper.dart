/// Async Linux desktop wallpaper discovery and XDG Desktop Portal accent-color
/// fallback (`org.freedesktop.appearance.accent-color`).
///
/// Uses non-blocking async file I/O and bounded subprocesses that explicitly
/// kill timed-out children so neither slow mounts nor hung portals ever block
/// the UI isolate or leak processes.
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:azurose/core/platform/linux_wallpaper_parsers.dart';

export 'package:azurose/core/platform/linux_wallpaper_parsers.dart';

/// Maximum stdout bytes captured from a desktop helper command.
const int _maxStdoutBytes = 64 * 1024;

/// Timeout before killing an unresponsive desktop helper subprocess.
const Duration _commandTimeout = Duration(seconds: 2);

/// Locates the current user's wallpaper image file on common Linux desktops.
Future<String?> findLinuxWallpaperPath({
  Map<String, String>? environment,
}) async {
  final Map<String, String> env = environment ?? Platform.environment;
  final String home = env['HOME'] ?? '';
  final String configHome = (env['XDG_CONFIG_HOME'] ?? '').isNotEmpty
      ? env['XDG_CONFIG_HOME']!
      : (home.isEmpty ? '' : '$home/.config');
  final String desktop = (env['XDG_CURRENT_DESKTOP'] ?? '').toLowerCase();

  if (configHome.isNotEmpty &&
      (desktop.contains('kde') || desktop.contains('plasma'))) {
    final String? kde = await _readKdeWallpaper(configHome, home);
    if (kde != null) return kde;
  }

  if (desktop.contains('gnome') ||
      desktop.contains('ubuntu') ||
      desktop.contains('budgie') ||
      desktop.contains('pop') ||
      desktop.contains('pantheon')) {
    final String? gnome = await _readGsettingsWallpaper(
      'org.gnome.desktop.background',
      const <String>['picture-uri-dark', 'picture-uri'],
      home: home,
    );
    if (gnome != null) return gnome;
  } else if (desktop.contains('cinnamon')) {
    final String? cinnamon = await _readGsettingsWallpaper(
      'org.cinnamon.desktop.background',
      const <String>['picture-uri'],
      home: home,
    );
    if (cinnamon != null) return cinnamon;
  } else if (desktop.contains('mate')) {
    final String? mate = await _readGsettingsWallpaper(
      'org.mate.background',
      const <String>['picture-filename'],
      home: home,
    );
    if (mate != null) return mate;
  } else if (desktop.contains('xfce')) {
    final String? xfce = await _readXfceWallpaper(home);
    if (xfce != null) return xfce;
  }

  final String? swww = await _readSwwwWallpaper(home);
  if (swww != null) return swww;

  if (configHome.isNotEmpty) {
    final String? hypr = await _readHyprpaperWallpaper(configHome, home);
    if (hypr != null) return hypr;
  }
  if (home.isNotEmpty) {
    final String? feh = await _readFehWallpaper(home);
    if (feh != null) return feh;
  }

  if (configHome.isNotEmpty &&
      !desktop.contains('kde') &&
      !desktop.contains('plasma')) {
    final String? kde = await _readKdeWallpaper(configHome, home);
    if (kde != null) return kde;
  }
  return _readGsettingsWallpaper('org.gnome.desktop.background', const <String>[
    'picture-uri-dark',
    'picture-uri',
  ], home: home);
}

/// Reads the XDG Desktop Portal `org.freedesktop.appearance.accent-color` RGB
/// triple via `gdbus`, returning `0xRRGGBB` or null when unavailable.
Future<int?> readLinuxPortalAccentColor() async {
  final String? stdout = await _runCommand('gdbus', const <String>[
    'call',
    '--session',
    '--dest',
    'org.freedesktop.portal.Desktop',
    '--object-path',
    '/org/freedesktop/portal/desktop',
    '--method',
    'org.freedesktop.portal.Settings.Read',
    'org.freedesktop.appearance',
    'accent-color',
  ]);
  if (stdout == null) return null;
  return parsePortalAccentColorOutput(stdout);
}

Future<String?> _readKdeWallpaper(String configHome, String home) async {
  final File file = File('$configHome/plasma-org.kde.plasma.desktop-appletsrc');
  if (!await _fileExists(file)) return null;
  try {
    final String? candidate = parseKdePlasmaWallpaperConfig(
      await file.readAsString(),
      home: home,
    );
    return candidate == null
        ? null
        : await _resolveImageOrPackageDir(candidate);
  } on Object {
    return null;
  }
}

/// Resolves a direct image file or a Plasma wallpaper package directory
/// (`<dir>/contents/images/<largest>.{jpg,png,webp}`).
Future<String?> _resolveImageOrPackageDir(String path) async {
  if (await _fileExists(File(path))) return path;
  final Directory imagesDir = Directory('$path/contents/images');
  try {
    if (!await imagesDir.exists()) return null;
    File? best;
    int bestSize = -1;
    await for (final FileSystemEntity entity in imagesDir.list()) {
      if (entity is! File) continue;
      final String lower = entity.path.toLowerCase();
      if (!lower.endsWith('.jpg') &&
          !lower.endsWith('.jpeg') &&
          !lower.endsWith('.png') &&
          !lower.endsWith('.webp')) {
        continue;
      }
      final int size = await entity.length();
      if (size > bestSize) {
        bestSize = size;
        best = entity;
      }
    }
    return best?.path;
  } on Object {
    return null;
  }
}

Future<String?> _readGsettingsWallpaper(
  String schema,
  List<String> keys, {
  String home = '',
}) async {
  for (final String key in keys) {
    final String? out = await _runCommand('gsettings', <String>[
      'get',
      schema,
      key,
    ]);
    if (out == null) continue;
    final String? path = normalizeLocalImagePath(out, home: home);
    if (path != null && await _fileExists(File(path))) return path;
  }
  return null;
}

Future<String?> _readXfceWallpaper(String home) async {
  final String? props = await _runCommand('xfconf-query', const <String>[
    '-c',
    'xfce4-desktop',
    '-l',
  ]);
  if (props == null) return null;
  for (final String prop in props.split('\n')) {
    final String trimmed = prop.trim();
    if (!trimmed.endsWith('/last-image')) continue;
    final String? out = await _runCommand('xfconf-query', <String>[
      '-c',
      'xfce4-desktop',
      '-p',
      trimmed,
    ]);
    if (out == null) continue;
    final String? path = normalizeLocalImagePath(out, home: home);
    if (path != null && await _fileExists(File(path))) return path;
  }
  return null;
}

Future<String?> _readSwwwWallpaper(String home) async {
  final String? out = await _runCommand('swww', const <String>['query']);
  if (out == null) return null;
  final String? path = parseSwwwQueryOutput(out, home: home);
  return path != null && await _fileExists(File(path)) ? path : null;
}

Future<String?> _readHyprpaperWallpaper(String configHome, String home) async {
  final File file = File('$configHome/hypr/hyprpaper.conf');
  if (!await _fileExists(file)) return null;
  try {
    final String? path = parseHyprpaperConfig(
      await file.readAsString(),
      home: home,
    );
    return path != null && await _fileExists(File(path)) ? path : null;
  } on Object {
    return null;
  }
}

Future<String?> _readFehWallpaper(String home) async {
  final File file = File('$home/.fehbg');
  if (!await _fileExists(file)) return null;
  try {
    final String? path = parseFehbgContent(
      await file.readAsString(),
      home: home,
    );
    return path != null && await _fileExists(File(path)) ? path : null;
  } on Object {
    return null;
  }
}

Future<bool> _fileExists(File file) async {
  try {
    return await file.exists();
  } on Object {
    return false;
  }
}

/// Runs [executable] with [args], capturing up to [_maxStdoutBytes] of stdout
/// and killing the subprocess if it exceeds [_commandTimeout].
Future<String?> _runCommand(String executable, List<String> args) async {
  Process? process;
  Timer? timer;
  bool timedOut = false;
  try {
    process = await Process.start(executable, args);
    timer = Timer(_commandTimeout, () {
      timedOut = true;
      process?.kill(ProcessSignal.sigkill);
    });
    final List<int> bytes = <int>[];
    final Future<void> stdoutDone = process.stdout.forEach((List<int> chunk) {
      if (bytes.length < _maxStdoutBytes) {
        final int remaining = _maxStdoutBytes - bytes.length;
        bytes.addAll(
          chunk.length <= remaining ? chunk : chunk.sublist(0, remaining),
        );
      }
    });
    final Future<void> stderrDone = process.stderr.drain<void>();
    final int code = await process.exitCode;
    await Future.wait<void>(<Future<void>>[stdoutDone, stderrDone]);
    if (timedOut || code != 0) return null;
    final String text = utf8.decode(bytes, allowMalformed: true).trim();
    return text.isEmpty ? null : text;
  } on Object {
    process?.kill(ProcessSignal.sigkill);
    return null;
  } finally {
    timer?.cancel();
  }
}
