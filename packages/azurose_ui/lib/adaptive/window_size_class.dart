/// A Material 3 window size class, by window width.
///
/// The breakpoints are the Material 3 window size classes (and the ones in the
/// §3.6 layout table): compact below 600 dp, medium from 600 to 839 dp,
/// expanded from 840 to 1199 dp, large from 1200 to 1599 dp, extra-large from
/// 1600 dp. §3.6 groups large and extra-large, so both use the drawer.
enum WindowSizeClass {
  /// Under 600 dp: phone portrait, the desktop mini-player window.
  compact(maxWidth: 599, navigation: AdaptiveNavigation.bar),

  /// 600–839 dp: phone landscape, small windows.
  medium(maxWidth: 839, navigation: AdaptiveNavigation.rail),

  /// 840–1199 dp: the usual desktop window.
  expanded(maxWidth: 1199, navigation: AdaptiveNavigation.railWithLabels),

  /// 1200–1599 dp: a wide desktop window.
  large(maxWidth: 1599, navigation: AdaptiveNavigation.drawer),

  /// 1600 dp and up: a full-screen or very wide desktop window.
  extraLarge(maxWidth: double.infinity, navigation: AdaptiveNavigation.drawer);

  const WindowSizeClass({required this.maxWidth, required this.navigation});

  /// The largest width, in logical pixels, that still belongs to this class.
  final double maxWidth;

  /// The navigation component the §3.6 layout table uses in this class.
  final AdaptiveNavigation navigation;

  /// The class a window of [width] logical pixels belongs to.
  static WindowSizeClass fromWidth(double width) {
    for (final WindowSizeClass sizeClass in values) {
      if (width <= sizeClass.maxWidth) {
        return sizeClass;
      }
    }
    return extraLarge;
  }
}

/// The navigation component of a window size class (§3.6 layout table).
///
/// Every value maps to one official `material_ui` widget; the Expressive
/// navigation rail and bar are not shipped yet, so they are baseline M3 for
/// now (Expressive adoption table, `EXPRESSIVE_ADOPTION.md`).
enum AdaptiveNavigation {
  /// Compact windows: `NavigationBar` at the bottom of the screen.
  bar,

  /// Medium windows: `NavigationRail` with icons only.
  rail,

  /// Expanded windows: `NavigationRail` with icons and labels.
  railWithLabels,

  /// Large and extra-large windows: a standard, always visible
  /// `NavigationDrawer`.
  drawer,
}
