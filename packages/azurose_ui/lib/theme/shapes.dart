/// The official Material shape catalogue, re-exported by the theme layer.
///
/// Every shape is `material_ui`'s `MaterialShapes`; this package adds no
/// radii of its own (§3.6 rule 4: no hardcoded radii). Use a catalogue shape
/// through `MaterialShapeBorder`, for example on a cover image, instead of
/// picking a corner radius at a call site.
library;

export 'package:material_ui/material_ui.dart' show MaterialShapes;
