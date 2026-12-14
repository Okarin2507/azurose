/// The collections snapshot the playlists destination reads (WP5.6 S5/S7).
///
/// Plain app types mirroring the bridge's `CollectionsSnapshotDto`: favorites, custom playlists
/// and the saved smart playlists with their rules. The projection store's
/// `collectionsGeneration` invalidates this read after every edit.
library;

/// Which playlist an export writes (UX_SPEC §7.1 "Export as M3U8").
enum PlaylistExportKind { liked, custom, smart }

/// One custom playlist.
final class PlaylistData {
  const PlaylistData({
    required this.id,
    required this.name,
    required this.trackIds,
    this.coverArt,
  });

  final int id;
  final String name;

  /// Track ids in playlist order; entries missing from the library stay listed.
  final List<String> trackIds;

  /// The playlist's own cover as a local path, when it has one.
  final String? coverArt;
}

/// One rule of a smart playlist (`field op value`, e.g. `artist contains "Miles"`).
final class SmartRuleData {
  const SmartRuleData({
    required this.field,
    required this.op,
    required this.value,
  });

  final String field;
  final String op;
  final String value;

  SmartRuleData copyWith({String? field, String? op, String? value}) =>
      SmartRuleData(
        field: field ?? this.field,
        op: op ?? this.op,
        value: value ?? this.value,
      );

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is SmartRuleData &&
          field == other.field &&
          op == other.op &&
          value == other.value;

  @override
  int get hashCode => Object.hash(field, op, value);
}

/// One saved smart playlist.
final class SmartPlaylistData {
  const SmartPlaylistData({
    required this.id,
    required this.name,
    required this.matchAll,
    required this.rules,
    required this.sort,
    required this.limit,
  });

  /// 0 for a new playlist the editor is composing (the engine assigns the id on save).
  final int id;
  final String name;

  /// True = "All of these rules", false = "Any of these rules".
  final bool matchAll;
  final List<SmartRuleData> rules;

  /// The engine sort key (`album`, `added_desc`, `plays_desc`, `played_desc`, `title`, `random`).
  final String sort;

  /// 0 = no limit.
  final int limit;

  SmartPlaylistData copyWith({
    int? id,
    String? name,
    bool? matchAll,
    List<SmartRuleData>? rules,
    String? sort,
    int? limit,
  }) => SmartPlaylistData(
    id: id ?? this.id,
    name: name ?? this.name,
    matchAll: matchAll ?? this.matchAll,
    rules: rules ?? this.rules,
    sort: sort ?? this.sort,
    limit: limit ?? this.limit,
  );
}

/// The whole collections file, as the S5 list and the O3 picker read it.
final class CollectionsSnapshot {
  const CollectionsSnapshot({
    required this.generation,
    required this.liked,
    required this.playlists,
    required this.smart,
  });

  final int generation;

  /// Favorite track ids, in Favorites order.
  final List<String> liked;
  final List<PlaylistData> playlists;

  /// Null when the file predates smart playlists.
  final List<SmartPlaylistData>? smart;
}
