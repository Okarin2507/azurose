/// Bottom-right floating progress cards for active non-scan background jobs
/// (listen history import/export, backup/playlist import/export, artist art).
library;

import 'package:azurose/core/state/background_jobs_controller.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:azurose_ui/widgets/status_banner.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Renders one [StatusBannerCard] per active [BackgroundJob].
class BackgroundJobsBanner extends ConsumerWidget {
  const BackgroundJobsBanner({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final List<BackgroundJob> jobs = ref.watch(backgroundJobsProvider);
    if (jobs.isEmpty) {
      return const SizedBox.shrink();
    }
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 8,
      children: <Widget>[
        for (final BackgroundJob job in jobs)
          StatusBannerCard(
            key: ValueKey<String>(job.id),
            padding: const EdgeInsets.fromLTRB(14, 10, 14, 10),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                Row(
                  children: <Widget>[
                    ExcludeSemantics(
                      child: SizedBox.square(
                        dimension: 16,
                        child: AzuroseCircularProgress(
                          strokeWidth: 2,
                          value: job.progress,
                        ),
                      ),
                    ),
                    const SizedBox(width: 10),
                    Expanded(
                      child: Text(
                        job.title,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: text.labelLarge?.copyWith(
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                  ],
                ),
                if (job.detail != null &&
                    job.detail!.trim().isNotEmpty) ...<Widget>[
                  const SizedBox(height: 2),
                  Text(
                    job.detail!,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                ],
                const SizedBox(height: 8),
                ClipRRect(
                  borderRadius: BorderRadius.circular(4),
                  child: AzuroseLinearProgress(value: job.progress),
                ),
              ],
            ),
          ),
      ],
    );
  }
}
