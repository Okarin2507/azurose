/// The shot guard's path resolver (WP4.5): every symlink component is followed,
/// including dangling links, and `..` pops after resolution.
library;

import 'dart:io';

import 'package:azurose/app/shot/shot_path.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  late Directory tmp;
  late Directory home;
  late Directory azurose;

  setUp(() {
    tmp = Directory.systemTemp.createTempSync('azurose-shot-path');
    home = Directory('${tmp.path}/home')..createSync();
    azurose = Directory('${home.path}/.azurose')..createSync();
    // A relative symlink, the shape of the guard-bypass report.
    Link('${home.path}/lnk').createSync('.azurose');
    // A dangling absolute symlink into ~/.azurose/newdir.
    Link('${tmp.path}/dangling').createSync('${azurose.path}/newdir');
    // A two-link loop.
    Link('${tmp.path}/loop-a').createSync('${tmp.path}/loop-b');
    Link('${tmp.path}/loop-b').createSync('${tmp.path}/loop-a');
  });

  tearDown(() {
    if (tmp.existsSync()) {
      tmp.deleteSync(recursive: true);
    }
  });

  test('follows a symlink exposed by a collapsed ..', () {
    expect(
      resolveShotPath('${home.path}/missing/../lnk'),
      azurose.path,
      reason: 'the existing-prefix + lexical ../ code used to stop at home/lnk',
    );
  });

  test('follows a dangling symlink to its missing target', () {
    expect(resolveShotPath('${tmp.path}/dangling'), '${azurose.path}/newdir');
  });

  test('pops .. after resolving a symlink', () {
    expect(resolveShotPath('${home.path}/lnk/..'), home.path);
    expect(resolveShotPath('${home.path}/lnk/../other'), '${home.path}/other');
  });

  test('resolves a relative symlink against its own directory', () {
    expect(
      resolveShotPath('lnk/track.flac', cwd: home.path),
      '${azurose.path}/track.flac',
    );
  });

  test('keeps missing components and normalises . and ..', () {
    expect(resolveShotPath('${home.path}/a/./b/../c'), '${home.path}/a/c');
  });

  test('refuses a symlink loop', () {
    expect(
      () => resolveShotPath('${tmp.path}/loop-a'),
      throwsA(isA<FormatException>()),
    );
  });

  test('root .. stays at root', () {
    expect(resolveShotPath('/..'), '/');
  });
}
