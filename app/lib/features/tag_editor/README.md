# Tag editor

**Purpose.** The O5 tag editor (UX_SPEC §4.11): edits Title, Artist, Album, Album artist, Year,
Track number, Disc number, cover and lyrics for one track or a whole album. Only changed fields
are written; the cover can be picked from a local image or removed, and closing with unsaved
edits asks "Discard your changes?" first.

**Routes.** None: a `Dialog` on Medium and up, `Dialog.fullscreen` on Compact, opened from the
track/album catalogues (`track.editTags`, `album.editTags`) and the full player overflow.

**Commands sent.** `Tags::Save` through the bridge's `saveTags` (paths + `TagEditDto`), with
`pickCoverImage` from the portal (the document picker on iOS) for the local cover.

**Events read.** `Tags::Saved` (folded into the projection store): the dialog lists per-file
failures under its fields and closes when every file was written.

**Selectors.** `tagEditorActionsProvider`, `projectionProvider` (`tagSaved` plus the current
sequence, so an old event never completes a new save).

**Structure.** `application/tag_editor_controller.dart` owns the bridge calls;
`presentation/widgets/tag_editor_dialog.dart` is the editor, its seed and its discard flow.
Strings live in `app_en.arb`; components are official Material only.
