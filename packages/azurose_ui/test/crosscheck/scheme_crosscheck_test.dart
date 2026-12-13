import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/package_root.dart';

/// The roles `azurose-core` exposes on `MaterialScheme`, in Dart
/// `ColorScheme` naming.
Map<String, Color> _roles(ColorScheme scheme) => <String, Color>{
  'primary': scheme.primary,
  'on_primary': scheme.onPrimary,
  'primary_container': scheme.primaryContainer,
  'on_primary_container': scheme.onPrimaryContainer,
  'inverse_primary': scheme.inversePrimary,
  'secondary': scheme.secondary,
  'on_secondary': scheme.onSecondary,
  'secondary_container': scheme.secondaryContainer,
  'on_secondary_container': scheme.onSecondaryContainer,
  'tertiary': scheme.tertiary,
  'on_tertiary': scheme.onTertiary,
  'tertiary_container': scheme.tertiaryContainer,
  'on_tertiary_container': scheme.onTertiaryContainer,
  'error': scheme.error,
  'on_error': scheme.onError,
  'error_container': scheme.errorContainer,
  'on_error_container': scheme.onErrorContainer,
  'surface': scheme.surface,
  'surface_dim': scheme.surfaceDim,
  'surface_bright': scheme.surfaceBright,
  'surface_container_lowest': scheme.surfaceContainerLowest,
  'surface_container_low': scheme.surfaceContainerLow,
  'surface_container': scheme.surfaceContainer,
  'surface_container_high': scheme.surfaceContainerHigh,
  'surface_container_highest': scheme.surfaceContainerHighest,
  'on_surface': scheme.onSurface,
  'on_surface_variant': scheme.onSurfaceVariant,
  'outline': scheme.outline,
  'outline_variant': scheme.outlineVariant,
  'inverse_surface': scheme.inverseSurface,
  // The Material role `inverseOnSurface` is `onInverseSurface` in Flutter.
  'inverse_on_surface': scheme.onInverseSurface,
};

String _hex(Color color) {
  final int argb = color.toARGB32();
  return '#${(argb & 0xFFFFFF).toRadixString(16).padLeft(6, '0').toUpperCase()}';
}

/// Parses `#RRGGBB` into an opaque [Color].
Color _parseHex(String value) {
  expect(
    value,
    matches(RegExp(r'^#[0-9A-Fa-f]{6}$')),
    reason: 'bad colour $value',
  );
  return Color(0xFF000000 | int.parse(value.substring(1), radix: 16));
}

/// Compares Dart `ColorScheme.fromSeed` with the Rust `material_scheme` fixture.
///
/// Informative only, as WP4.4 asks: the two implementations can drift with a
/// `material_color_utilities` or `material-colors` upgrade, and the test must
/// never fail the build over it. It prints the differing roles so that a
/// reviewer can judge the drift. Re-generate the fixture from the repository
/// root with:
///
/// ```text
/// cargo run -q -p azurose-core --example scheme_roles_json \
///   > packages/azurose_ui/test/crosscheck/fixtures/rust_schemes.json
/// ```
void main() {
  test('Dart fromSeed against the Rust material_scheme fixture', () {
    final File fixture = File(
      '${resolvePackageRoot().path}/test/crosscheck/fixtures/rust_schemes.json',
    );
    expect(
      fixture.existsSync(),
      isTrue,
      reason: 'regenerate the fixture (see the test doc)',
    );

    final Map<String, dynamic> document =
        jsonDecode(fixture.readAsStringSync()) as Map<String, dynamic>;
    final List<dynamic> cases = document['cases'] as List<dynamic>;

    expect(document['variant'], 'tonalSpot');
    expect(cases, isNotEmpty);

    final Map<String, int> differingRoleCounts = <String, int>{};
    final Set<String> rolesMissingFromDart = <String>{};
    int differingCases = 0;

    for (final dynamic entry in cases) {
      final Map<String, dynamic> fixtureCase = entry as Map<String, dynamic>;
      final String seed = fixtureCase['seed'] as String;
      final bool dark = fixtureCase['dark'] as bool;
      final Map<String, dynamic> rustRoles =
          fixtureCase['roles'] as Map<String, dynamic>;

      final ColorScheme dartScheme = ColorScheme.fromSeed(
        seedColor: _parseHex(seed),
        brightness: dark ? Brightness.dark : Brightness.light,
        dynamicSchemeVariant: DynamicSchemeVariant.tonalSpot,
      );
      final Map<String, Color> dartRoles = _roles(dartScheme);

      final List<String> differing = <String>[];
      for (final String role in rustRoles.keys) {
        final Color? dartRole = dartRoles[role];
        if (dartRole == null) {
          // A role this ColorScheme no longer has: report it, never fail.
          rolesMissingFromDart.add(role);
          continue;
        }
        final String rustHex = rustRoles[role] as String;
        final String dartHex = _hex(dartRole);
        if (rustHex.toUpperCase() != dartHex) {
          differing.add('$role: rust $rustHex, dart $dartHex');
          differingRoleCounts.update(
            role,
            (int count) => count + 1,
            ifAbsent: () => 1,
          );
        }
      }

      if (differing.isEmpty) {
        debugPrint(
          '$seed ${dark ? 'dark  ' : 'light '}: all ${rustRoles.length} roles match',
        );
      } else {
        differingCases++;
        debugPrint(
          '$seed ${dark ? 'dark  ' : 'light '}: '
          '${differing.length}/${rustRoles.length} roles differ',
        );
        for (final String line in differing) {
          debugPrint('    $line');
        }
      }
    }

    // The comparison is not an assertion; this summary is the deliverable.
    if (rolesMissingFromDart.isNotEmpty) {
      debugPrint(
        'summary: roles missing from this Dart ColorScheme: '
        '${rolesMissingFromDart.join(', ')}',
      );
    }
    if (differingRoleCounts.isEmpty) {
      debugPrint('summary: Dart and Rust agree on every role of every case');
    } else {
      final List<MapEntry<String, int>> ranked =
          differingRoleCounts.entries.toList()..sort(
            (MapEntry<String, int> a, MapEntry<String, int> b) =>
                b.value.compareTo(a.value),
          );
      debugPrint(
        'summary: $differingCases/${cases.length} cases differ; '
        'roles: ${ranked.map((MapEntry<String, int> e) => '${e.key} (${e.value})').join(', ')}',
      );
    }
  });
}
