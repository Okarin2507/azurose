/// `docs/FLUTTER_MIGRATION_PLAN.md` §3.8 structure check for the Dart app.
///
/// Checked here:
///   - Dart rule 1 (import direction): `app -> features -> core / azurose_ui`; `core` never
///     imports `app` or `features`; a feature imports another feature only through that
///     feature's barrel `<feature>.dart`; only `core/bridge` imports `src/rust`. Every quoted
///     URI of an `import`/`export` directive is checked, including conditional
///     (`if (dart.library.io) '...'`), wrapped and same-line directives; comments are ignored.
///   - Dart rule 3 (file size): soft limit 300 lines (warned), hard limit 500 lines (fails).
///     Generated code is exempt.
///   - Dart rule 4 (naming), where mechanical: `snake_case.dart`; `presentation/pages/*`
///     ends in `_page.dart`; `presentation/sections/*` ends in `_section.dart`;
///     `application/*` ends in `_controller.dart`, `_notifier.dart` or `_state.dart` (pure
///     state and helpers, D-28).
///   - The §3.8 tree (file placement): only `main.dart` directly in `app/lib/`; `app/lib/` only
///     holds `app/`, `core/`, `features/` and `src/`; core code only in `bridge/`, `state/`,
///     `actions/`, `platform/`, `l10n/` or `util/`; feature code under
///     `features/<feature>/{application,presentation}` with only the `<feature>.dart` barrel at
///     its root; `presentation/` only holds `pages/`, `sections/`, `widgets/` and `layouts/`;
///     `src/` only holds the generated `rust/` bindings; `azurose_ui/lib/` only holds `theme/`,
///     `adaptive/`, `widgets/`, `icons/` and the `azurose_ui.dart` barrel.
///   - Dart rule 6 (package imports): no relative imports outside generated code.
///
/// Usage:
///   dart tools/lint/check_dart_imports.dart [--root DIR] [--allowlist FILE] [--strict]
///   dart tools/lint/check_dart_imports.dart --self-test
///
/// Prints every finding as `path:line: rule: message [detail: <detail>]` (paths relative to the
/// root). Exits 0 when only allowlisted findings remain, 1 on violations or stale allowlist
/// entries, 2 on bad usage.
///
/// `--strict` ignores the allowlist, for when a file is about to be fixed. The allowlist
/// (`tools/lint/dart_allowlist.txt`) records pre-existing findings so new ones fail CI:
///
///     <path> | <rule> | <detail> | <why it is allowed>
///
/// One entry per finding; comments start with `#`. An entry whose finding no longer exists is
/// stale and fails the check. Remove an entry when the finding is fixed.
library;

import 'dart:convert';
import 'dart:io';

const String _defaultAllowlist = 'tools/lint/dart_allowlist.txt';

/// The two checked source roots, relative to the repository root.
const List<String> _sourceRoots = <String>[
  'app/lib',
  'packages/azurose_ui/lib',
];

final RegExp _directiveKeywordPattern = RegExp(r'\b(import|export)\b');
final RegExp _quotedUriPattern = RegExp(r'''(['"])([^'"]*)\1''');
final RegExp _snakeCasePattern = RegExp(r'^[a-z0-9]+(?:_[a-z0-9]+)*\.dart$');
final RegExp _identifierCharPattern = RegExp(r'[\w$]');

/// Directory names §3.8 allows directly under each root.
const Set<String> _appLibDirectories = <String>{
  'app',
  'core',
  'features',
  'src',
};
const Set<String> _coreDirectories = <String>{
  'bridge',
  'state',
  'actions',
  'platform',
  'l10n',
  'util',
};
const Set<String> _featureDirectories = <String>{'application', 'presentation'};
const Set<String> _presentationDirectories = <String>{
  'pages',
  'sections',
  'widgets',
  'layouts',
};
const Set<String> _uiDirectories = <String>{
  'theme',
  'adaptive',
  'widgets',
  'icons',
  'scroll',
};

void main(List<String> arguments) {
  String root = _repositoryRoot();
  String? allowlistPath;
  bool strict = false;
  bool selfTest = false;

  for (var i = 0; i < arguments.length; i++) {
    final argument = arguments[i];
    switch (argument) {
      case '--root':
        root = _nextValue(arguments, ++i, '--root');
      case '--allowlist':
        allowlistPath = _nextValue(arguments, ++i, '--allowlist');
      case '--strict':
        strict = true;
      case '--self-test':
        selfTest = true;
      case '--help' || '-h':
        _printUsage();
        return;
      default:
        _failUsage('unknown argument: $argument');
    }
  }

  if (selfTest) {
    exitCode = _selfTest(File(Platform.script.toFilePath()).parent.path);
    return;
  }

  final absoluteRoot = Directory(root).absolute.path;
  final allowlist = _loadAllowlist(
    allowlistPath == null
        ? _join(absoluteRoot, _defaultAllowlist)
        : File(allowlistPath).absolute.path,
  );
  final report = _check(absoluteRoot, allowlist: allowlist, strict: strict);
  _printReport(report);
  exitCode = _exitCode(report);
}

int _exitCode(Report report) =>
    report.violations.isEmpty && report.stale.isEmpty ? 0 : 1;

/// A single finding. `detail` is the allowlist key below the path; it is stable.
final class Finding {
  const Finding({
    required this.path,
    required this.line,
    required this.rule,
    required this.detail,
    required this.message,
  });

  final String path;
  final int line;
  final String rule;
  final String detail;
  final String message;

  String get key => '$path|$rule|$detail';

  @override
  String toString() => '$path:$line: $rule: $message [detail: $detail]';
}

final class Report {
  Report(this.violations, this.allowed, this.warnings, this.stale);

  final List<Finding> violations;
  final List<Finding> allowed;
  final List<Finding> warnings;

  /// Allowlist keys with no matching finding (only populated outside `--strict`).
  final List<String> stale;
}

/// Runs all checks under [root] and returns the findings, sorted by path and line.
Report _check(
  String root, {
  required Map<String, String?> allowlist,
  bool strict = false,
}) {
  final violations = <Finding>[];
  final allowed = <Finding>[];
  final warnings = <Finding>[];
  final seenKeys = <String>{};

  void add(Finding finding) {
    seenKeys.add(finding.key);
    final reason = allowlist[finding.key];
    if (reason != null && !strict) {
      allowed.add(finding);
    } else {
      violations.add(finding);
    }
  }

  for (final rootRel in _sourceRoots) {
    final directory = Directory(_join(root, rootRel));
    if (!directory.existsSync()) {
      continue;
    }
    for (final file in _dartFiles(directory)) {
      final relative = _relative(root, file.path);
      if (_isGenerated(relative)) {
        continue;
      }
      final content = file.readAsStringSync();
      final lines = const LineSplitter().convert(content);
      _checkImports(relative, content, add);
      _checkFileSize(relative, lines.length, add, warnings);
      _checkNaming(relative, add);
      _checkPlacement(relative, add);
    }
  }

  int compare(Finding a, Finding b) {
    final byPath = a.path.compareTo(b.path);
    return byPath != 0 ? byPath : a.line.compareTo(b.line);
  }

  violations.sort(compare);
  allowed.sort(compare);
  warnings.sort(compare);
  final stale = strict
      ? <String>[]
      : (allowlist.keys.where((key) => !seenKeys.contains(key)).toList()
          ..sort());
  return Report(violations, allowed, warnings, stale);
}

void _checkImports(String path, String content, void Function(Finding) add) {
  final layer = _layerOf(path);
  final stripped = _stripComments(content);
  for (final directive in _directives(stripped)) {
    for (final match in _quotedUriPattern.allMatches(directive.text)) {
      final uri = match.group(2)!;
      final line = _lineAt(stripped, directive.start + match.start);

      if (!uri.contains(':')) {
        add(
          Finding(
            path: path,
            line: line,
            rule: 'package-import',
            detail: 'relative:$uri',
            message:
                'use a package: import instead of the relative "$uri" '
                '(§3.8 Dart rule 6)',
          ),
        );
        continue;
      }
      if (uri.startsWith('dart:')) {
        continue;
      }
      if (uri.startsWith('package:azurose/')) {
        _checkAppImport(path, layer, uri, line, add);
        continue;
      }
      if (uri.startsWith('package:azurose_ui/')) {
        // The theme package, the app and its features may all import it (app -> azurose_ui).
        continue;
      }
      // Every other package: import is an external dependency, allowed.
    }
  }
}

/// One `import` or `export` directive, from its keyword to its terminating `;` (or the end of the
/// file when the directive is malformed). `start` is its offset in the comment-stripped source.
final class _Directive {
  const _Directive(this.start, this.text);

  final int start;
  final String text;
}

/// Finds import/export directives, including wrapped ones and several on one line. Directives are
/// top-level, so a keyword is accepted only outside string literals and at the start of the file
/// or after a `;`/`}`.
Iterable<_Directive> _directives(String source) sync* {
  final code = _codePositions(source);
  for (final match in _directiveKeywordPattern.allMatches(source)) {
    if (!code[match.start]) {
      continue;
    }
    var before = match.start - 1;
    while (before >= 0 && _isWhitespace(source[before])) {
      before--;
    }
    if (before >= 0 && source[before] != ';' && source[before] != '}') {
      continue;
    }

    var end = match.end;
    String? quote;
    while (end < source.length) {
      final char = source[end];
      if (quote == null) {
        if (char == ';') {
          break;
        }
        if (char == "'" || char == '"') {
          quote = char;
        }
      } else if (char == '\\') {
        // Skip the escaped character so a quote inside the URI cannot end the directive.
        end++;
      } else if (char == quote) {
        quote = null;
      }
      end++;
    }
    yield _Directive(match.start, source.substring(match.start, end));
  }
}

/// Marks every byte that is outside a string literal, so a keyword inside a string cannot be
/// mistaken for a directive.
List<bool> _codePositions(String source) {
  final code = List<bool>.filled(source.length, true);
  var i = 0;
  while (i < source.length) {
    final char = source[i];
    if (char == "'" || char == '"') {
      final end = _stringEnd(source, i);
      for (var j = i; j < end; j++) {
        code[j] = false;
      }
      i = end;
      continue;
    }
    i++;
  }
  return code;
}

/// Blanks out Dart comments while keeping every byte offset and newline in place, so line numbers
/// and directive offsets stay valid. String literals are copied through untouched (a `//` inside
/// a string is not a comment), and block comments nest as in Dart.
String _stripComments(String source) {
  final out = StringBuffer();
  var i = 0;
  while (i < source.length) {
    final char = source[i];
    final next = i + 1 < source.length ? source[i + 1] : '';

    if (char == '/' && next == '/') {
      while (i < source.length && source[i] != '\n') {
        out.write(' ');
        i++;
      }
      continue;
    }

    if (char == '/' && next == '*') {
      var depth = 1;
      out.write('  ');
      i += 2;
      while (i < source.length && depth > 0) {
        if (source[i] == '/' && i + 1 < source.length && source[i + 1] == '*') {
          depth++;
          out.write('  ');
          i += 2;
        } else if (source[i] == '*' &&
            i + 1 < source.length &&
            source[i + 1] == '/') {
          depth--;
          out.write('  ');
          i += 2;
        } else {
          out.write(source[i] == '\n' ? '\n' : ' ');
          i++;
        }
      }
      continue;
    }

    if (char == "'" || char == '"') {
      final end = _stringEnd(source, i);
      out.write(source.substring(i, end));
      i = end;
      continue;
    }

    out.write(char);
    i++;
  }
  return out.toString();
}

/// The index just past the string literal that starts at [quoteIndex].
int _stringEnd(String source, int quoteIndex) {
  final quote = source[quoteIndex];
  final triple =
      quoteIndex + 2 < source.length &&
      source[quoteIndex + 1] == quote &&
      source[quoteIndex + 2] == quote;
  final delimiter = triple ? '$quote$quote$quote' : quote;
  final raw = _isRawString(source, quoteIndex);
  var i = quoteIndex + delimiter.length;
  while (i < source.length) {
    if (!raw && source[i] == '\\' && i + 1 < source.length) {
      i += 2;
      continue;
    }
    if (source.startsWith(delimiter, i)) {
      return i + delimiter.length;
    }
    i++;
  }
  return source.length;
}

bool _isRawString(String source, int quoteIndex) {
  if (quoteIndex == 0 || source[quoteIndex - 1] != 'r') {
    return false;
  }
  if (quoteIndex == 1) {
    return true;
  }
  return !_identifierCharPattern.hasMatch(source[quoteIndex - 2]);
}

bool _isWhitespace(String char) =>
    char == ' ' ||
    char == '\t' ||
    char == '\r' ||
    char == '\n' ||
    char == '\f' ||
    char == '\v';

int _lineAt(String source, int index) {
  var line = 1;
  final end = index < source.length ? index : source.length;
  for (var i = 0; i < end; i++) {
    if (source[i] == '\n') {
      line++;
    }
  }
  return line;
}

void _checkAppImport(
  String path,
  String layer,
  String uri,
  int line,
  void Function(Finding) add,
) {
  final target = uri.substring('package:azurose/'.length);

  if (layer == 'ui') {
    add(
      Finding(
        path: path,
        line: line,
        rule: 'import-direction',
        detail: 'ui-app:$uri',
        message:
            'azurose_ui must not import the app: the dependency direction is '
            'app -> azurose_ui (§3.8 Dart rule 1)',
      ),
    );
    return;
  }

  if (target.startsWith('src/rust/')) {
    if (!path.startsWith('app/lib/core/bridge/')) {
      add(
        Finding(
          path: path,
          line: line,
          rule: 'import-direction',
          detail: 'rust:$uri',
          message:
              'only core/bridge imports src/rust, through its typed wrappers '
              '(§3.8 Dart rule 1)',
        ),
      );
    }
    return;
  }

  if (target.startsWith('app/') || target == 'main.dart') {
    if (layer != 'app') {
      add(
        Finding(
          path: path,
          line: line,
          rule: 'import-direction',
          detail: 'app:$uri',
          message:
              'only app/ may import app/; the direction is app -> features -> '
              'core (§3.8 Dart rule 1)',
        ),
      );
    }
    return;
  }

  if (target.startsWith('core/')) {
    return;
  }

  if (target.startsWith('features/')) {
    final parts = target.split('/');
    if (parts.length < 2) {
      return;
    }
    final feature = parts[1];
    if (layer == 'app') {
      return;
    }
    if (layer == 'core') {
      add(
        Finding(
          path: path,
          line: line,
          rule: 'import-direction',
          detail: 'core-features:$uri',
          message:
              'core must not import features; the direction is app -> features '
              '-> core (§3.8 Dart rule 1)',
        ),
      );
      return;
    }
    if (layer == 'feature:$feature') {
      return;
    }
    if (target == 'features/$feature/$feature.dart') {
      return;
    }
    add(
      Finding(
        path: path,
        line: line,
        rule: 'import-direction',
        detail: 'cross-feature:$uri',
        message:
            'a feature imports another feature only through its barrel '
            'features/$feature/$feature.dart (§3.8 Dart rule 1)',
      ),
    );
    return;
  }

  add(
    Finding(
      path: path,
      line: line,
      rule: 'import-direction',
      detail: 'unknown:$uri',
      message:
          'unknown app layer in import "$uri"; add it to the §3.8 layout and '
          'to tools/lint/check_dart_imports.dart',
    ),
  );
}

void _checkFileSize(
  String path,
  int lines,
  void Function(Finding) add,
  List<Finding> warnings,
) {
  if (lines > 500) {
    add(
      Finding(
        path: path,
        line: 1,
        rule: 'file-size',
        detail: 'hard',
        message:
            '$lines lines exceeds the 500-line hard limit (§3.8 Dart rule 3); '
            'split the file',
      ),
    );
  } else if (lines > 300) {
    warnings.add(
      Finding(
        path: path,
        line: 1,
        rule: 'file-size',
        detail: 'soft',
        message:
            '$lines lines exceeds the 300-line soft limit (§3.8 Dart rule 3); '
            'consider splitting it when you next touch it',
      ),
    );
  }
}

void _checkNaming(String path, void Function(Finding) add) {
  final name = path.split('/').last;

  if (!_snakeCasePattern.hasMatch(name)) {
    add(
      Finding(
        path: path,
        line: 1,
        rule: 'naming',
        detail: 'snake-case',
        message: 'file name "$name" must be snake_case.dart (§3.8 Dart rule 4)',
      ),
    );
  }
  if (path.contains('/presentation/pages/') && !name.endsWith('_page.dart')) {
    add(
      Finding(
        path: path,
        line: 1,
        rule: 'naming',
        detail: 'page-suffix',
        message:
            'files in presentation/pages/ must end in _page.dart '
            '(§3.8 Dart rule 4)',
      ),
    );
  }
  if (path.contains('/presentation/sections/') &&
      !name.endsWith('_section.dart')) {
    add(
      Finding(
        path: path,
        line: 1,
        rule: 'naming',
        detail: 'section-suffix',
        message:
            'files in presentation/sections/ must end in _section.dart '
            '(§3.8 Dart rule 4)',
      ),
    );
  }
  if (path.startsWith('app/lib/features/') &&
      path.contains('/application/') &&
      !name.endsWith('_controller.dart') &&
      !name.endsWith('_notifier.dart') &&
      !name.endsWith('_state.dart')) {
    add(
      Finding(
        path: path,
        line: 1,
        rule: 'naming',
        detail: 'application-suffix',
        message:
            'files in application/ must end in _controller.dart, '
            '_notifier.dart or _state.dart (§3.8 Dart rule 4)',
      ),
    );
  }
}

/// The §3.8 tree, as far as it is mechanical. A Dart file at a layer root is reachable from every
/// layer and would escape the import-direction rules above, so each root only allows the
/// directories §3.8 names, plus its barrel (or `main.dart`).
void _checkPlacement(String path, void Function(Finding) add) {
  final parts = path.split('/');

  void flag(String detail, String message) {
    add(
      Finding(
        path: path,
        line: 1,
        rule: 'file-placement',
        detail: detail,
        message: message,
      ),
    );
  }

  if (path == 'app/lib/main.dart') {
    return;
  }

  if (path.startsWith('app/lib/')) {
    final top = parts[2];
    if (!_appLibDirectories.contains(top)) {
      flag(
        'app-root:$top',
        'app/lib/ only holds main.dart and the app/, core/, features/ and src/ '
            'directories (§3.8 Dart app layout); move $top under one of them',
      );
      return;
    }
    switch (top) {
      case 'core':
        _checkCorePlacement(parts, flag);
      case 'features':
        _checkFeaturePlacement(parts, flag);
      case 'src':
        _checkSrcPlacement(parts, flag);
    }
    return;
  }

  if (path.startsWith('packages/azurose_ui/lib/')) {
    if (parts.length == 4) {
      if (parts[3] != 'azurose_ui.dart') {
        flag(
          'ui-root:${parts[3]}',
          'only azurose_ui.dart may sit directly in packages/azurose_ui/lib/ '
              '(§3.8 package layout); move ${parts[3]} into theme/, adaptive/, '
              'widgets/, icons/ or scroll/',
        );
      }
      return;
    }
    final directory = parts[3];
    if (!_uiDirectories.contains(directory)) {
      flag(
        'ui-dir:$directory',
        'packages/azurose_ui/lib/ only holds theme/, adaptive/, widgets/, '
            'icons/ and scroll/ (§3.8 package layout), not $directory/',
      );
    }
  }
}

void _checkCorePlacement(
  List<String> parts,
  void Function(String, String) flag,
) {
  if (parts.length == 4) {
    flag(
      'core-root:${parts[3]}',
      'core/ code lives in bridge/, state/, actions/, platform/, l10n/ or '
          'util/ (§3.8 Dart app layout), not directly in core/',
    );
    return;
  }
  final directory = parts[3];
  if (!_coreDirectories.contains(directory)) {
    flag(
      'core-dir:$directory',
      'core/ code lives in bridge/, state/, actions/, platform/, l10n/ or '
          'util/ (§3.8 Dart app layout), not $directory/',
    );
  }
}

void _checkSrcPlacement(
  List<String> parts,
  void Function(String, String) flag,
) {
  if (parts.length == 4) {
    flag(
      'src-root:${parts[3]}',
      'app/lib/src/ only holds the generated rust/ bindings (§3.8); move '
          '${parts[3]} elsewhere',
    );
    return;
  }
  if (parts[3] != 'rust') {
    flag(
      'src-dir:${parts[3]}',
      'app/lib/src/ only holds the generated rust/ bindings (§3.8); move '
          '${parts[3]}/ elsewhere',
    );
  }
}

void _checkFeaturePlacement(
  List<String> parts,
  void Function(String, String) flag,
) {
  if (parts.length == 4) {
    flag(
      'features-root:${parts[3]}',
      'app/lib/features/ holds one directory per feature (§3.8); '
          '${parts[3]} must live in features/<feature>/',
    );
    return;
  }

  final feature = parts[3];
  if (parts.length == 5) {
    final name = parts[4];
    if (name != '$feature.dart') {
      flag(
        'feature-root:$name',
        'the only Dart file directly in features/$feature/ is its barrel '
            '$feature.dart (§3.8); move $name into application/ or presentation/',
      );
    }
    return;
  }

  final directory = parts[4];
  if (!_featureDirectories.contains(directory)) {
    flag(
      'feature-dir:$directory',
      'features/$feature/ only holds application/ and presentation/, plus its '
          '$feature.dart barrel and README.md (§3.8); move $directory/ under '
          'one of them',
    );
    return;
  }

  if (directory != 'presentation') {
    return;
  }
  if (parts.length == 6) {
    flag(
      'presentation-root:${parts[5]}',
      'presentation/ only holds pages/, sections/, widgets/ and layouts/ '
          '(§3.8); move ${parts[5]} into one of them',
    );
    return;
  }
  final presentationDirectory = parts[5];
  if (!_presentationDirectories.contains(presentationDirectory)) {
    flag(
      'presentation-dir:$presentationDirectory',
      'presentation/ only holds pages/, sections/, widgets/ and layouts/ '
          '(§3.8); move $presentationDirectory/ under one of them',
    );
  }
}

/// `app`, `core`, `feature:<name>`, `ui`, `generated` or `other`.
String _layerOf(String path) {
  if (path == 'app/lib/main.dart' || path.startsWith('app/lib/app/')) {
    return 'app';
  }
  if (path.startsWith('app/lib/core/')) {
    return 'core';
  }
  if (path.startsWith('app/lib/features/')) {
    final rest = path.substring('app/lib/features/'.length);
    final slash = rest.indexOf('/');
    return slash < 0 ? 'other' : 'feature:${rest.substring(0, slash)}';
  }
  if (path.startsWith('app/lib/src/rust/')) {
    return 'generated';
  }
  if (path.startsWith('packages/azurose_ui/lib/')) {
    return 'ui';
  }
  return 'other';
}

/// Generated code is never edited by hand and is exempt from §3.8.
bool _isGenerated(String path) {
  return path.startsWith('app/lib/src/rust/') ||
      path.startsWith('app/lib/core/l10n/gen/') ||
      path.endsWith('.g.dart') ||
      path.endsWith('.freezed.dart');
}

Iterable<File> _dartFiles(Directory directory) sync* {
  for (final entity in directory.listSync(
    recursive: true,
    followLinks: false,
  )) {
    if (entity is File && entity.path.endsWith('.dart')) {
      yield entity;
    }
  }
}

Map<String, String?> _loadAllowlist(String path) {
  final file = File(path);
  if (!file.existsSync()) {
    return <String, String?>{};
  }
  final entries = <String, String?>{};
  final lines = file.readAsLinesSync();
  for (var i = 0; i < lines.length; i++) {
    final line = lines[i].trim();
    if (line.isEmpty || line.startsWith('#')) {
      continue;
    }
    final fields = line.split('|').map((field) => field.trim()).toList();
    if (fields.length < 3) {
      _fail(
        2,
        '$path:${i + 1}: expected <path> | <rule> | <detail> | <why>, '
        'got "$line"',
      );
    }
    final key = '${fields[0]}|${fields[1]}|${fields[2]}';
    final reason = fields.length > 3
        ? fields.sublist(3).join('|').trim()
        : 'no reason given';
    entries[key] = reason;
  }
  return entries;
}

void _printReport(Report report) {
  for (final warning in report.warnings) {
    stdout.writeln('warning: $warning');
  }
  for (final finding in report.allowed) {
    stdout.writeln(
      'allowlisted: $finding '
      '(fix it and drop its tools/lint/dart_allowlist.txt entry)',
    );
  }
  for (final finding in report.violations) {
    stdout.writeln('$finding');
  }
  for (final key in report.stale) {
    stdout.writeln(
      'allowlist-stale: $key\n'
      '  no finding matches this tools/lint/dart_allowlist.txt entry; '
      'remove it',
    );
  }
  final summary =
      'check_dart_imports: ${report.violations.length} violation(s), '
      '${report.allowed.length} allowlisted, ${report.warnings.length} '
      'warning(s), ${report.stale.length} stale allowlist entry/entries';
  if (_exitCode(report) == 0) {
    stdout.writeln('$summary - OK');
  } else {
    stdout.writeln('$summary - FAILED');
  }
}

int _selfTest(String toolsLintDir) {
  var failures = 0;

  void expect(String name, bool condition, [String? detail]) {
    if (condition) {
      stdout.writeln('  ok   $name');
    } else {
      failures++;
      stdout.writeln('  FAIL $name${detail == null ? '' : ' ($detail)'}');
    }
  }

  bool sameKeys(Set<String> actual, Set<String> expected) =>
      actual.length == expected.length && actual.containsAll(expected);

  stdout.writeln('check_dart_imports --self-test');
  final fixtureRoot = _join(toolsLintDir, 'test/fixtures/dart_imports');
  final emptyAllowlist = <String, String?>{};

  final clean = _check(_join(fixtureRoot, 'clean'), allowlist: emptyAllowlist);
  expect(
    'clean fixture has no violations',
    clean.violations.isEmpty,
    clean.violations.join('; '),
  );

  final dirty = _check(
    _join(fixtureRoot, 'violations'),
    allowlist: emptyAllowlist,
  );
  final expected = <String>{
    'app/lib/core/state/bad.dart|import-direction|'
        'core-features:package:azurose/features/library/library.dart',
    'app/lib/core/state/bad.dart|package-import|relative:../util/format.dart',
    'app/lib/features/library/presentation/widgets/album_card.dart|'
        'import-direction|cross-feature:'
        'package:azurose/features/player/application/player_controller.dart',
    'app/lib/features/library/presentation/widgets/album_card.dart|'
        'import-direction|rust:package:azurose/src/rust/api/engine.dart',
    'app/lib/core/util/conditional.dart|import-direction|'
        'core-features:package:azurose/features/player/player.dart',
    'app/lib/core/util/wrapped.dart|import-direction|'
        'core-features:package:azurose/features/library/library.dart',
    'app/lib/core/util/wrapped.dart|package-import|relative:format.dart',
    'app/lib/core/util/wrapped.dart|package-import|relative:second.dart',
    'app/lib/core/util/exported.dart|package-import|relative:../util/format.dart',
    'app/lib/features/library/application/focus.dart|naming|application-suffix',
    'app/lib/features/library/presentation/pages/bad.dart|naming|page-suffix',
    'app/lib/features/library/presentation/sections/bad.dart|naming|'
        'section-suffix',
    'app/lib/features/library/presentation/widgets/Bad_Card.dart|naming|'
        'snake-case',
    'app/lib/loose.dart|file-placement|app-root:loose.dart',
    'app/lib/helpers/h.dart|file-placement|app-root:helpers',
    'app/lib/src/loose.dart|file-placement|src-root:loose.dart',
    'app/lib/features/loose.dart|file-placement|features-root:loose.dart',
    'app/lib/core/stray.dart|file-placement|core-root:stray.dart',
    'app/lib/core/widgets/x.dart|file-placement|core-dir:widgets',
    'app/lib/features/library/helpers.dart|file-placement|'
        'feature-root:helpers.dart',
    'app/lib/features/library/domain/y.dart|file-placement|feature-dir:domain',
    'app/lib/features/library/presentation/z.dart|file-placement|'
        'presentation-root:z.dart',
    'packages/azurose_ui/lib/misc.dart|file-placement|ui-root:misc.dart',
    'packages/azurose_ui/lib/components/c.dart|file-placement|'
        'ui-dir:components',
    'packages/azurose_ui/lib/theme/bad.dart|import-direction|'
        'ui-app:package:azurose/core/util/format.dart',
    'packages/azurose_ui/lib/theme/bad.dart|package-import|relative:color.dart',
  };
  final actual = dirty.violations.map((finding) => finding.key).toSet();
  expect(
    'violations fixture reports exactly the expected findings',
    sameKeys(actual, expected),
    'missing ${expected.difference(actual)}, unexpected '
        '${actual.difference(expected)}',
  );

  final allowed = _check(
    _join(fixtureRoot, 'violations'),
    allowlist: <String, String?>{
      'app/lib/core/state/bad.dart|import-direction|'
              'core-features:package:azurose/features/library/library.dart':
          'self-test',
    },
  );
  expect(
    'an allowlisted finding is reported separately',
    allowed.violations.length == dirty.violations.length - 1 &&
        allowed.allowed.length == 1 &&
        allowed.allowed.single.key ==
            'app/lib/core/state/bad.dart|import-direction|'
                'core-features:package:azurose/features/library/library.dart',
  );

  final strict = _check(
    _join(fixtureRoot, 'violations'),
    allowlist: <String, String?>{
      'app/lib/core/state/bad.dart|import-direction|'
              'core-features:package:azurose/features/library/library.dart':
          'self-test',
    },
    strict: true,
  );
  expect(
    '--strict ignores the allowlist',
    strict.violations.length == dirty.violations.length &&
        strict.allowed.isEmpty &&
        strict.stale.isEmpty,
  );

  final stale = _check(
    _join(fixtureRoot, 'violations'),
    allowlist: <String, String?>{
      'app/lib/loose.dart|file-placement|app-root:loose.dart': 'self-test',
      'app/lib/features/library/domain/y.dart|naming|snake-case': 'self-test',
    },
  );
  expect(
    'an allowlist entry with no finding is reported stale',
    stale.stale.length == 1 &&
        stale.stale.single ==
            'app/lib/features/library/domain/y.dart|naming|snake-case',
    stale.stale.join('; '),
  );
  expect('a stale allowlist entry fails the check', _exitCode(stale) == 1);

  final temp = Directory.systemTemp.createTempSync('azurose-dart-lint-');
  try {
    final feature = Directory(
      _join(temp.path, 'app/lib/features/example/presentation/pages'),
    )..createSync(recursive: true);
    File(_join(feature.path, 'long_page.dart'))
        .writeAsStringSync('// fixture\n' * 501);
    final soft = Directory(_join(temp.path, 'app/lib/core/util'))
      ..createSync(recursive: true);
    File(_join(soft.path, 'soft.dart')).writeAsStringSync('// fixture\n' * 301);

    final sized = _check(temp.path, allowlist: emptyAllowlist);
    expect(
      'a file over 500 lines fails',
      sized.violations.any(
        (finding) =>
            finding.path ==
                'app/lib/features/example/presentation/pages/long_page.dart' &&
            finding.rule == 'file-size' &&
            finding.detail == 'hard',
      ),
      sized.violations.join('; '),
    );
    expect(
      'a file over 300 lines only warns',
      sized.warnings.any(
            (finding) =>
                finding.path == 'app/lib/core/util/soft.dart' &&
                finding.rule == 'file-size',
          ) &&
          sized.violations.every(
            (finding) => finding.path != 'app/lib/core/util/soft.dart',
          ),
      sized.warnings.join('; '),
    );
  } finally {
    temp.deleteSync(recursive: true);
  }

  stdout.writeln(
    failures == 0
        ? 'check_dart_imports: self-test OK'
        : 'check_dart_imports: self-test FAILED',
  );
  return failures == 0 ? 0 : 1;
}

String _repositoryRoot() {
  // tools/lint/check_dart_imports.dart -> repository root.
  return File(Platform.script.toFilePath()).parent.parent.parent.path;
}

String _nextValue(List<String> arguments, int index, String flag) {
  if (index >= arguments.length) {
    _failUsage('$flag requires a value');
  }
  return arguments[index];
}

String _join(String first, String second) {
  final base = first.replaceAll(RegExp(r'[\\/]+$'), '');
  final tail = second.replaceAll(RegExp(r'^[\\/]+'), '');
  return '$base/$tail';
}

String _relative(String root, String path) {
  final normalizedRoot = _normalize(root);
  final normalizedPath = _normalize(path);
  final prefix = '$normalizedRoot/';
  return normalizedPath.startsWith(prefix)
      ? normalizedPath.substring(prefix.length)
      : normalizedPath;
}

String _normalize(String path) => path.replaceAll(r'\', '/');

Never _fail(int code, String message) {
  stderr.writeln('check_dart_imports: $message');
  exit(code);
}

Never _failUsage(String message) => _fail(2, message);

void _printUsage() {
  stdout.writeln(
    'Usage: dart tools/lint/check_dart_imports.dart [--root DIR] '
    '[--allowlist FILE] [--strict]\n'
    '       dart tools/lint/check_dart_imports.dart --self-test\n'
    '\n'
    'Checks the §3.8 Dart rules: import direction (rule 1), file size (rule 3), '
    'naming (rule 4)\nand package imports (rule 6). Generated code is exempt. '
    'Exit 0 clean, 1 violations.',
  );
}
