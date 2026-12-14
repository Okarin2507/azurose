/// The tag editor feature (O5, WP5.6): reads one track's or one album's identity, edits tags and
/// dispatches `Tags::Save`. See the plan §3.8 vertical slice for the layering.
library;

export 'package:azurose/features/tag_editor/application/tag_editor_controller.dart';
export 'package:azurose/features/tag_editor/presentation/widgets/tag_editor_dialog.dart'
    show TagEditorSeed, showTagEditor;
