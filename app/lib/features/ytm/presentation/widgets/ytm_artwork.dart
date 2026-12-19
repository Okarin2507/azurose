/// YouTube Music artwork: an https thumbnail decoded at the laid-out size ×
/// device pixel ratio (§7.3 rule 3), with a tonal placeholder and an error
/// fallback. It is one of the custom widgets §3.6 allows (cover image).
library;

import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// A square or circular YouTube Music cover.
class YtmArtwork extends StatelessWidget {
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
  static const List<int> _decodeBuckets = <int>[
    64,
    128,
    256,
    384,
    512,
    768,
    1024,
  ];

  @override
  Widget build(BuildContext context) {
    final double dpr = MediaQuery.devicePixelRatioOf(context);
    final double target = size * dpr;
    final int cache = _decodeBuckets.firstWhere(
      (int bucket) => bucket >= target,
      orElse: () => _decodeBuckets.last,
    );
    final String? source = _httpsSource(url);
    final Widget placeholder = _Placeholder(
      size: size,
      round: round,
      icon: placeholderIcon,
    );
    final Widget image = source == null
        ? placeholder
        : Image.network(
            source,
            width: size,
            height: size,
            fit: BoxFit.cover,
            cacheWidth: cache,
            cacheHeight: cache,
            filterQuality: FilterQuality.low,
            gaplessPlayback: true,
            errorBuilder: (
              BuildContext context,
              Object error,
              StackTrace? stack,
            ) => placeholder,
            loadingBuilder: (
              BuildContext context,
              Widget child,
              ImageChunkEvent? progress,
            ) => progress == null ? child : placeholder,
          );
    final Widget clipped = round
        ? ClipOval(child: image)
        : ClipRect(child: image);
    final Widget sized = SizedBox(width: size, height: size, child: clipped);
    final String? label = semanticLabel;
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
