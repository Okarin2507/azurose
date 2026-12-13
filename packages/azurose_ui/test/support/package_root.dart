import 'dart:convert';
import 'dart:io';

/// The `azurose_ui` package root, resolved independently of the process working
/// directory.
///
/// Fixture and tooling paths (`tool/symbols.txt`, `fonts/…`,
/// `test/crosscheck/fixtures/…`) are relative to this directory. The package
/// config that `flutter test` passes to the test process is the primary source;
/// walking up from [Directory.current] is the fallback, so the tests also work
/// when they are started from the package directory or the repository root.
Directory resolvePackageRoot() {
  final Directory? resolved = _fromPackageConfig() ?? _walkUp();
  if (resolved != null) {
    return resolved;
  }
  throw StateError(
    'Cannot find the azurose_ui package root from '
    '${Directory.current.path}. Run the tests with `flutter test` from '
    'packages/azurose_ui, or from a directory above it.',
  );
}

Directory? _fromPackageConfig() {
  const String argumentPrefix = '--packages=';
  for (final String argument in Platform.executableArguments) {
    if (!argument.startsWith(argumentPrefix)) {
      continue;
    }
    final File config = File(argument.substring(argumentPrefix.length));
    if (!config.existsSync()) {
      return null;
    }
    final Map<String, dynamic> document =
        jsonDecode(config.readAsStringSync()) as Map<String, dynamic>;
    for (final dynamic entry in document['packages'] as List<dynamic>) {
      final Map<String, dynamic> package = entry as Map<String, dynamic>;
      if (package['name'] != 'azurose_ui') {
        continue;
      }
      final Directory root = Directory.fromUri(
        config.absolute.uri.resolve(package['rootUri'] as String),
      );
      return _isPackageRoot(root) ? root : null;
    }
  }
  return null;
}

Directory? _walkUp() {
  Directory directory = Directory.current.absolute;
  while (true) {
    if (_isPackageRoot(directory)) {
      return directory;
    }
    final Directory nested = Directory('${directory.path}/packages/azurose_ui');
    if (_isPackageRoot(nested)) {
      return nested;
    }
    final Directory parent = directory.parent;
    if (parent.path == directory.path) {
      return null;
    }
    directory = parent;
  }
}

bool _isPackageRoot(Directory directory) {
  final File pubspec = File('${directory.path}/pubspec.yaml');
  if (!pubspec.existsSync()) {
    return false;
  }
  for (final String line in pubspec.readAsLinesSync()) {
    if (line.trim() == 'name: azurose_ui') {
      return true;
    }
  }
  return false;
}
