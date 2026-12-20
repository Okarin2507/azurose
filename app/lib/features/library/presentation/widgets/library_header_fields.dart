/// Pure field/label mappings shared by the desktop Library header.
///
/// Kept beside `desktop_library_header.dart` so that widget stays under the
/// D-33 size target; no widgets, no state, no providers (§3.8 rule 2).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/library/presentation/widgets/library_toolbar.dart';

/// Maps a sort field + direction to the bridge sort enum.
LibrarySort librarySortForField(LibrarySortField field, {required bool desc}) =>
    switch (field) {
      LibrarySortField.dateAdded =>
        desc ? LibrarySort.addedDesc : LibrarySort.addedAsc,
      LibrarySortField.name =>
        desc ? LibrarySort.nameDesc : LibrarySort.nameAsc,
      LibrarySortField.artist =>
        desc ? LibrarySort.artistDesc : LibrarySort.artistAsc,
      LibrarySortField.year =>
        desc ? LibrarySort.yearDesc : LibrarySort.yearAsc,
      LibrarySortField.lastPlayed =>
        desc ? LibrarySort.playedDesc : LibrarySort.playedAsc,
      LibrarySortField.playCount =>
        desc ? LibrarySort.playsDesc : LibrarySort.playsAsc,
    };

/// The field part of a bridge [LibrarySort].
LibrarySortField libraryFieldForSort(LibrarySort sort) => switch (sort) {
  LibrarySort.addedAsc || LibrarySort.addedDesc => LibrarySortField.dateAdded,
  LibrarySort.nameAsc || LibrarySort.nameDesc => LibrarySortField.name,
  LibrarySort.artistAsc || LibrarySort.artistDesc => LibrarySortField.artist,
  LibrarySort.yearAsc || LibrarySort.yearDesc => LibrarySortField.year,
  LibrarySort.playedAsc || LibrarySort.playedDesc => LibrarySortField.lastPlayed,
  LibrarySort.playsAsc || LibrarySort.playsDesc => LibrarySortField.playCount,
};

/// Whether [sort] runs descending.
bool librarySortDescending(LibrarySort sort) => switch (sort) {
  LibrarySort.addedDesc ||
  LibrarySort.nameDesc ||
  LibrarySort.artistDesc ||
  LibrarySort.yearDesc ||
  LibrarySort.playedDesc ||
  LibrarySort.playsDesc => true,
  _ => false,
};

/// Localised label of a sort field.
String librarySortFieldLabel(AppLocalizations l10n, LibrarySortField field) =>
    switch (field) {
      LibrarySortField.dateAdded => l10n.librarySortDateAdded,
      LibrarySortField.name => l10n.librarySortName,
      LibrarySortField.artist => l10n.librarySortArtist,
      LibrarySortField.year => l10n.librarySortYear,
      LibrarySortField.lastPlayed => l10n.librarySortLastPlayed,
      LibrarySortField.playCount => l10n.librarySortPlayCount,
    };

/// Localised label of one filter chip.
String libraryChipLabel(AppLocalizations l10n, LibraryToolbarChip chip) =>
    switch (chip) {
      LibraryToolbarChip.favorites => l10n.libraryFilterFavorites,
      LibraryToolbarChip.hiRes => l10n.libraryFilterHiRes,
      LibraryToolbarChip.lossless => l10n.libraryFilterLossless,
      LibraryToolbarChip.dsd => l10n.libraryFilterDsd,
      LibraryToolbarChip.recentlyAdded => l10n.libraryFilterRecentlyAdded,
    };
