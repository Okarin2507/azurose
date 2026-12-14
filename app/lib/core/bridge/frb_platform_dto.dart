part of 'frb_bridge.dart';

// Platform/audio DTO mapping (split out of frb_dto.dart, file-size rule).

DeviceOption _deviceFromDto(rust_audio.DeviceOption dto) =>
    DeviceOption(id: dto.id, label: dto.label, isDirect: dto.isDirect);

AudioFormat _audioFormatFromDto(rust_audio.AudioFormat dto) =>
    AudioFormat(format: dto.format, rate: dto.rate, channels: dto.channels);

DirectStatus _directStatusFromDto(rust_audio.DirectStatus dto) => DirectStatus(
  audioDevice: dto.audioDevice,
  bitPerfectStatus: dto.bitPerfectStatus,
  bitPerfectKind: _bitPerfect(dto.bitPerfectKind),
  directActive: dto.directActive,
  directVolumeHint: dto.directVolumeHint,
  audioPath: AudioPath(
    input: dto.audioPath.input == null
        ? null
        : _audioFormatFromDto(dto.audioPath.input!),
    output: dto.audioPath.output == null
        ? null
        : _audioFormatFromDto(dto.audioPath.output!),
  ),
  pwBridgeNodeId: dto.pwBridgeNodeId,
  directMixerControl: dto.directMixerControl,
);

StreamInfo _streamInfoFromDto(rust_audio.StreamInfo dto) => StreamInfo(
  key: dto.key,
  codec: dto.codec,
  bitrateKbps: dto.bitrateKbps,
  sampleRate: dto.sampleRate,
);

AccentState _accentFromDto(rust_transport.AccentDto dto) => AccentState(
  palette: dto.palette == null
      ? null
      : CoverPalette(
          accent: dto.palette!.accent,
          glow: dto.palette!.glow,
          vivid: dto.palette!.vivid,
        ),
  trackId: dto.trackId,
);

PowerTier _powerTierFromDto(rust_platform.PowerTierDto dto) => PowerTier(
  profile: switch (dto.profile) {
    rust_platform.PowerProfile.performance => PowerProfile.performance,
    rust_platform.PowerProfile.powerSaver => PowerProfile.powerSaver,
    rust_platform.PowerProfile.unknown => PowerProfile.unknown,
  },
  tier: RenderTier(
    enableAnimations: dto.tier.enableAnimations,
    pollIntervalMs: dto.tier.pollIntervalMs,
    scanThreads: dto.tier.scanThreads,
  ),
);

WindowAction _windowAction(rust_platform.WindowAction action) =>
    switch (action) {
      rust_platform.WindowAction.raise => WindowAction.raise,
      rust_platform.WindowAction.toggle => WindowAction.toggle,
      rust_platform.WindowAction.toggleMiniPlayer =>
        WindowAction.toggleMiniPlayer,
      rust_platform.WindowAction.quit => WindowAction.quit,
    };

DiscordRpcStatus _discordFromDto(rust_platform.DiscordRpcStatus status) =>
    switch (status) {
      rust_platform.DiscordRpcStatus.disabled => DiscordRpcStatus.disabled,
      rust_platform.DiscordRpcStatus.waitingForDiscord =>
        DiscordRpcStatus.waitingForDiscord,
      rust_platform.DiscordRpcStatus.connected => DiscordRpcStatus.connected,
      rust_platform.DiscordRpcStatus.rejected => DiscordRpcStatus.rejected,
    };
