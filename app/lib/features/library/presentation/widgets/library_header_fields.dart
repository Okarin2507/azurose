/// Pure field/label mappings shared by the Library headers and toolbar.
///
/// Kept beside `desktop_library_header.dart` so widget files stay under the
/// §3.8 size target; no widgets, no state, no providers (§3.8 rule 2).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';

/// One of the five filter chips (UX-D10, UX_SPEC §5.5).
enum LibraryToolbarChip { favorites, hiRes, lossless, dsd, recentlyAdded }

/// The Albums tab's view mode (UX_SPEC §4.2).
enum LibraryViewMode { grid, list }

/// The six sort fields; direction is a separate button (UX_SPEC §4.2).
enum LibrarySortField { dateAdded, name, artist, year, lastPlayed, playCount }

/// Maps a sort field + direction to the bridge sort enum.
LibrarySort librarySortForField(
  LibrarySortField field, {
  required bool descending,
}) => switch (field) {
  LibrarySortField.dateAdded =>
    descending ? LibrarySort.addedDesc : LibrarySort.addedAsc,
  LibrarySortField.name =>
    descending ? LibrarySort.nameDesc : LibrarySort.nameAsc,
  LibrarySortField.artist =>
    descending ? LibrarySort.artistDesc : LibrarySort.artistAsc,
  LibrarySortField.year =>
    descending ? LibrarySort.yearDesc : LibrarySort.yearAsc,
  LibrarySortField.lastPlayed =>
    descending ? LibrarySort.playedDesc : LibrarySort.playedAsc,
  LibrarySortField.playCount =>
    descending ? LibrarySort.playsDesc : LibrarySort.playsAsc,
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
bool isLibrarySortDescending(LibrarySort sort) => switch (sort) {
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
