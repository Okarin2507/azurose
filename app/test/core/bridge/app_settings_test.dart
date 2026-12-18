/// Settings model helpers: defaults and `copyWith` for fields Settings never shows.
library;

import 'package:azurose/core/bridge/app_settings.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('ytmVideoAutoplay defaults off and round-trips through copyWith', () {
    final AppSettings defaults = AppSettings.defaults();
    expect(defaults.ytmVideoAutoplay, isFalse);

    final AppSettings autoplay = defaults.copyWith(ytmVideoAutoplay: true);
    expect(autoplay.ytmVideoAutoplay, isTrue);
    expect(autoplay, isNot(defaults));
    expect(autoplay.copyWith(ytmVideoAutoplay: false), defaults);
  });
}
