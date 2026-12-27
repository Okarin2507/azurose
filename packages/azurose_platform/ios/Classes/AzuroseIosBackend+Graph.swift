import AVFoundation
import Dispatch
import Foundation
import os

extension AzuroseIosBackend {
    // MARK: - Status / stream info (off-queue reads)

    func currentOutputStatus() -> OutputStatusU {
        let inputFormat: AudioFormatInfoU? = withLock { self.lockedFormat }
        let output = session.outputSnapshot()
        let outputFormat: AudioFormatInfoU? = output.sampleRate > 0
            ? AudioFormatInfoU(
                format: "PCM",
                rate: Int32(output.sampleRate.rounded()),
                channels: Int32(max(1, output.channels))
            )
            : nil
        let sampleRateMatched: Bool
        if let input = inputFormat, input.rate > 0, output.sampleRate > 0 {
            sampleRateMatched = abs(output.sampleRate - Double(input.rate)) < 0.5
        } else {
            sampleRateMatched = false
        }
        return OutputStatusU(
            directActive: false,
            bitPerfectKind: .unknown,
            bitPerfectText: sampleRateMatched ? "Sample-rate matched" : "Shared output",
            bitPerfectReasons: [],
            volumeHint: "",
            mixerControl: nil,
            bridgeNodeId: nil,
            input: inputFormat,
            output: outputFormat
        )
    }

    func currentStreamInfo() -> StreamInfoU {
        let state: (format: AudioFormatInfoU?, gainDb: Double?, peqActive: Bool) = withLock {
            (
                format: self.lockedFormat,
                gainDb: self.lockedGainDb,
                peqActive: self.lockedDspChain?.peq != nil
            )
        }
        let output = session.outputSnapshot()
        let outputFormat: AudioFormatInfoU? = output.sampleRate > 0
            ? AudioFormatInfoU(
                format: "PCM",
                rate: Int32(output.sampleRate.rounded()),
                channels: Int32(max(1, output.channels))
            )
            : nil
        var alteration: String?
        var reasons: [BitPerfectReasonU] = []
        if state.peqActive {
            alteration = "EQ"
            reasons.append(.equalizer)
        }
        if let gain = state.gainDb, gain != 0 {
            if alteration == nil {
                alteration = "ReplayGain"
            }
            reasons.append(.replayGain)
        }
        return StreamInfoU(
            input: state.format,
            output: outputFormat,
            alteration: alteration,
            bitPerfectReasons: reasons
        )
    }

    // MARK: - Audio queue helpers

    func withLock<T>(_ body: () -> T) -> T {
        stateLock.lock()
        defer { stateLock.unlock() }
        return body()
    }

    func syncAudio<T>(_ body: () throws -> T) rethrows -> T {
        if DispatchQueue.getSpecific(key: Self.audioQueueKey) != nil {
            return try body()
        }
        return try audioQueue.sync(execute: body)
    }

    func lockedVolumeValue() -> Double {
        withLock { self.lockedVolume }
    }

    func lockedMutedValue() -> Bool {
        withLock { self.lockedMuted }
    }

    func lockedDspChainValue() -> DspChainU? {
        withLock { self.lockedDspChain }
    }

    func lockedFadeAbortRequested() -> Bool {
        withLock { self.lockedFadeAbort }
    }

    func setLocalPlayingLocked(_ playing: Bool) {
        let wasPlaying = localPlaying
        localPlaying = playing
        withLock { self.lockedPlaying = playing }
        if playing != wasPlaying {
            videoTextureChannel?.setPlaying(playing)
        }
        if playing && !wasPlaying && !released {
            schedulePollLocked()
        } else if !playing && wasPlaying {
            pollToken &+= 1
        }
    }

    static func uptime() -> Double {
        ProcessInfo.processInfo.systemUptime
    }

    static func isStreamSource(_ source: MediaSourceU) -> Bool {
        switch source {
        case .stream(_), .streamWithVideo(_, _):
            return true
        case .localFile(_), .uri(_):
            return false
        }
    }

    func allocateEntryId() -> UInt64 {
        entryCounter &+= 1
        return entryCounter
    }

    func emit(_ event: BackendEventU) {
        let target: EngineBackendEventSink? = withLock { self.sink }
        guard let target = target else { return }
        target.onEvent(event: event)
    }

    func makeEvent(
        kind: String,
        positionS: Double? = nil,
        durationS: Double? = nil,
        paused: Bool? = nil,
        buffering: Bool? = nil,
        key: String? = nil,
        reason: String? = nil,
        errorKind: String? = nil,
        holders: [String] = [],
        streamInfo: StreamInfoU? = nil,
        status: OutputStatusU? = nil,
        devices: [OutputInfoU] = [],
        volume: Double? = nil,
        muted: Bool? = nil,
        swap: CrossfadeSwapU? = nil
    ) -> BackendEventU {
        BackendEventU(
            kind: kind,
            positionS: positionS,
            durationS: durationS,
            paused: paused,
            buffering: buffering,
            key: key,
            reason: reason,
            errorKind: errorKind,
            holders: holders,
            streamInfo: streamInfo,
            status: status,
            devices: devices,
            volume: volume,
            muted: muted,
            swap: swap
        )
    }

    // MARK: - Media files

    func openAudioFile(for item: MediaItemU) -> LoadedAudioFile {
        let url: URL
        switch item.source {
        case .localFile(let path):
            guard !path.isEmpty else {
                return .failure("Empty media path")
            }
            url = URL(fileURLWithPath: path)
        case .uri(let uri):
            if let parsed = URL(string: uri), parsed.isFileURL {
                url = parsed
            } else if uri.hasPrefix("/") {
                url = URL(fileURLWithPath: uri)
            } else {
                return .failure("Unsupported media URI on iOS: \(uri)")
            }
        case .stream(_), .streamWithVideo(_, _):
            return .failure("Network streams are not supported on iOS")
        }
        let ext = url.pathExtension.lowercased()
        if Self.unsupportedExtensions.contains(ext) {
            return .failure(
                "Unsupported audio format .\(ext) on iOS (supported: FLAC, ALAC, AAC/M4A, MP3, WAV, AIFF)"
            )
        }
        guard fileManager.fileExists(atPath: url.path) else {
            return .failure("File not found: \(url.lastPathComponent)")
        }
        do {
            let file = try AVAudioFile(forReading: url)
            let format = file.processingFormat
            guard file.length > 0 else {
                return .failure("Empty audio file: \(url.lastPathComponent)")
            }
            guard format.sampleRate > 0, format.channelCount > 0 else {
                return .failure("Unsupported audio format: \(url.lastPathComponent)")
            }
            return .ok(url: url, file: file)
        } catch {
            return .failure("Cannot open \(url.lastPathComponent): \(error.localizedDescription)")
        }
    }

    func makeFormatInfo(url: URL, format: AVAudioFormat) -> AudioFormatInfoU {
        let ext = url.pathExtension.uppercased()
        let codec = ext.isEmpty ? "PCM" : ext
        return AudioFormatInfoU(
            format: codec,
            rate: Int32(format.sampleRate.rounded()),
            channels: Int32(format.channelCount)
        )
    }

    func framePosition(
        forSeconds seconds: Double,
        sampleRate: Double,
        length: AVAudioFramePosition
    ) -> AVAudioFramePosition {
        guard length > 0, sampleRate > 0, seconds.isFinite else { return 0 }
        let raw = (max(0, seconds) * sampleRate).rounded()
        let clamped = min(max(raw, 0), Double(max(0, length - 1)))
        return AVAudioFramePosition(clamped)
    }

    func replayGainDb(for item: MediaItemU, chain: DspChainU?) -> Double? {
        switch chain?.replayGainMode ?? "no" {
        case "track":
            return item.gain?.trackGainDb
        case "album":
            return item.gain?.albumGainDb
        default:
            return nil
        }
    }

    // MARK: - Audio graph

    func attachGraphIfNeededLocked() {
        guard !graphAttached else { return }
        engine.attach(primaryNode)
        engine.attach(spareNode)
        engine.attach(crossfadeMixer)
        engine.attach(eqNode)
        graphAttached = true
        iosBackendLog.info("AVAudioEngine graph attached (4 nodes)")
    }

    func hardwareFormatLocked() -> AVAudioFormat {
        let hardware = engine.outputNode.outputFormat(forBus: 0)
        if hardware.sampleRate > 0 && hardware.channelCount > 0 {
            return hardware
        }
        // Only reached before the session reports a hardware format; the next load or
        // configuration-change rebuild reconnects with the real one.
        return AVAudioFormat(standardFormatWithSampleRate: 44_100, channels: 2)!
    }

    func formatsMatch(_ lhs: AVAudioFormat?, _ rhs: AVAudioFormat) -> Bool {
        guard let lhs = lhs else { return false }
        return lhs.sampleRate == rhs.sampleRate
            && lhs.channelCount == rhs.channelCount
            && lhs.commonFormat == rhs.commonFormat
            && lhs.isInterleaved == rhs.isInterleaved
    }

    func connectNodeLocked(
        _ node: AVAudioPlayerNode,
        bus: AVAudioNodeBus,
        format: AVAudioFormat,
        force: Bool
    ) {
        let isPrimary = node === primaryNode
        let cached = isPrimary ? primaryFormat : spareFormat
        if !force && formatsMatch(cached, format) {
            return
        }
        engine.connect(node, to: crossfadeMixer, fromBus: 0, toBus: bus, format: format)
        if isPrimary {
            primaryFormat = format
        } else {
            spareFormat = format
        }
        let role = isPrimary ? "primary" : "spare"
        iosBackendLog.info("player connected: \(role, privacy: .public) bus=\(bus) rate=\(format.sampleRate) channels=\(format.channelCount)")
    }

    func rebuildGraphConnectionsLocked(
        activeFormat: AVAudioFormat,
        spareTargetFormat: AVAudioFormat?,
        force: Bool
    ) {
        attachGraphIfNeededLocked()
        let hardware = hardwareFormatLocked()
        if force {
            engine.connect(crossfadeMixer, to: eqNode, format: hardware)
            engine.connect(eqNode, to: engine.mainMixerNode, format: hardware)
            primaryFormat = nil
            spareFormat = nil
            graphHardwareSampleRate = hardware.sampleRate
            graphHardwareChannels = hardware.channelCount
        }
        connectNodeLocked(activeNode, bus: activeNodeBus, format: activeFormat, force: force)
        let spareTarget = spareTargetFormat ?? hardware
        connectNodeLocked(inactiveNode, bus: inactiveNodeBus, format: spareTarget, force: force)
        activeFileFormat = activeFormat
        IosPeqMapper.configure(eq: eqNode, chain: lockedDspChainValue()?.peq)
    }

    func ensureEngineStartedLocked() -> Bool {
        if engine.isRunning {
            return true
        }
        attachGraphIfNeededLocked()
        session.activate()
        engine.prepare()
        do {
            try engine.start()
            iosBackendLog.info("AVAudioEngine started (output rate=\(self.hardwareFormatLocked().sampleRate))")
            return true
        } catch {
            iosBackendLog.error("AVAudioEngine.start failed: \(error.localizedDescription, privacy: .public)")
            return false
        }
    }
}
