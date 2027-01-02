/// Listening-history queries and commands (WP5.7), split out of `bridge_api.dart` for the
/// file-size rule (§3.8 Dart rule 3), like the settings surface.
///
/// Aggregation happens off-thread in the engine: [computeRecap] only sends the command and
/// the summary arrives after `History::RecapReady`, read back with [recapSummary]. The
/// import/export/clear-history commands live on `SettingsBridge` (WP5.5); this surface adds
/// the recap lifecycle and the per-source clear the Stats History tab needs.
library;

import 'package:azurose/core/bridge/models/stats_models.dart';

/// Stats and recap reads/writes.
abstract interface class StatsBridge {
  /// Asks the engine to aggregate [period] off-thread under [request]
  /// (`History::ComputeRecap`); `History::RecapReady` with the same request announces it.
  Future<void> computeRecap({
    required int request,
    required RecapPeriod period,
  });

  /// The summary of a [computeRecap] request once its `RecapReady` arrived; null before
  /// that (or after the engine's cache evicted it).
  Future<RecapSummary?> recapSummary(int request);

  /// Marks [period]'s recap as shown (`History::MarkRecapSeen`) so it is not offered again.
  Future<void> markRecapSeen(RecapPeriod period);

  /// Deletes only the listens imported from [source] (`History::ClearListens` with a
  /// filter); local listens stay. Irreversible: the surface confirms first.
  Future<void> clearListensSource(ListenSource source);
}
