/// The output / bit-perfect status chip (UX_SPEC §2.4, UX-D6, WP5.1).
///
/// An official `ActionChip` whose text comes from the snapshot's Direct
/// status: "Bit-perfect" is shown only for a `Perfect` verdict (a lossy
/// source decoded straight to the card reads "Direct", never bit-perfect).
/// Colours are scheme roles only — primary container for a perfect path,
/// secondary for direct, tertiary when the signal is altered, outlined for
/// the shared output. Clicking it opens the audio settings (the panel that
/// holds the device list and switches is WP5.4's; the route is the same
/// destination).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// The chip's bit depth and rate label, when both are known.
({int bits, String rate})? chipNumbers(
  DirectStatus? status,
  StreamInfo? streamInfo,
) {
  final int? rateHz =
      status?.audioPath.output?.rate ??
      status?.audioPath.input?.rate ??
      streamInfo?.sampleRate;
  if (rateHz == null || rateHz <= 0) {
    return null;
  }
  final int? bits = _sourceBits(status);
  if (bits == null) {
    return null;
  }
  return (bits: bits, rate: formatKhz(rateHz));
}

/// The source bit depth of the stream.
///
/// The backend's verdict text carries it exactly ("Bit-perfect · 96 kHz ·
/// 24-bit · S32_LE": the container is 32-bit, the source is 24), so it is
/// read there first; the decoded format name (`s16`, `S24_LE`, …) is the
/// fallback for verdicts that do not spell it out.
int? _sourceBits(DirectStatus? status) {
  if (status == null) {
    return null;
  }
  final RegExpMatch? spelled = RegExp(r'(\d+)-bit')
      .firstMatch(status.bitPerfectStatus);
  if (spelled != null) {
    return int.tryParse(spelled.group(1)!);
  }
  return _bitsFromFormat(status.audioPath.input?.format) ??
      _bitsFromFormat(status.audioPath.output?.format);
}

int? _bitsFromFormat(String? format) {
  if (format == null) {
    return null;
  }
  final RegExpMatch? match = RegExp(r'^[sSuU](\d+)').firstMatch(format);
  return match == null ? null : int.tryParse(match.group(1)!);
}

/// Formats a sample rate in Hz as the chip's kHz label (`96000` → `96`,
/// `44100` → `44.1`), the same trimming the backend's verdict text uses.
String formatKhz(int rateHz) {
  final String text = (rateHz / 1000).toStringAsFixed(3);
  return text.replaceFirst(RegExp(r'0+$'), '').replaceFirst(RegExp(r'\.$'), '');
}

/// The output chip of the player bar.
class OutputChip extends StatelessWidget {
  const OutputChip({
    required this.status,
    required this.audioKind,
    required this.streamInfo,
    required this.onPressed,
    this.onDarkBackdrop = false,
    super.key,
  });

  /// The freshest Direct status (snapshot platform or last audio event).
  final DirectStatus? status;

  /// The last stream info, the rate fallback when the path reports none.
  final StreamInfo? streamInfo;

  /// The snapshot audio verdict, used before any Direct status arrives.
  final BitPerfect audioKind;

  /// Opens the audio settings / panel.
  final VoidCallback? onPressed;

  /// Over the blurred-cover dark scrim (the wide full player in a light
  /// scheme) the chip gets an explicit `surfaceContainerHigh` fill with
  /// its paired label/icon colour instead of the verdict container or a
  /// bare outline, so the text never sits dark-on-dark (WP5.19b r1).
  final bool onDarkBackdrop;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final BitPerfect kind = status?.bitPerfectKind ?? audioKind;
    final ({int bits, String rate})? numbers =
        kind == BitPerfect.perfect || kind == BitPerfect.direct
        ? chipNumbers(status, streamInfo)
        : null;

    final (
      String label,
      String tooltip,
      Color? background,
      BorderSide? side,
    ) = switch (kind) {
      BitPerfect.perfect => (
        numbers == null
            ? l10n.outputBitPerfectPlain
            : l10n.outputBitPerfect(numbers.bits, numbers.rate),
        l10n.outputChipTooltip,
        scheme.primaryContainer,
        null,
      ),
      BitPerfect.direct => (
        numbers == null
            ? l10n.outputDirectPlain
            : l10n.outputDirect(numbers.bits, numbers.rate),
        l10n.outputChipTooltip,
        scheme.secondaryContainer,
        null,
      ),
      BitPerfect.notPerfect => (
        l10n.outputNotBitPerfect,
        l10n.outputNotBitPerfectHint,
        scheme.tertiaryContainer,
        null,
      ),
      BitPerfect.inactive || BitPerfect.unknown => (
        l10n.outputShared,
        l10n.outputChipTooltip,
        null,
        BorderSide(color: scheme.outlineVariant),
      ),
    };

    return ActionChip(
      avatar: Icon(
        AzuroseIcons.speaker,
        size: 18,
        color: onDarkBackdrop ? scheme.onSurface : null,
      ),
      label: Text(label),
      tooltip: tooltip,
      backgroundColor: onDarkBackdrop
          ? scheme.surfaceContainerHigh
          : background,
      side: onDarkBackdrop ? BorderSide(color: scheme.outline) : side,
      labelStyle: onDarkBackdrop ? TextStyle(color: scheme.onSurface) : null,
      onPressed: onPressed,
    );
  }
}
