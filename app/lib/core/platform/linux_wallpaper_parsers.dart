/// Pure parsers for Linux desktop wallpaper configs and XDG Desktop Portal
/// `org.freedesktop.appearance.accent-color` output.
///
/// Split from `linux_wallpaper.dart` so every file stays well below the §3.8
/// 300-line soft limit and pure parsing stays directly unit-testable without
/// touching the filesystem or spawning OS tools.
library;

/// Normalizes a `file://...` URI or quoted path from Linux desktop configs.
String? normalizeLocalImagePath(String raw, {String home = ''}) {
  String value = raw.trim();
  if (value.isEmpty) return null;
  if ((value.startsWith("'") && value.endsWith("'")) ||
      (value.startsWith('"') && value.endsWith('"'))) {
    value = value.substring(1, value.length - 1).trim();
  }
  if (value.startsWith('file://')) {
    try {
      value = Uri.parse(value).toFilePath();
    } on Object {
      value = Uri.decodeFull(value.substring('file://'.length));
    }
  }
  if (value.startsWith('~/') && home.isNotEmpty) {
    value = '$home/${value.substring(2)}';
  }
  return value.isEmpty ? null : value;
}

/// Extracts the active desktop wallpaper `Image=...` entry from KDE Plasma's
/// `plasma-org.kde.plasma.desktop-appletsrc`, preferring `[Wallpaper][...][General]`
/// sections over unrelated plugin entries (e.g. panels) and falling back to the
/// first `Image=` entry if no wallpaper section header matches.
String? parseKdePlasmaWallpaperConfig(String content, {String home = ''}) {
  String? fallback;
  bool inWallpaperGeneral = false;
  for (final String rawLine in content.split('\n')) {
    final String line = rawLine.trim();
    if (line.isEmpty) continue;
    if (line.startsWith('[') && line.endsWith(']')) {
      inWallpaperGeneral =
          line.contains('[Wallpaper]') && line.endsWith('[General]');
      continue;
    }
    if (!line.startsWith('Image=')) continue;
    final String? candidate = normalizeLocalImagePath(
      line.substring('Image='.length),
      home: home,
    );
    if (candidate == null) continue;
    if (inWallpaperGeneral) return candidate;
    fallback ??= candidate;
  }
  return fallback;
}

/// Extracts a wallpaper path from `hyprpaper.conf` (`wallpaper = ...` or `preload = ...`).
String? parseHyprpaperConfig(String content, {String home = ''}) {
  String? preload;
  for (final String rawLine in content.split('\n')) {
    final String line = rawLine.trim();
    if (line.isEmpty || line.startsWith('#')) continue;
    if (line.startsWith('wallpaper')) {
      final int eq = line.indexOf('=');
      if (eq < 0) continue;
      final String rhs = line.substring(eq + 1).trim();
      final int comma = rhs.indexOf(',');
      final String rawPath = comma >= 0 ? rhs.substring(comma + 1) : rhs;
      final String? path = normalizeLocalImagePath(rawPath, home: home);
      if (path != null) return path;
    } else if (preload == null && line.startsWith('preload')) {
      final int eq = line.indexOf('=');
      if (eq < 0) continue;
      preload = normalizeLocalImagePath(line.substring(eq + 1), home: home);
    }
  }
  return preload;
}

/// Extracts a wallpaper path from `swww query` output.
String? parseSwwwQueryOutput(String output, {String home = ''}) {
  final RegExpMatch? match = RegExp(
    r'image:\s*(.+)$',
    multiLine: true,
  ).firstMatch(output);
  if (match == null) return null;
  return normalizeLocalImagePath(match.group(1)!, home: home);
}

/// Extracts a wallpaper path from `~/.fehbg`.
String? parseFehbgContent(String content, {String home = ''}) {
  final RegExpMatch? match = RegExp(r'''(['"])([^'"]+)\1''')
      .firstMatch(content);
  if (match == null) return null;
  return normalizeLocalImagePath(match.group(2)!, home: home);
}

/// Parses `gdbus` output for `org.freedesktop.appearance.accent-color`,
/// e.g. `(<<(0.239, 0.682, 0.913)>>,)`, including scientific notation, into `0xRRGGBB`.
int? parsePortalAccentColorOutput(String output) {
  const String num = r'[0-9]*\.?[0-9]+(?:[eE][+-]?[0-9]+)?';
  final RegExpMatch? match = RegExp(
    r'\(\s*(' + num + r')\s*,\s*(' + num + r')\s*,\s*(' + num + r')\s*\)',
  ).firstMatch(output);
  if (match == null) return null;
  final double? r = double.tryParse(match.group(1)!);
  final double? g = double.tryParse(match.group(2)!);
  final double? b = double.tryParse(match.group(3)!);
  if (r == null || g == null || b == null) return null;
  if (r < 0 || r > 1 || g < 0 || g > 1 || b < 0 || b > 1) return null;
  final int ri = (r * 255.0).round().clamp(0, 255);
  final int gi = (g * 255.0).round().clamp(0, 255);
  final int bi = (b * 255.0).round().clamp(0, 255);
  return (ri << 16) | (gi << 8) | bi;
}
