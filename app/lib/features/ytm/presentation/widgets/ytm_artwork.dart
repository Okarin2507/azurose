/// YouTube Music artwork: an https thumbnail decoded at the laid-out size ×
/// device pixel ratio (§7.3 rule 3), with a tonal placeholder and a single
/// automatic retry on transient network errors so bursts of shelf thumbnails
/// never get permanently stuck on the placeholder.
library;

import 'dart:async';

import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// A square or circular YouTube Music cover.
class YtmArtwork extends StatefulWidget {
  const YtmArtwork({
    required this.url,
    required this.size,
    this.round = false,
    this.semanticLabel,
    this.placeholderIcon = AzuroseIcons.musicNote,
    super.key,
  });

  final String? url;

  /// The laid-out edge length in logical pixels.
  final double size;

  final bool round;
  final String? semanticLabel;
  final IconData placeholderIcon;

  static final RegExp _googleThumbSizePattern = RegExp(
    r'=(?:w\d+-h\d+|s\d+)(?:-[a-zA-Z0-9_-]+)*$',
  );

  /// Requests Google-hosted YTM thumbnails at the computed decode bucket instead of
  /// downloading 544–1200 px full-res originals for small rows and cards (5–15× less traffic).
  static String? _sizedHttpsSource(String? raw, int bucket) {
    final String? validated = _httpsSource(raw);
    if (validated == null) {
      return null;
    }
    final Uri? uri = Uri.tryParse(validated);
    if (uri == null) {
      return validated;
    }
    final String host = uri.host.toLowerCase();
    if (host == 'lh3.googleusercontent.com' ||
        host.endsWith('.googleusercontent.com') ||
        host == 'yt3.ggpht.com' ||
        host.endsWith('.ggpht.com')) {
      final String rewritten = validated.replaceFirst(
        _googleThumbSizePattern,
        '=w$bucket-h$bucket-l90-rj',
      );
      return rewritten;
    }
    return validated;
  }

  static String? _httpsSource(String? raw) {
    if (raw == null || raw.isEmpty) {
      return null;
    }
    final Uri? uri = Uri.tryParse(raw);
    return uri != null &&
            uri.scheme == 'https' &&
            uri.hasAuthority &&
            uri.host.isNotEmpty
        ? raw
        : null;
  }

  /// Decode buckets for the long edge; a resize within one bucket reuses the image.
  /// Capped at 512 so 16:9 thumbnails stay lean on high-DPR displays.
  static const List<int> _decodeBuckets = <int>[64, 128, 256, 384, 512];

  @override
  State<YtmArtwork> createState() => _YtmArtworkState();
}

class _YtmArtworkState extends State<YtmArtwork> {
  static const Duration _retryDelay = Duration(milliseconds: 700);
  int _attempt = 0;
  bool _retryScheduled = false;
  Timer? _retryTimer;

  @override
  void didUpdateWidget(covariant YtmArtwork oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.url != widget.url) {
      _retryTimer?.cancel();
      _retryTimer = null;
      _retryScheduled = false;
      _attempt = 0;
    }
  }

  @override
  void dispose() {
    _retryTimer?.cancel();
    super.dispose();
  }

  static bool _isTransientImageError(Object error) {
    if (error is NetworkImageLoadException) {
      return error.statusCode >= 500 || error.statusCode == 429;
    }
    return true;
  }

  void _scheduleRetry(String source, int cache, Object error) {
    if (_attempt >= 1 ||
        _retryScheduled ||
        _retryTimer != null ||
        !_isTransientImageError(error)) {
      return;
    }
    _retryScheduled = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_retryScheduled) {
        return;
      }
      _retryTimer = Timer(_retryDelay, () {
        _retryTimer = null;
        if (!mounted) {
          return;
        }
        final ImageProvider provider = ResizeImage.resizeIfNeeded(
          null,
          cache,
          NetworkImage(source),
        );
        unawaited(() async {
          await provider.evict();
          if (!mounted) {
            return;
          }
          setState(() {
            _retryScheduled = false;
            _attempt++;
          });
        }());
      });
    });
  }

  @override
  Widget build(BuildContext context) {
    final double dpr = MediaQuery.devicePixelRatioOf(context);
    // 5% bucket snap margin (same as CoverImage) avoids jumping up one bucket on rounding.
    final double target = widget.size * dpr * 0.95;
    final int cache = YtmArtwork._decodeBuckets.firstWhere(
      (int bucket) => bucket >= target,
      orElse: () => YtmArtwork._decodeBuckets.last,
    );
    final String? source = YtmArtwork._sizedHttpsSource(widget.url, cache);
    final Widget placeholder = _Placeholder(
      size: widget.size,
      round: widget.round,
      icon: widget.placeholderIcon,
    );
    final Widget image = source == null
        ? placeholder
        : Image.network(
            source,
            key: ValueKey<String>('$source#$_attempt'),
            width: widget.size,
            height: widget.size,
            fit: BoxFit.cover,
            cacheHeight: cache,
            filterQuality: FilterQuality.low,
            gaplessPlayback: true,
            errorBuilder:
                (BuildContext context, Object error, StackTrace? stack) {
                  _scheduleRetry(source, cache, error);
                  return placeholder;
                },
            loadingBuilder: (
              BuildContext context,
              Widget child,
              ImageChunkEvent? progress,
            ) => progress == null ? child : placeholder,
          );
    final Widget clipped = widget.round
        ? ClipOval(child: image)
        : ClipRect(child: image);
    final Widget sized = SizedBox(
      width: widget.size,
      height: widget.size,
      child: clipped,
    );
    final String? label = widget.semanticLabel;
    if (label == null) {
      return ExcludeSemantics(child: sized);
    }
    return Semantics(image: true, label: label, child: sized);
  }
}

class _Placeholder extends StatelessWidget {
  const _Placeholder({
    required this.size,
    required this.round,
    required this.icon,
  });

  final double size;
  final bool round;
  final IconData icon;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return ColoredBox(
      color: scheme.surfaceContainerHighest,
      child: Center(
        child: Icon(
          round ? AzuroseIcons.person : icon,
          size: (size * 0.4).clamp(16, 64),
          color: scheme.onSurfaceVariant,
        ),
      ),
    );
  }
}
