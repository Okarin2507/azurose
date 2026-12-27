/// The platform/audio types of the bridge models (split out of
/// `bridge_models.dart` for the file-size rule, §3.8 Dart rule 3).
///
/// These are the last-announced platform values a snapshot carries (output
/// devices, Direct status, stream info, cover accent, power tier) and the
/// events that update them. `bridge_models.dart` re-exports this file.
library;

/// Whether the device receives the signal unchanged (UX_SPEC §2.4, output chip).
enum BitPerfect { unknown, perfect, direct, notPerfect, inactive }

/// One output device the audio panel lists (shared output and direct cards).
final class DeviceOption {
  const DeviceOption({
    required this.id,
    required this.label,
    required this.isDirect,
  });

  /// The backend's opaque output id; send it back to select the device.
  final String id;
  final String label;

  /// A direct (bit-perfect capable) device.
  final bool isDirect;
}

/// One side of the audio path as the backend reports it.
final class AudioFormat {
  const AudioFormat({
    required this.format,
    required this.rate,
    required this.channels,
  });

  /// The sample format name (`s32`, `S16_LE`, `float`, …).
  final String format;

  /// Sample rate in Hz.
  final int rate;
  final int channels;
}

/// The input and output formats of the active audio path.
final class AudioPath {
  const AudioPath({this.input, this.output});

  final AudioFormat? input;
  final AudioFormat? output;
}

/// Everything the output chip needs to describe the current audio path.
final class DirectStatus {
  const DirectStatus({
    required this.audioDevice,
    required this.bitPerfectStatus,
    required this.bitPerfectKind,
    required this.directActive,
    required this.directVolumeHint,
    required this.audioPath,
    this.pwBridgeNodeId,
    this.directMixerControl,
  });

  /// The selected output's id/setting value (`hw:...`, a PipeWire node, …).
  final String audioDevice;

  /// The engine's human-readable verdict text. It is data for logs and for the
  /// numbers the chip derives; the chip's own words come from ARB (§3.8 rule 5).
  final String bitPerfectStatus;
  final BitPerfect bitPerfectKind;
  final bool directActive;
  final String directVolumeHint;
  final AudioPath audioPath;
  final int? pwBridgeNodeId;
  final String? directMixerControl;
}

/// Codec information of the current stream (YouTube Music streams).
final class StreamInfo {
  const StreamInfo({
    required this.key,
    required this.codec,
    required this.bitrateKbps,
    required this.sampleRate,
  });

  final String key;
  final String codec;
  final int bitrateKbps;
  final int sampleRate;
}

/// The cover palette the engine extracted for the current track.
final class CoverPalette {
  const CoverPalette({
    required this.accent,
    required this.glow,
    required this.vivid,
  });

  /// `0xRRGGBB`: brightened accent readable on dark panels.
  final int accent;

  /// `0xRRGGBB`: ambient backdrop glow.
  final int glow;

  /// A dominant vivid hue was found (false for grayscale covers).
  final bool vivid;
}

/// The last cover accent the engine announced, and the track it belongs to.
final class AccentState {
  const AccentState({this.palette, this.trackId});

  /// Null when the cover has no usable palette or accent-from-cover is off:
  /// the UI keeps the default scheme seed.
  final CoverPalette? palette;

  /// The track key the palette belongs to; a late result for another track is
  /// dropped by the theme.
  final String? trackId;
}

/// System power profile (Linux `power-profiles-daemon`).
enum PowerProfile { performance, powerSaver, unknown }

/// What the system power profile allows the app.
final class RenderTier {
  const RenderTier({
    required this.enableAnimations,
    required this.pollIntervalMs,
    required this.scanThreads,
  });

  final bool enableAnimations;
  final int pollIntervalMs;
  final int scanThreads;
}

/// The last announced power tier.
final class PowerTier {
  const PowerTier({required this.profile, required this.tier});

  final PowerProfile profile;
  final RenderTier tier;
}

/// Discord rich-presence connection state.
enum DiscordRpcStatus { disabled, waitingForDiscord, connected, rejected }

/// A window request from the OS (tray click, media session, second launch): the engine
/// announces it as `Platform::WindowCommand` and the host acts on its own window (WP5.8).
enum WindowAction {
  /// Show and focus the main window (a second launch, MPRIS Raise, tray "Show Player").
  raise,

  /// Hide the window when shown, else show it (tray left click).
  toggle,

  /// Switch between the main window and the mini player (tray menu, Ctrl+M).
  toggleMiniPlayer,

  /// The engine (tray, media session, signal handler) asks the host to close.
  quit,
}

/// The last platform/audio values the engine announced.
///
/// A fresh UI starts from the snapshot's copy; sporadic events (device list,
/// Direct status, stream info, colour scheme, tray, accent, power tier) then
/// replace single fields through the projection store, so a late attach never
/// waits for the next occurrence.
final class PlatformState {
  const PlatformState({
    this.devices = const <DeviceOption>[],
    this.directStatus,
    this.streamInfo,
    this.systemDark,
    this.trayAvailable,
    this.accent,
    this.power,
    this.discordStatus,
  });

  /// Neither snapshot nor event reported anything yet.
  const PlatformState.empty() : this();

  final List<DeviceOption> devices;

  /// The output chip data of the current audio path.
  final DirectStatus? directStatus;

  /// The last stream info (YouTube Music), or null when nothing streamed.
  final StreamInfo? streamInfo;

  /// The desktop colour-scheme preference: true = dark; null = unreported.
  final bool? systemDark;

  /// Tray availability; null = unreported (absence of a report also means no
  /// tray on platforms without one).
  final bool? trayAvailable;

  /// The last cover accent and the track it belongs to.
  final AccentState? accent;

  /// The announced power tier; null until the platform reports one.
  final PowerTier? power;

  /// The last Discord RPC status (event-only; no snapshot field).
  final DiscordRpcStatus? discordStatus;

  PlatformState copyWith({
    List<DeviceOption>? devices,
    DirectStatus? directStatus,
    StreamInfo? streamInfo,
    bool clearStreamInfo = false,
    bool? systemDark,
    bool? trayAvailable,
    AccentState? accent,
    PowerTier? power,
    DiscordRpcStatus? discordStatus,
  }) => PlatformState(
    devices: devices ?? this.devices,
    directStatus: directStatus ?? this.directStatus,
    streamInfo: clearStreamInfo ? null : (streamInfo ?? this.streamInfo),
    systemDark: systemDark ?? this.systemDark,
    trayAvailable: trayAvailable ?? this.trayAvailable,
    accent: accent ?? this.accent,
    power: power ?? this.power,
    discordStatus: discordStatus ?? this.discordStatus,
  );

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is PlatformState &&
          identical(devices, other.devices) &&
          identical(directStatus, other.directStatus) &&
          identical(streamInfo, other.streamInfo) &&
          systemDark == other.systemDark &&
          trayAvailable == other.trayAvailable &&
          identical(accent, other.accent) &&
          identical(power, other.power) &&
          discordStatus == other.discordStatus;

  @override
  int get hashCode => Object.hash(
    devices,
    directStatus,
    streamInfo,
    systemDark,
    trayAvailable,
    accent,
    power,
    discordStatus,
  );
}
