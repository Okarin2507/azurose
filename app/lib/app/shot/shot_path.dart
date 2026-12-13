/// Path resolution for the shot-mode guard (WP4.5).
///
/// This is the Dart counterpart of the C++ `resolve_path` in
/// `app/linux/runner/main.cc`: a `realpath -m` equivalent that follows every
/// symlink (including dangling ones, by reading the link target), pops on `..`
/// *after* resolving the preceding components, appends missing components and
/// stops after 40 hops. It never creates or writes anything. The guard uses it
/// to prove that a shot run's app dir is not `~/.azurose`, inside it or above
/// it; the C++ guard performs the same check before `azurose_preinit` writes
/// anything.
library;

import 'dart:io';

/// Resolves [path] component by component; [cwd] is injectable for tests.
///
/// Throws [FormatException] on a symlink loop (more than 40 hops). A dangling
/// symlink resolves to its target, even when the target does not exist yet.
String resolveShotPath(String path, {String? cwd}) {
  final String base = cwd ?? Directory.current.path;
  final String absolute = path.startsWith('/')
      ? path
      : '${base.endsWith('/') ? base.substring(0, base.length - 1) : base}/$path';
  final List<String> queue = absolute
      .split('/')
      .where((String part) => part.isNotEmpty)
      .toList();
  String current = '/';
  int hops = 0;
  while (queue.isNotEmpty) {
    final String part = queue.removeAt(0);
    if (part == '.') {
      continue;
    }
    if (part == '..') {
      current = _parent(current);
      continue;
    }
    final String candidate = _join(current, part);
    if (_isLink(candidate)) {
      if (++hops > 40) {
        throw const FormatException('too many symbolic links');
      }
      final String target = Link(candidate).targetSync();
      if (target.startsWith('/')) {
        current = '/';
      }
      final List<String> targetParts = target
          .split('/')
          .where((String part) => part.isNotEmpty)
          .toList();
      queue.insertAll(0, targetParts);
      continue;
    }
    current = candidate;
  }
  return current;
}

bool _isLink(String path) {
  try {
    return FileSystemEntity.typeSync(path, followLinks: false) ==
        FileSystemEntityType.link;
  } on FileSystemException {
    return false;
  }
}

String _parent(String path) {
  if (path.isEmpty || path == '/') {
    return '/';
  }
  final int slash = path.lastIndexOf('/');
  return slash <= 0 ? '/' : path.substring(0, slash);
}

String _join(String base, String part) =>
    base == '/' ? '/$part' : '$base/$part';
