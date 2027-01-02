/// Tracks non-blocking background jobs (listen imports/exports, backup/playlist
/// imports/exports, artist-picture refreshes) so they render in the shell's
/// bottom-right floating progress stack across every route instead of blocking
/// the UI or disappearing when navigating away.
library;

import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Canonical job identifiers so matching engine completion events clear them.
abstract final class BackgroundJobIds {
  static const String listenImport = 'listen_import';
  static const String listenExport = 'listen_export';
  static const String backupImport = 'backup_import';
  static const String backupExport = 'backup_export';
  static const String playlistExport = 'playlist_export';
  static const String artistPicturesRefresh = 'artist_pictures_refresh';
}

/// One active background operation shown in the bottom-right progress stack.
@immutable
final class BackgroundJob {
  const BackgroundJob({
    required this.id,
    required this.title,
    this.detail,
    this.progress,
  });

  final String id;
  final String title;
  final String? detail;

  /// Null renders an indeterminate Material 3 linear progress bar.
  final double? progress;

  BackgroundJob copyWith({
    String? title,
    String? detail,
    bool clearDetail = false,
    double? progress,
    bool clearProgress = false,
  }) => BackgroundJob(
    id: id,
    title: title ?? this.title,
    detail: clearDetail ? null : (detail ?? this.detail),
    progress: clearProgress ? null : (progress ?? this.progress),
  );
}

/// Holds the active background jobs with a safety expiry timer so a dropped
/// engine event can never strand a floating progress card forever.
final class BackgroundJobsController extends Notifier<List<BackgroundJob>> {
  final Map<String, Timer> _timers = <String, Timer>{};

  @override
  List<BackgroundJob> build() {
    ref.onDispose(() {
      for (final Timer timer in _timers.values) {
        timer.cancel();
      }
      _timers.clear();
    });
    return const <BackgroundJob>[];
  }

  /// Returns whether a job with [id] is currently tracked as active.
  bool isActive(String id) => state.any((BackgroundJob item) => item.id == id);

  /// Registers or updates a running background job.
  void start({
    required String id,
    required String title,
    String? detail,
    double? progress,
    Duration timeout = const Duration(minutes: 5),
  }) {
    _timers.remove(id)?.cancel();
    _timers[id] = Timer(timeout, () => finish(id));
    final BackgroundJob job = BackgroundJob(
      id: id,
      title: title,
      detail: detail,
      progress: progress,
    );
    final int idx = state.indexWhere((BackgroundJob item) => item.id == id);
    if (idx >= 0) {
      final List<BackgroundJob> next = List<BackgroundJob>.of(state);
      next[idx] = job;
      state = List<BackgroundJob>.unmodifiable(next);
    } else {
      state = List<BackgroundJob>.unmodifiable(<BackgroundJob>[...state, job]);
    }
  }

  /// Removes a completed or failed background job.
  void finish(String id) {
    _timers.remove(id)?.cancel();
    if (!state.any((BackgroundJob item) => item.id == id)) {
      return;
    }
    state = List<BackgroundJob>.unmodifiable(
      state.where((BackgroundJob item) => item.id != id),
    );
  }
}

/// The active non-scan background jobs rendered in the bottom-right corner.
final NotifierProvider<BackgroundJobsController, List<BackgroundJob>>
backgroundJobsProvider =
    NotifierProvider<BackgroundJobsController, List<BackgroundJob>>(
      BackgroundJobsController.new,
      retry: (int retryCount, Object error) => null,
      name: 'backgroundJobs',
    );
