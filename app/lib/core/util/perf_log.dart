/// The `AZUROSE_PERF_LOG` cold-start hook (tools/perf/linux-measure.sh --cmd).
///
/// When the variable names a file, the first useful frame appends exactly one line:
///
/// ```text
/// first_frame <epoch_ns>
/// ```
///
/// `<epoch_ns>` is `CLOCK_REALTIME` in nanoseconds (the value `date +%s%N` prints), taken when the
/// album grid is first painted. The harness records the exec timestamp just before launching and
/// reports the difference as the cold start, so the line must be flushed immediately and must not
/// be written twice.
///
/// It is a no-op when the variable is unset, empty or unwritable: instrumentation never changes
/// what the app does.
library;

import 'dart:io';

import 'package:flutter/foundation.dart';

bool _written = false;

/// Appends the `first_frame` line once, if `AZUROSE_PERF_LOG` names a file.
void markFirstUsefulFrame() {
  if (_written) {
    return;
  }
  final String? path = Platform.environment['AZUROSE_PERF_LOG'];
  if (path == null || path.isEmpty) {
    return;
  }
  _written = true;
  final int epochNs = DateTime.now().microsecondsSinceEpoch * 1000;
  try {
    File(path).writeAsStringSync(
      'first_frame $epochNs\n',
      mode: FileMode.append,
      flush: true,
    );
  } on Object catch (error) {
    debugPrint('AZUROSE_PERF_LOG write failed: $error');
  }
}
