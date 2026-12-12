/// A Material 3 window size class, by window width.
///
/// The classes use exclusive upper bounds, so a window belongs to the first
/// class whose bound it is strictly below: compact under 600 dp, medium from
/// 600 dp, expanded from 840 dp, large from 1200 dp and extra-large from
/// 1600 dp. Fractional widths such as 599.5 dp are compact, not medium.
///
/// The navigation components are UX decision UX-D2: large and extra-large use
/// an extended navigation rail rather than a drawer, so the navigation column
/// stays one component across every desktop width.
enum WindowSizeClass {
  /// 0 ≤ width < 600 dp: phone portrait, the desktop mini-player window.
  compact(maxWidthExclusive: 600, navigation: AdaptiveNavigation.bar),

  /// 600 ≤ width < 840 dp: phone landscape, small windows.
  medium(maxWidthExclusive: 840, navigation: AdaptiveNavigation.rail),

  /// 840 ≤ width < 1200 dp: the usual desktop window.
  expanded(
    maxWidthExclusive: 1200,
    navigation: AdaptiveNavigation.railWithLabels,
  ),

  /// 1200 ≤ width < 1600 dp: a wide desktop window.
  large(maxWidthExclusive: 1600, navigation: AdaptiveNavigation.extendedRail),

  /// 1600 dp and up: a full-screen or very wide desktop window.
  extraLarge(
    maxWidthExclusive: double.infinity,
    navigation: AdaptiveNavigation.extendedRail,
  );

  const WindowSizeClass({
    required this.maxWidthExclusive,
    required this.navigation,
  });

  /// The first width, in logical pixels, that no longer belongs to this class.
  ///
  /// The bound is exclusive: a window is in this class when
  /// `width < maxWidthExclusive` and at or above the previous class's bound.
  final double maxWidthExclusive;

  /// The navigation component the layout uses in this class.
  final AdaptiveNavigation navigation;

  /// The class a window of [width] logical pixels belongs to.
  static WindowSizeClass fromWidth(double width) {
    for (final WindowSizeClass sizeClass in values) {
      if (width < sizeClass.maxWidthExclusive) {
        return sizeClass;
      }
    }
    return extraLarge;
  }
}

/// The navigation component of a window size class (UX decision UX-D2).
///
/// Every value maps to one official `material_ui` widget; the Expressive
/// navigation rail and bar are not shipped yet, so they are baseline M3 for
/// now (Expressive adoption table, `EXPRESSIVE_ADOPTION.md`).
enum AdaptiveNavigation {
  /// Compact windows: `NavigationBar` at the bottom of the screen.
  bar,

  /// Medium windows: `NavigationRail` that labels only the selected
  /// destination.
  rail,

  /// Expanded windows: `NavigationRail` that labels every destination.
  railWithLabels,

  /// Large and extra-large windows: the extended `NavigationRail`, which
  /// always shows every label.
  extendedRail,
}
