import AVFoundation
import Dispatch
import Foundation
import os

private let log = Logger(subsystem: "dev.okarin.azurose", category: "ios-backend")

/// The iOS `MobilePlaybackBackend`: an `AVAudioEngine` graph behind the uniffi foreign trait
/// (WP9.4).
///
/// Graph:
///
/// ```
/// primaryPlayer ─┐
///                ├─> crossfadeMixer ─> AVAudioUnitEQ (32 bands, bypassed when PEQ off)
/// sparePlayer   ─┘                         └─> mainMixerNode ─> outputNode
/// ```
///
/// - **Gapless:** `setNext` schedules the next `AVAudioFile` on the active
///   `AVAudioPlayerNode`; its completion callback reports `advanced` when the queued item
///   takes over on the same node (or `ended` when nothing is queued).
/// - **Crossfade (`BackendDriven`):** `beginCrossfade` loads the incoming file on the spare
///   node and a 40 ms timer steps the same equal-power gain curve as the Rust core; when the
///   ramp completes `commitCrossfade` promotes the spare to the active node and reports
///   `crossfade_completed`. `cancelCrossfade` stops the spare and restores the active
///   volume. All queue/policy decisions stay in the Rust engine.
/// - **PEQ:** `IosPeqMapper` configures the shared `AVAudioUnitEQ`; unused bands and a `nil`
///   chain are bypassed.
/// - **ReplayGain:** per-item gain is combined with the app volume (clip-safe linear gain
///   on the active player node's `volume`).
/// - **Formats:** `AVAudioFile` opens FLAC, ALAC, AAC/M4A, MP3, WAV and AIFF. Ogg/Opus,
///   DSD, APE and WavPack fail cleanly with a readable error event.
/// - **Bit-perfect:** iOS never claims bit-perfect. `caps().bitPerfect` is `.unverified`;
///   status reports "Sample-rate matched" only when `AVAudioSession.sampleRate` equals the
///   file rate, otherwise "Shared output".
///
/// Threading (the trait contract in `azurose-bridge/src/uniffi_api/backend.rs`): state that
/// sync trait methods read lives under `stateLock`; all graph, node and playback mutations
/// run on the serial `dev.okarin.azurose.audio` queue. Engine-facing events are emitted from
/// that queue; callbacks never call the blocking uniffi engine twins (the one exception,
/// interruption resume, hands the `engineSend` call to its own background queue).
final class AzuroseIosBackend: MobilePlaybackBackend, @unchecked Sendable {
    static let shared = AzuroseIosBackend()

    // MARK: - Lock-protected snapshot (sync reads from Rust threads)

    private let stateLock = NSLock()
    private var sink: EngineBackendEventSink?
    private var started = false
    private var released = false
    private var lockedKey: String?
    private var lockedIsStream = false
    private var lockedFormat: AudioFormatInfoU?
    private var lockedGainDb: Double?
    private var lockedDspChain: DspChainU?
    private var lockedVolume: Double = 1.0
    private var lockedMuted = false
    private var lockedPollIntervalMs: UInt64 = 250
    private var lockedFadeAbort = false
    private var lockedPlaying = false

    // MARK: - Queues and session

    private static let audioQueueKey = DispatchSpecificKey<UInt8>()
    private let audioQueue = DispatchQueue(label: "dev.okarin.azurose.audio", qos: .userInteractive)
    private let commandQueue = DispatchQueue(
        label: "dev.okarin.azurose.audio-commands",
        qos: .userInitiated
    )
    private let session = IosAudioSession.shared
    private let fileManager = FileManager.default

    // MARK: - Audio graph

    private var engine = AVAudioEngine()
    private var primaryNode = AVAudioPlayerNode()
    private var spareNode = AVAudioPlayerNode()
    private var crossfadeMixer = AVAudioMixerNode()
    private var eqNode = AVAudioUnitEQ(numberOfBands: IosPeqMapper.maxBands)

    private var graphAttached = false
    private var configObserver: NSObjectProtocol?
    private var primaryFormat: AVAudioFormat?
    private var spareFormat: AVAudioFormat?
    private var activeUsesSpare = false
    private var activeFileFormat: AVAudioFormat?
    private var graphHardwareSampleRate: Double = 0
    private var graphHardwareChannels: AVAudioChannelCount = 0

    // MARK: - Audio-queue playback state

    private struct PlaybackEntry {
        let id: UInt64
        let epoch: UInt64
        let item: MediaItemU
        var gainDb: Double?
        let format: AudioFormatInfoU
        let durationS: Double
        let url: URL
        let file: AVAudioFile
        let fileFormat: AVAudioFormat
    }

    private struct FadeIncoming {
        enum Payload {
            case file(PlaybackEntry)
            case pcm(item: MediaItemU, pump: IosRustPcmPump, gainDb: Double?)
        }

        var payload: Payload
        var startedUptime: Double

        var item: MediaItemU {
            switch payload {
            case .file(let e): return e.item
            case .pcm(let item, _, _): return item
            }
        }

        var gainDb: Double? {
            get {
                switch payload {
                case .file(let e): return e.gainDb
                case .pcm(_, _, let g): return g
                }
            }
            set {
                switch payload {
                case .file(var e):
                    e.gainDb = newValue
                    payload = .file(e)
                case .pcm(let item, let pump, _):
                    payload = .pcm(item: item, pump: pump, gainDb: newValue)
                }
            }
        }

        var format: AudioFormatInfoU {
            switch payload {
            case .file(let e): return e.format
            case .pcm(_, let pump, _): return pump.formatInfo
            }
        }

        var durationS: Double {
            switch payload {
            case .file(let e): return e.durationS
            case .pcm(_, let pump, _): return pump.durationS
            }
        }

        var fileFormat: AVAudioFormat {
            switch payload {
            case .file(let e): return e.fileFormat
            case .pcm(_, let pump, _): return pump.format
            }
        }
    }

    private enum LoadedAudioFile {
        case ok(url: URL, file: AVAudioFile)
        case failure(String)
    }

    private var activeEntry: PlaybackEntry?
    private var scheduledNextEntry: PlaybackEntry?
    private var activePcmPump: IosRustPcmPump?
    private var nextItem: MediaItemU?
    private var loadEpoch: UInt64 = 0
    private var entryCounter: UInt64 = 0
    private var localPlaying = false
    private var currentItem: MediaItemU?
    private var currentGainDb: Double?
    private var currentFormat: AudioFormatInfoU?
    private var currentDurationS: Double = 0
    private var currentBasePositionS: Double = 0
    private var currentAnchorUptime: Double = 0
    private var activeNodeSampleOrigin: AVAudioFramePosition = 0
    private var activeSegmentStartS: Double = 0
    private var activeScheduledFrameCount: AVAudioFramePosition = 0
    private var lastPolledPositionS: Double = -1
    private var lastEmittedDurationS: Double = -1
    private var pollToken: UInt64 = 0
    private var interruptionPaused = false
    private var interruptionWasPlaying = false
    private var lastRouteName: String?
    private var lastSessionSampleRate: Double = 0
    private var lastSessionChannels: Int = 0
    private var fadeActive = false
    private var fadeKey: String?
    private var fadeIncoming: FadeIncoming?
    private var fadeDurationS: Double = 0
    private var fadeStartUptime: Double = 0
    private var fadeGeneration: UInt64 = 0

    // MARK: - Stream & music-video state (YouTube Music)

    private weak var videoTextureChannel: IosVideoTextureChannel?
    private var videoEnabled = false
    private var videoTextureAttached = false
    private lazy var streamPlayer: IosStreamPlayer = IosStreamPlayer(
        audioQueue: audioQueue,
        callbacks: IosStreamPlayer.Callbacks(
            onLoaded: { [weak self] epoch, durationS, format in
                self?.handleStreamLoadedLocked(epoch: epoch, durationS: durationS, format: format)
            },
            onBuffering: { [weak self] epoch, buffering in
                guard let self = self, !self.released, self.loadEpoch == epoch else { return }
                self.emit(self.makeEvent(kind: "buffering", buffering: buffering))
            },
            onEnded: { [weak self] epoch in
                guard let self = self, !self.released, self.loadEpoch == epoch else { return }
                self.finishActivePlaybackAtEndLocked()
            },
            onError: { [weak self] epoch, reason in
                guard let self = self, !self.released, self.loadEpoch == epoch,
                      let item = self.currentItem
                else { return }
                self.streamPlayer.stop()
                self.failLoadLocked(item: item, reason: reason, kind: "network")
            },
            onVideoItemChanged: { [weak self] item in
                self?.videoTextureChannel?.bindPlayerItem(item)
            }
        )
    )

    /// Extensions decoded through Rust (`IosPcmDecoder` → `AVAudioPlayerNode`) because Apple's
    /// `AVAudioFile` does not open them natively.
    private static let rustPcmExtensions: Set<String> = [
        "dsf", "dff", "ogg", "oga",
    ]

    /// Extensions neither CoreAudio nor the embedded Rust decoders support yet.
    private static let unsupportedExtensions: Set<String> = [
        "opus", "ape", "wv", "wma", "mpc", "tak", "tta",
    ]

    private var activeNode: AVAudioPlayerNode { activeUsesSpare ? spareNode : primaryNode }
    private var inactiveNode: AVAudioPlayerNode { activeUsesSpare ? primaryNode : spareNode }
    private var activeNodeBus: AVAudioNodeBus { activeUsesSpare ? 1 : 0 }
    private var inactiveNodeBus: AVAudioNodeBus { activeUsesSpare ? 0 : 1 }

    // MARK: - Init / teardown

    private init() {
        audioQueue.setSpecific(key: Self.audioQueueKey, value: 1)
        session.setHandlers(
            onInterruptionBegan: { [weak self] in
                self?.audioQueue.async { [weak self] in
                    self?.handleInterruptionBeganLocked()
                }
            },
            onInterruptionEnded: { [weak self] shouldResume in
                self?.audioQueue.async { [weak self] in
                    self?.handleInterruptionEndedLocked(shouldResume: shouldResume)
                }
            },
            onRouteChanged: { [weak self] reason in
                self?.audioQueue.async { [weak self] in
                    self?.handleRouteChangedLocked(reason)
                }
            },
            onMediaServicesReset: { [weak self] in
                self?.audioQueue.async { [weak self] in
                    self?.handleMediaServicesResetLocked()
                }
            }
        )
        registerConfigObserverLocked()
    }

    private func registerConfigObserverLocked() {
        if let observer = configObserver {
            NotificationCenter.default.removeObserver(observer)
            configObserver = nil
        }
        configObserver = NotificationCenter.default.addObserver(
            forName: Notification.Name.AVAudioEngineConfigurationChange,
            object: engine,
            queue: nil
        ) { [weak self] _ in
            self?.audioQueue.async { [weak self] in
                self?.handleConfigurationChangeLocked()
            }
        }
    }

    private func recreateGraphLocked() {
        if let observer = configObserver {
            NotificationCenter.default.removeObserver(observer)
            configObserver = nil
        }
        if engine.isRunning {
            engine.stop()
        }
        primaryNode.stop()
        spareNode.stop()
        engine.reset()
        engine = AVAudioEngine()
        primaryNode = AVAudioPlayerNode()
        spareNode = AVAudioPlayerNode()
        crossfadeMixer = AVAudioMixerNode()
        eqNode = AVAudioUnitEQ(numberOfBands: IosPeqMapper.maxBands)
        graphAttached = false
        primaryFormat = nil
        spareFormat = nil
        activeUsesSpare = false
        graphHardwareSampleRate = 0
        graphHardwareChannels = 0
        registerConfigObserverLocked()
        log.info("recreated AVAudioEngine graph and audio units")
    }

    deinit {
        if let observer = configObserver {
            NotificationCenter.default.removeObserver(observer)
        }
    }

    // MARK: - MobilePlaybackBackend (uniffi foreign trait)

    func caps() -> BackendCapsU {
        BackendCapsU(
            bitPerfect: .unverified,
            gapless: true,
            crossfade: .backendDriven,
            peqStage: .backend,
            dsd: .pcmConvert,
            hwVolume: false,
            video: true
        )
    }

    func start(sink: EngineBackendEventSink) {
        let ignored: Bool = withLock {
            if self.released { return true }
            self.sink = sink
            self.started = true
            return false
        }
        if ignored { return }
        audioQueue.async { [weak self] in
            guard let self = self else { return }
            self.session.configureCategory()
            self.refreshSessionInfoLocked(force: true)
            self.schedulePollLocked()
        }
        log.info("backend started: gapless + backend-driven crossfade + PEQ")
    }

    func isRunning() -> Bool {
        withLock { self.started && !self.released }
    }

    func ensureRunning() -> Bool {
        let schedule: Bool = withLock {
            guard !self.released else { return false }
            if self.started { return false }
            self.started = true
            return true
        }
        if schedule {
            audioQueue.async { [weak self] in
                guard let self = self else { return }
                self.session.configureCategory()
                self.schedulePollLocked()
            }
        }
        return withLock { !self.released }
    }

    func selectOutput(request: OutputRequestU) throws -> OutputChangeU {
        if request.mode == "direct" {
            // iOS has no exclusive/direct output path; report a clean failure so the engine's
            // Direct fallback keeps the saved device for a platform that has one.
            throw OutputErrorU.NotDirectCapable
        }
        withLock {
            self.lockedVolume = min(max(request.volume, 0), 1)
            self.lockedMuted = request.muted
        }
        audioQueue.async { [weak self] in
            guard let self = self else { return }
            if !self.fadeActive {
                self.applyActiveNodeVolumeLocked()
            }
        }
        return OutputChangeU(status: currentOutputStatus(), volume: nil, muted: nil)
    }

    func outputs() -> [OutputInfoU] {
        [OutputInfoU(id: "auto", label: "System output", isDirect: false)]
    }

    func status() -> OutputStatusU {
        currentOutputStatus()
    }

    func savedOutputReplacement(saved: String) -> String? {
        if saved.isEmpty || saved == "auto" {
            return nil
        }
        return "auto"
    }

    func waitForCardFree() throws -> UnitU {
        UnitU()
    }

    func load(item: MediaItemU, startMs: UInt64, autoplay: Bool) {
        withLock {
            self.lockedKey = item.key
            self.lockedIsStream = Self.isStreamSource(item.source)
            self.lockedFormat = nil
            self.lockedGainDb = nil
            self.lockedFadeAbort = true
        }
        audioQueue.async { [weak self] in
            self?.handleLoadLocked(item: item, startMs: startMs, autoplay: autoplay)
        }
    }

    func setNext(item: MediaItemU?) {
        audioQueue.async { [weak self] in
            self?.handleSetNextLocked(item)
        }
    }

    func isStream() -> Bool {
        withLock { self.lockedIsStream }
    }

    func setPaused(paused: Bool) {
        audioQueue.async { [weak self] in
            guard let self = self else { return }
            self.interruptionPaused = false
            self.interruptionWasPlaying = false
            self.applyPausedLocked(paused)
        }
    }

    func togglePause() {
        audioQueue.async { [weak self] in
            guard let self = self else { return }
            self.interruptionPaused = false
            self.interruptionWasPlaying = false
            self.applyPausedLocked(self.localPlaying)
        }
    }

    func seek(positionMs: UInt64) {
        audioQueue.async { [weak self] in
            self?.handleSeekLocked(positionMs: positionMs)
        }
    }

    func stop() {
        withLock { self.lockedFadeAbort = true }
        audioQueue.async { [weak self] in
            self?.handleStopLocked()
        }
    }

    func setVolume(linear: Double) -> VolumeApplyU {
        withLock {
            self.lockedVolume = min(max(linear, 0), 1)
        }
        audioQueue.async { [weak self] in
            guard let self = self else { return }
            if !self.fadeActive {
                self.applyActiveNodeVolumeLocked()
            }
        }
        return .applied
    }

    func setMute(muted: Bool) {
        withLock {
            self.lockedMuted = muted
        }
        audioQueue.async { [weak self] in
            guard let self = self else { return }
            if !self.fadeActive {
                self.applyActiveNodeVolumeLocked()
            }
        }
    }

    func setDsp(chain: DspChainU) {
        withLock {
            self.lockedDspChain = chain
        }
        audioQueue.async { [weak self] in
            self?.applyDspLocked(chain)
        }
    }

    func setPollInterval(intervalMs: UInt64) {
        withLock {
            self.lockedPollIntervalMs = min(intervalMs, 5_000)
        }
        audioQueue.async { [weak self] in
            self?.schedulePollLocked()
        }
    }

    func beginCrossfade(next: MediaItemU, durationMs: UInt64) throws -> UnitU {
        try syncAudio {
            try beginCrossfadeLocked(next: next, durationMs: durationMs)
        }
    }

    func stepCrossfade(baseVol: Double) -> FadeStepU {
        // EngineSpare-only surface: caps report BackendDriven so the engine never steps or
        // completes this fade itself; the backend timer owns the curve and reports
        // `crossfade_completed`.
        .inactive
    }

    func completeCrossfade(baseVol: Double, muted: Bool) -> CrossfadeSwapU? {
        nil
    }

    func cancelCrossfade(restoreVol: Double, muted: Bool) {
        // Synchronous abort flag first: a fade tick parked on the audio queue must stand
        // down instead of committing after the engine has cancelled.
        withLock {
            self.lockedFadeAbort = true
            self.lockedVolume = min(max(restoreVol, 0), 1)
            self.lockedMuted = muted
        }
        audioQueue.async { [weak self] in
            self?.cancelCrossfadeLocked(restoreVol: restoreVol, muted: muted)
        }
    }

    func tick() {
        audioQueue.async { [weak self] in
            self?.refreshSessionInfoLocked(force: false)
        }
    }

    func shutdown() {
        withLock {
            self.released = true
            self.started = false
            self.lockedFadeAbort = true
        }
        syncAudio {
            shutdownLocked()
        }
    }

    func supportsVideo() -> Bool {
        true
    }

    func enableVideo(maxHeight: UInt32) throws -> Bool {
        audioQueue.async { [weak self] in
            guard let self = self, !self.released else { return }
            self.videoEnabled = true
            self.streamPlayer.setVideoEnabled(self.videoEnabled && self.videoTextureAttached)
        }
        return true
    }

    func disableVideo() {
        audioQueue.async { [weak self] in
            guard let self = self, !self.released else { return }
            self.videoEnabled = false
            self.streamPlayer.setVideoEnabled(false)
        }
    }

    func setVideoTextureChannel(_ channel: IosVideoTextureChannel?) {
        audioQueue.async { [weak self] in
            self?.videoTextureChannel = channel
        }
    }

    func setVideoTextureAttached(_ attached: Bool) {
        audioQueue.async { [weak self] in
            guard let self = self, !self.released else { return }
            self.videoTextureAttached = attached
            self.videoTextureChannel?.setPlaying(self.localPlaying)
            self.streamPlayer.setVideoEnabled(self.videoEnabled && self.videoTextureAttached)
        }
    }

    /// Live playback state safe to read from any thread (used by `IosNowPlaying` so
    /// `playCommand`/`pauseCommand` never drop taps due to a stale 1 Hz engine snapshot).
    func liveIsPlaying() -> Bool? {
        withLock {
            guard self.lockedKey != nil else { return nil }
            return self.lockedPlaying
        }
    }

    // MARK: - Status / stream info (off-queue reads)

    private func currentOutputStatus() -> OutputStatusU {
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

    private func currentStreamInfo() -> StreamInfoU {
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

    private func withLock<T>(_ body: () -> T) -> T {
        stateLock.lock()
        defer { stateLock.unlock() }
        return body()
    }

    private func syncAudio<T>(_ body: () throws -> T) rethrows -> T {
        if DispatchQueue.getSpecific(key: Self.audioQueueKey) != nil {
            return try body()
        }
        return try audioQueue.sync(execute: body)
    }

    private func lockedVolumeValue() -> Double {
        withLock { self.lockedVolume }
    }

    private func lockedMutedValue() -> Bool {
        withLock { self.lockedMuted }
    }

    private func lockedDspChainValue() -> DspChainU? {
        withLock { self.lockedDspChain }
    }

    private func lockedFadeAbortRequested() -> Bool {
        withLock { self.lockedFadeAbort }
    }

    private func setLocalPlayingLocked(_ playing: Bool) {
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

    private static func uptime() -> Double {
        ProcessInfo.processInfo.systemUptime
    }

    private static func isStreamSource(_ source: MediaSourceU) -> Bool {
        switch source {
        case .stream(_), .streamWithVideo(_, _):
            return true
        case .localFile(_), .uri(_):
            return false
        }
    }

    private func allocateEntryId() -> UInt64 {
        entryCounter &+= 1
        return entryCounter
    }

    private func emit(_ event: BackendEventU) {
        let target: EngineBackendEventSink? = withLock { self.sink }
        guard let target = target else { return }
        target.onEvent(event: event)
    }

    private func makeEvent(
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

    private func openAudioFile(for item: MediaItemU) -> LoadedAudioFile {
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

    private func makeFormatInfo(url: URL, format: AVAudioFormat) -> AudioFormatInfoU {
        let ext = url.pathExtension.uppercased()
        let codec = ext.isEmpty ? "PCM" : ext
        return AudioFormatInfoU(
            format: codec,
            rate: Int32(format.sampleRate.rounded()),
            channels: Int32(format.channelCount)
        )
    }

    private func framePosition(
        forSeconds seconds: Double,
        sampleRate: Double,
        length: AVAudioFramePosition
    ) -> AVAudioFramePosition {
        guard length > 0, sampleRate > 0, seconds.isFinite else { return 0 }
        let raw = (max(0, seconds) * sampleRate).rounded()
        let clamped = min(max(raw, 0), Double(max(0, length - 1)))
        return AVAudioFramePosition(clamped)
    }

    private func replayGainDb(for item: MediaItemU, chain: DspChainU?) -> Double? {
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

    private func attachGraphIfNeededLocked() {
        guard !graphAttached else { return }
        engine.attach(primaryNode)
        engine.attach(spareNode)
        engine.attach(crossfadeMixer)
        engine.attach(eqNode)
        graphAttached = true
        log.info("AVAudioEngine graph attached (4 nodes)")
    }

    private func hardwareFormatLocked() -> AVAudioFormat {
        let hardware = engine.outputNode.outputFormat(forBus: 0)
        if hardware.sampleRate > 0 && hardware.channelCount > 0 {
            return hardware
        }
        // Only reached before the session reports a hardware format; the next load or
        // configuration-change rebuild reconnects with the real one.
        return AVAudioFormat(standardFormatWithSampleRate: 44_100, channels: 2)!
    }

    private func formatsMatch(_ lhs: AVAudioFormat?, _ rhs: AVAudioFormat) -> Bool {
        guard let lhs = lhs else { return false }
        return lhs.sampleRate == rhs.sampleRate
            && lhs.channelCount == rhs.channelCount
            && lhs.commonFormat == rhs.commonFormat
            && lhs.isInterleaved == rhs.isInterleaved
    }

    private func connectNodeLocked(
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
        log.info("player connected: \(role, privacy: .public) bus=\(bus) rate=\(format.sampleRate) channels=\(format.channelCount)")
    }

    private func rebuildGraphConnectionsLocked(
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

    private func ensureEngineStartedLocked() -> Bool {
        if engine.isRunning {
            return true
        }
        attachGraphIfNeededLocked()
        session.activate()
        engine.prepare()
        do {
            try engine.start()
            log.info("AVAudioEngine started (output rate=\(self.hardwareFormatLocked().sampleRate))")
            return true
        } catch {
            log.error("AVAudioEngine.start failed: \(error.localizedDescription, privacy: .public)")
            return false
        }
    }

    // MARK: - Load / stop / seek / gapless next

    private func handleLoadLocked(item: MediaItemU, startMs: UInt64, autoplay: Bool) {
        guard !released else { return }
        // A new load supersedes any running fade, queued next and old completion callback.
        fadeGeneration &+= 1
        fadeActive = false
        fadeKey = nil
        fadeIncoming = nil
        fadeDurationS = 0
        fadeStartUptime = 0
        loadEpoch &+= 1
        if !Self.isStreamSource(item.source) {
            streamPlayer.stop()
        }
        activePcmPump?.stop()
        activePcmPump = nil
        if engine.isRunning {
            engine.stop()
        }
        primaryNode.stop()
        spareNode.stop()
        primaryNode.volume = 0
        spareNode.volume = 0
        activeUsesSpare = false
        activeEntry = nil
        scheduledNextEntry = nil
        nextItem = nil
        activeFileFormat = nil
        setLocalPlayingLocked(false)
        currentItem = nil
        currentGainDb = nil
        currentFormat = nil
        currentDurationS = 0
        currentBasePositionS = 0
        activeNodeSampleOrigin = 0
        activeSegmentStartS = 0
        activeScheduledFrameCount = 0
        interruptionPaused = false
        interruptionWasPlaying = false
        lastPolledPositionS = -1
        lastEmittedDurationS = -1
        withLock { self.lockedFadeAbort = false }

        // 1. HTTPS network streams (YouTube Music audio / music video)
        switch item.source {
        case .stream(let urlStr):
            loadStreamLocked(
                item: item,
                audioUrlString: urlStr,
                videoUrlString: nil,
                startMs: startMs,
                autoplay: autoplay
            )
            return
        case .streamWithVideo(let videoUrlStr, let audioUrlStr):
            loadStreamLocked(
                item: item,
                audioUrlString: audioUrlStr,
                videoUrlString: videoUrlStr,
                startMs: startMs,
                autoplay: autoplay
            )
            return
        case .localFile(_), .uri(_):
            break
        }

        // 2. Local formats decoded via Rust PCM (DSF, DFF, Ogg Vorbis)
        if let localURL = resolvedLocalURL(for: item),
           Self.rustPcmExtensions.contains(localURL.pathExtension.lowercased())
        {
            loadRustPcmLocked(item: item, url: localURL, startMs: startMs, autoplay: autoplay)
            return
        }

        // 3. Native CoreAudio formats (FLAC, ALAC, AAC/M4A, MP3, WAV, AIFF)
        let url: URL
        let file: AVAudioFile
        switch openAudioFile(for: item) {
        case .ok(let openedURL, let openedFile):
            url = openedURL
            file = openedFile
        case .failure(let reason):
            log.error("load failed for \(item.key, privacy: .public): \(reason, privacy: .public)")
            failLoadLocked(item: item, reason: reason, kind: "playback")
            return
        }
        let processingFormat = file.processingFormat
        let durationS = Double(file.length) / processingFormat.sampleRate
        let formatInfo = makeFormatInfo(url: url, format: processingFormat)
        let gainDb = replayGainDb(for: item, chain: lockedDspChainValue())

        session.prepareForPlayback(sampleRate: processingFormat.sampleRate)
        rebuildGraphConnectionsLocked(
            activeFormat: processingFormat,
            spareTargetFormat: nil,
            force: true
        )
        guard ensureEngineStartedLocked() else {
            failLoadLocked(item: item, reason: "Audio output failed to start", kind: "output")
            return
        }

        let epoch = loadEpoch
        let entryId = allocateEntryId()
        let startS = Double(startMs) / 1000.0
        let startFrame = framePosition(
            forSeconds: startS,
            sampleRate: processingFormat.sampleRate,
            length: file.length
        )
        let remaining = file.length - startFrame
        guard remaining > 0 else {
            failLoadLocked(item: item, reason: "Could not schedule audio file", kind: "playback")
            return
        }
        let frameCount = AVAudioFrameCount(min(remaining, AVAudioFramePosition(UInt32.max)))
        let node = activeNode
        if startFrame > 0 {
            node.scheduleSegment(
                file,
                startingFrame: startFrame,
                frameCount: frameCount,
                at: nil,
                completionCallbackType: .dataPlayedBack
            ) { [weak self] _ in
                self?.entryCompleted(epoch: epoch, entryId: entryId)
            }
        } else {
            node.scheduleFile(
                file,
                at: nil,
                completionCallbackType: .dataPlayedBack
            ) { [weak self] _ in
                self?.entryCompleted(epoch: epoch, entryId: entryId)
            }
        }
        let entry = PlaybackEntry(
            id: entryId,
            epoch: epoch,
            item: item,
            gainDb: gainDb,
            format: formatInfo,
            durationS: durationS,
            url: url,
            file: file,
            fileFormat: processingFormat
        )
        let actualStartS = min(
            max(Double(startFrame) / processingFormat.sampleRate, 0),
            max(0, durationS)
        )
        activeEntry = entry
        activeFileFormat = processingFormat
        currentItem = item
        currentGainDb = gainDb
        currentFormat = formatInfo
        currentDurationS = durationS
        activeNodeSampleOrigin = 0
        activeSegmentStartS = actualStartS
        activeScheduledFrameCount = remaining
        currentBasePositionS = actualStartS
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(autoplay)
        withLock {
            self.lockedKey = item.key
            self.lockedIsStream = Self.isStreamSource(item.source)
            self.lockedFormat = formatInfo
            self.lockedGainDb = gainDb
        }
        applyActiveNodeVolumeLocked()
        if autoplay {
            node.play()
        }
        lastPolledPositionS = -1
        if durationS > 0 {
            lastEmittedDurationS = durationS
            emit(makeEvent(kind: "duration", durationS: durationS))
        }
        emit(makeEvent(kind: "file_loaded"))
        emit(makeEvent(kind: "stream_info", streamInfo: currentStreamInfo()))
        log.info("loaded \(item.key, privacy: .public) \(formatInfo.format, privacy: .public) \(formatInfo.rate)Hz \(formatInfo.channels)ch duration=\(durationS) startMs=\(startMs) autoplay=\(autoplay)")
    }

    private func resolvedLocalURL(for item: MediaItemU) -> URL? {
        switch item.source {
        case .localFile(let path):
            return path.isEmpty ? nil : URL(fileURLWithPath: path)
        case .uri(let uri):
            if let parsed = URL(string: uri), parsed.isFileURL { return parsed }
            return uri.hasPrefix("/") ? URL(fileURLWithPath: uri) : nil
        case .stream(_), .streamWithVideo(_, _):
            return nil
        }
    }

    private static func streamAudioURL(for item: MediaItemU) -> URL? {
        switch item.source {
        case .stream(let urlStr), .streamWithVideo(_, let urlStr):
            guard let url = URL(string: urlStr), url.scheme?.lowercased() == "https" else {
                return nil
            }
            return url
        case .localFile(_), .uri(_):
            return nil
        }
    }

    private func loadStreamLocked(
        item: MediaItemU,
        audioUrlString: String,
        videoUrlString: String?,
        startMs: UInt64,
        autoplay: Bool
    ) {
        guard let audioURL = URL(string: audioUrlString),
              audioURL.scheme?.lowercased() == "https"
        else {
            streamPlayer.stop()
            failLoadLocked(item: item, reason: "Invalid stream URL", kind: "network")
            return
        }
        let videoURL: URL?
        if let vStr = videoUrlString, let parsed = URL(string: vStr),
           parsed.scheme?.lowercased() == "https"
        {
            videoURL = parsed
        } else {
            videoURL = nil
        }
        let epoch = loadEpoch
        let gainDb = replayGainDb(for: item, chain: lockedDspChainValue())
        // `session.prepareForPlayback(sampleRate:)` already configures the category and activates.
        session.prepareForPlayback(sampleRate: 44_100)

        currentItem = item
        currentGainDb = gainDb
        currentFormat = AudioFormatInfoU(format: "AAC", rate: 44_100, channels: 2)
        currentDurationS = 0
        currentBasePositionS = Double(startMs) / 1000.0
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(autoplay)
        withLock {
            self.lockedKey = item.key
            self.lockedIsStream = true
            self.lockedFormat = self.currentFormat
            self.lockedGainDb = gainDb
        }
        let vol = scaledVolume(
            linear: lockedVolumeValue(),
            gainDb: gainDb,
            muted: lockedMutedValue()
        )
        streamPlayer.setPeqChain(lockedDspChainValue()?.peq)
        streamPlayer.load(
            epoch: epoch,
            audioURL: audioURL,
            videoURL: videoURL,
            startMs: startMs,
            autoplay: autoplay,
            videoEnabled: videoEnabled && videoTextureAttached,
            linearVolume: Float(vol)
        )
        if let existingNext = nextItem,
           existingNext.key != item.key,
           let nextURL = Self.streamAudioURL(for: existingNext)
        {
            streamPlayer.setNextStream(key: existingNext.key, audioURL: nextURL)
        }
        log.info("loading stream \(item.key, privacy: .public) video=\(videoURL != nil) startMs=\(startMs) autoplay=\(autoplay)")
    }

    private func handleStreamLoadedLocked(epoch: UInt64, durationS: Double, format: AudioFormatInfoU) {
        guard !released, epoch == loadEpoch else { return }
        currentDurationS = durationS
        currentFormat = format
        withLock { self.lockedFormat = format }
        if durationS > 0 {
            lastEmittedDurationS = durationS
            emit(makeEvent(kind: "duration", durationS: durationS))
        }
        emit(makeEvent(kind: "file_loaded"))
        emit(makeEvent(kind: "stream_info", streamInfo: currentStreamInfo()))
    }

    private func loadRustPcmLocked(item: MediaItemU, url: URL, startMs: UInt64, autoplay: Bool) {
        guard fileManager.fileExists(atPath: url.path) else {
            failLoadLocked(item: item, reason: "File not found: \(url.lastPathComponent)", kind: "playback")
            return
        }
        let pump: IosRustPcmPump
        do {
            pump = try IosRustPcmPump(path: url.path)
        } catch {
            failLoadLocked(
                item: item,
                reason: "Cannot open \(url.lastPathComponent): \(error.localizedDescription)",
                kind: "playback"
            )
            return
        }
        var actualStartS: Double = 0
        if startMs > 0 {
            let targetS = Double(startMs) / 1000.0
            actualStartS = (try? pump.seek(seconds: targetS)) ?? 0
        }
        let format = pump.format
        let formatInfo = pump.formatInfo
        let durationS = pump.durationS
        let gainDb = replayGainDb(for: item, chain: lockedDspChainValue())

        session.prepareForPlayback(sampleRate: format.sampleRate)
        rebuildGraphConnectionsLocked(activeFormat: format, spareTargetFormat: nil, force: true)
        guard ensureEngineStartedLocked() else {
            pump.stop()
            failLoadLocked(item: item, reason: "Audio output failed to start", kind: "output")
            return
        }

        let epoch = loadEpoch
        activePcmPump = pump
        activeFileFormat = format
        currentItem = item
        currentGainDb = gainDb
        currentFormat = formatInfo
        currentDurationS = durationS
        activeNodeSampleOrigin = 0
        activeSegmentStartS = actualStartS
        activeScheduledFrameCount = 0
        currentBasePositionS = actualStartS
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(autoplay)
        withLock {
            self.lockedKey = item.key
            self.lockedIsStream = false
            self.lockedFormat = formatInfo
            self.lockedGainDb = gainDb
        }
        applyActiveNodeVolumeLocked()
        pump.start(on: activeNode) { [weak self] in
            self?.audioQueue.async { [weak self] in
                guard let self = self, !self.released, self.loadEpoch == epoch else { return }
                self.finishActivePlaybackAtEndLocked()
            }
        }
        if autoplay {
            activeNode.play()
        }
        lastPolledPositionS = -1
        if durationS > 0 {
            lastEmittedDurationS = durationS
            emit(makeEvent(kind: "duration", durationS: durationS))
        }
        emit(makeEvent(kind: "file_loaded"))
        emit(makeEvent(kind: "stream_info", streamInfo: currentStreamInfo()))
        log.info("loaded rust-pcm \(item.key, privacy: .public) \(formatInfo.format, privacy: .public) \(formatInfo.rate)Hz \(formatInfo.channels)ch duration=\(durationS)")
    }

    private func failLoadLocked(item: MediaItemU, reason: String, kind: String) {
        setLocalPlayingLocked(false)
        currentItem = nil
        currentGainDb = nil
        currentFormat = nil
        currentDurationS = 0
        activeNodeSampleOrigin = 0
        activeSegmentStartS = 0
        activeScheduledFrameCount = 0
        activeEntry = nil
        scheduledNextEntry = nil
        withLock {
            self.lockedKey = nil
            self.lockedFormat = nil
            self.lockedGainDb = nil
        }
        emit(makeEvent(kind: "error", key: item.key, reason: reason, errorKind: kind))
    }

    private func handleSetNextLocked(_ item: MediaItemU?) {
        guard !released else { return }
        nextItem = item
        if let newItem = item, let nextStreamURL = Self.streamAudioURL(for: newItem) {
            if streamPlayer.isActive {
                streamPlayer.setNextStream(key: newItem.key, audioURL: nextStreamURL)
            }
        } else {
            streamPlayer.clearNextStream()
        }
        guard !fadeActive else {
            // Recorded only; the engine resyncs the slot after the fade ends or is cancelled.
            log.info("setNext recorded during crossfade")
            return
        }
        guard let newItem = item else {
            if scheduledNextEntry != nil {
                log.info("clearing gapless next: rescheduling active track")
                let position = accuratePlayerPositionLocked()
                let wasPlaying = localPlaying
                _ = rescheduleActiveLocked(fromPositionS: position, resumePlaying: wasPlaying)
            }
            return
        }
        if let existing = scheduledNextEntry, existing.item.key == newItem.key {
            return
        }
        if scheduledNextEntry != nil {
            log.info("replacing gapless next: rescheduling active track")
            let position = accuratePlayerPositionLocked()
            let wasPlaying = localPlaying
            _ = rescheduleActiveLocked(fromPositionS: position, resumePlaying: wasPlaying)
            return
        }
        scheduleGaplessNextLocked()
    }

    private func scheduleGaplessNextLocked() {
        guard !released, !fadeActive, let item = nextItem, activeEntry != nil else {
            return
        }
        let url: URL
        let file: AVAudioFile
        switch openAudioFile(for: item) {
        case .ok(let openedURL, let openedFile):
            url = openedURL
            file = openedFile
        case .failure(let reason):
            log.info("gapless next \(item.key, privacy: .public) not scheduled: \(reason, privacy: .public)")
            return
        }
        let format = file.processingFormat
        guard formatsMatch(activeFileFormat, format) else {
            log.info("gapless next \(item.key, privacy: .public) skipped: format differs from active track")
            return
        }
        let durationS = Double(file.length) / format.sampleRate
        let formatInfo = makeFormatInfo(url: url, format: format)
        let gainDb = replayGainDb(for: item, chain: lockedDspChainValue())
        let epoch = loadEpoch
        let entryId = allocateEntryId()
        let entry = PlaybackEntry(
            id: entryId,
            epoch: epoch,
            item: item,
            gainDb: gainDb,
            format: formatInfo,
            durationS: durationS,
            url: url,
            file: file,
            fileFormat: format
        )
        let node = activeNode
        node.scheduleFile(
            file,
            at: nil,
            completionCallbackType: .dataPlayedBack
        ) { [weak self] _ in
            self?.entryCompleted(epoch: epoch, entryId: entryId)
        }
        scheduledNextEntry = entry
        log.info("gapless next scheduled: \(item.key, privacy: .public)")
    }

    private func promoteScheduledNextLocked(_ next: PlaybackEntry) {
        let now = Self.uptime()
        activeEntry = next
        scheduledNextEntry = nil
        nextItem = nil
        activeFileFormat = next.fileFormat
        currentItem = next.item
        currentGainDb = next.gainDb
        let previousFormat = currentFormat
        currentFormat = next.format
        currentDurationS = next.durationS
        activeNodeSampleOrigin += activeScheduledFrameCount
        activeSegmentStartS = 0
        activeScheduledFrameCount = next.file.length
        currentBasePositionS = 0
        currentAnchorUptime = now
        setLocalPlayingLocked(true)
        withLock {
            self.lockedKey = next.item.key
            self.lockedIsStream = Self.isStreamSource(next.item.source)
            self.lockedFormat = next.format
            self.lockedGainDb = next.gainDb
        }
        applyActiveNodeVolumeLocked()
        lastPolledPositionS = -1
        log.info("gapless advanced to \(next.item.key, privacy: .public)")
        emit(makeEvent(kind: "advanced", key: next.item.key))
        if next.durationS > 0 {
            lastEmittedDurationS = next.durationS
            emit(makeEvent(kind: "duration", durationS: next.durationS))
        }
        if previousFormat != next.format {
            emit(makeEvent(kind: "stream_info", streamInfo: currentStreamInfo()))
        }
    }

    private func handleSeekLocked(positionMs: UInt64) {
        guard !released, currentItem != nil else { return }
        let targetS = Double(positionMs) / 1000.0
        if streamPlayer.isActive {
            log.info("seek stream to \(targetS)s")
            streamPlayer.seek(seconds: targetS)
            currentBasePositionS = targetS
            currentAnchorUptime = Self.uptime()
            lastPolledPositionS = -1
            return
        }
        if let pump = activePcmPump {
            log.info("seek rust-pcm to \(targetS)s")
            let wasPlaying = localPlaying
            loadEpoch &+= 1
            let epoch = loadEpoch
            pump.stop()
            activeNode.stop()
            let landed = (try? pump.seek(seconds: targetS)) ?? targetS
            activeNodeSampleOrigin = 0
            activeSegmentStartS = landed
            currentBasePositionS = landed
            currentAnchorUptime = Self.uptime()
            setLocalPlayingLocked(wasPlaying)
            applyActiveNodeVolumeLocked()
            pump.start(on: activeNode) { [weak self] in
                self?.audioQueue.async { [weak self] in
                    guard let self = self, !self.released, self.loadEpoch == epoch else { return }
                    self.finishActivePlaybackAtEndLocked()
                }
            }
            if wasPlaying && ensureEngineStartedLocked() {
                activeNode.play()
            }
            lastPolledPositionS = -1
            return
        }
        guard activeEntry != nil else { return }
        if fadeActive {
            cancelCrossfadeLocked(restoreVol: lockedVolumeValue(), muted: lockedMutedValue())
        }
        log.info("seek to \(targetS)s")
        let wasPlaying = localPlaying
        _ = rescheduleActiveLocked(fromPositionS: targetS, resumePlaying: wasPlaying)
        lastPolledPositionS = -1
    }

    @discardableResult
    private func rescheduleActiveLocked(fromPositionS target: Double?, resumePlaying: Bool) -> Bool {
        guard !released, let active = activeEntry, let item = currentItem else { return false }
        let url: URL
        let file: AVAudioFile
        switch openAudioFile(for: item) {
        case .ok(let openedURL, let openedFile):
            url = openedURL
            file = openedFile
        case .failure(let reason):
            log.error("reschedule failed: \(reason, privacy: .public)")
            return false
        }
        let format = file.processingFormat
        guard formatsMatch(activeFileFormat, format) else {
            log.error("reschedule skipped: file format changed while playing")
            return false
        }
        let durationS = Double(file.length) / format.sampleRate
        let requested = target ?? accuratePlayerPositionLocked()
        let targetS: Double
        if durationS > 0 {
            targetS = min(max(requested, 0), durationS)
        } else {
            targetS = max(requested, 0)
        }
        loadEpoch &+= 1
        let epoch = loadEpoch
        let node = activeNode
        node.stop()
        scheduledNextEntry = nil
        let startFrame = framePosition(
            forSeconds: targetS,
            sampleRate: format.sampleRate,
            length: file.length
        )
        let remaining = file.length - startFrame
        guard remaining > 0 else { return false }
        let frameCount = AVAudioFrameCount(min(remaining, AVAudioFramePosition(UInt32.max)))
        let entryId = allocateEntryId()
        let entry = PlaybackEntry(
            id: entryId,
            epoch: epoch,
            item: item,
            gainDb: currentGainDb,
            format: active.format,
            durationS: durationS > 0 ? durationS : active.durationS,
            url: url,
            file: file,
            fileFormat: format
        )
        if startFrame > 0 {
            node.scheduleSegment(
                file,
                startingFrame: startFrame,
                frameCount: frameCount,
                at: nil,
                completionCallbackType: .dataPlayedBack
            ) { [weak self] _ in
                self?.entryCompleted(epoch: epoch, entryId: entryId)
            }
        } else {
            node.scheduleFile(
                file,
                at: nil,
                completionCallbackType: .dataPlayedBack
            ) { [weak self] _ in
                self?.entryCompleted(epoch: epoch, entryId: entryId)
            }
        }
        let actualStartS = entry.durationS > 0
            ? min(max(Double(startFrame) / format.sampleRate, 0), entry.durationS)
            : max(Double(startFrame) / format.sampleRate, 0)
        activeEntry = entry
        activeFileFormat = format
        currentDurationS = entry.durationS
        activeNodeSampleOrigin = 0
        activeSegmentStartS = actualStartS
        activeScheduledFrameCount = remaining
        currentBasePositionS = actualStartS
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(resumePlaying)
        applyActiveNodeVolumeLocked()
        if resumePlaying {
            guard ensureEngineStartedLocked() else {
                setLocalPlayingLocked(false)
                return false
            }
            node.play()
        }
        if nextItem != nil {
            scheduleGaplessNextLocked()
        }
        lastPolledPositionS = -1
        return true
    }

    private func handleStopLocked() {
        fadeGeneration &+= 1
        fadeActive = false
        fadeKey = nil
        fadeIncoming = nil
        fadeDurationS = 0
        fadeStartUptime = 0
        loadEpoch &+= 1
        streamPlayer.stop()
        activePcmPump?.stop()
        activePcmPump = nil
        if engine.isRunning {
            engine.stop()
        }
        primaryNode.stop()
        spareNode.stop()
        primaryNode.volume = 0
        spareNode.volume = 0
        activeUsesSpare = false
        activeEntry = nil
        scheduledNextEntry = nil
        nextItem = nil
        activeFileFormat = nil
        setLocalPlayingLocked(false)
        currentItem = nil
        currentGainDb = nil
        currentFormat = nil
        currentDurationS = 0
        currentBasePositionS = 0
        activeNodeSampleOrigin = 0
        activeSegmentStartS = 0
        activeScheduledFrameCount = 0
        interruptionPaused = false
        interruptionWasPlaying = false
        lastPolledPositionS = -1
        lastEmittedDurationS = -1
        withLock {
            self.lockedFadeAbort = false
            self.lockedKey = nil
            self.lockedIsStream = false
            self.lockedFormat = nil
            self.lockedGainDb = nil
        }
        log.info("stopped")
    }

    private func shutdownLocked() {
        fadeGeneration &+= 1
        fadeActive = false
        fadeKey = nil
        fadeIncoming = nil
        pollToken &+= 1
        loadEpoch &+= 1
        streamPlayer.stop()
        activePcmPump?.stop()
        activePcmPump = nil
        if engine.isRunning {
            engine.stop()
        }
        primaryNode.stop()
        spareNode.stop()
        activeEntry = nil
        scheduledNextEntry = nil
        nextItem = nil
        currentItem = nil
        setLocalPlayingLocked(false)
        activeNodeSampleOrigin = 0
        activeSegmentStartS = 0
        activeScheduledFrameCount = 0
        if let observer = configObserver {
            NotificationCenter.default.removeObserver(observer)
            configObserver = nil
        }
        session.deactivate()
        withLock {
            self.sink = nil
            self.started = false
            self.released = true
            self.lockedFadeAbort = false
        }
        log.info("backend shutdown")
    }

    // MARK: - Completion callbacks / gapless advance

    private func entryCompleted(epoch: UInt64, entryId: UInt64) {
        audioQueue.async { [weak self] in
            self?.processEntryCompletionLocked(epoch: epoch, entryId: entryId)
        }
    }

    private func processEntryCompletionLocked(epoch: UInt64, entryId: UInt64) {
        guard !released, epoch == loadEpoch else { return }
        if fadeActive {
            if case .file(let incomingEntry) = fadeIncoming?.payload, entryId == incomingEntry.id {
                log.info("incoming track ended during crossfade")
                if commitCrossfadeLocked() {
                    finishActivePlaybackAtEndLocked()
                } else if lockedFadeAbortRequested() {
                    cancelCrossfadeLocked(restoreVol: lockedVolumeValue(), muted: lockedMutedValue())
                } else {
                    abandonFadeLocked("incoming track ended during fade")
                }
                return
            }
            if let active = activeEntry, entryId == active.id {
                log.info("outgoing track ended during crossfade")
                if commitCrossfadeLocked() {
                    return
                }
                if lockedFadeAbortRequested() {
                    cancelCrossfadeLocked(restoreVol: lockedVolumeValue(), muted: lockedMutedValue())
                } else {
                    abandonFadeLocked("outgoing track ended before spare was ready")
                }
                clearGaplessNextLocked()
                finishActivePlaybackAtEndLocked()
                return
            }
        }
        guard let active = activeEntry, entryId == active.id else { return }
        if let next = scheduledNextEntry {
            promoteScheduledNextLocked(next)
            return
        }
        clearGaplessNextLocked()
        finishActivePlaybackAtEndLocked()
    }

    private func clearGaplessNextLocked() {
        scheduledNextEntry = nil
        nextItem = nil
    }

    private func finishActivePlaybackAtEndLocked() {
        if !streamPlayer.isActive && engine.isRunning {
            engine.pause()
        }
        setLocalPlayingLocked(false)
        currentBasePositionS = currentDurationS
        currentAnchorUptime = Self.uptime()
        log.info("ended \(self.currentItem?.key ?? "-", privacy: .public)")
        emit(makeEvent(kind: "ended"))
    }

    // MARK: - Pause / resume / volume / DSP

    @discardableResult
    private func applyPausedLocked(_ paused: Bool) -> Bool {
        if streamPlayer.isActive {
            if paused {
                if !localPlaying { return false }
                currentBasePositionS = streamPlayer.currentPositionSeconds() ?? currentBasePositionS
                currentAnchorUptime = Self.uptime()
                streamPlayer.setPaused(true)
                setLocalPlayingLocked(false)
                emit(makeEvent(kind: "pause", paused: true))
                return true
            }
            if localPlaying { return false }
            guard currentItem != nil else { return false }
            session.activate()
            currentAnchorUptime = Self.uptime()
            streamPlayer.setPaused(false)
            setLocalPlayingLocked(true)
            emit(makeEvent(kind: "pause", paused: false))
            return true
        }
        if paused {
            if !localPlaying {
                if fadeActive {
                    cancelCrossfadeLocked(restoreVol: lockedVolumeValue(), muted: lockedMutedValue())
                }
                return false
            }
            currentBasePositionS = accuratePlayerPositionLocked()
            currentAnchorUptime = Self.uptime()
            if fadeActive {
                cancelCrossfadeLocked(restoreVol: lockedVolumeValue(), muted: lockedMutedValue())
            }
            activeNode.pause()
            if engine.isRunning {
                engine.pause()
            }
            setLocalPlayingLocked(false)
            log.info("paused at \(self.currentBasePositionS)")
            emit(makeEvent(kind: "pause", paused: true))
            return true
        }
        if localPlaying {
            return false
        }
        guard currentItem != nil, (activeEntry != nil || activePcmPump != nil) else {
            return false
        }
        guard ensureEngineStartedLocked() else { return false }
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(true)
        activeNode.play()
        log.info("resumed")
        emit(makeEvent(kind: "pause", paused: false))
        return true
    }

    private func accuratePlayerPositionLocked() -> Double {
        if streamPlayer.isActive, let s = streamPlayer.currentPositionSeconds() {
            return s
        }
        if (activeEntry != nil || activePcmPump != nil),
           let nodeTime = activeNode.lastRenderTime,
           nodeTime.isSampleTimeValid,
           let playerTime = activeNode.playerTime(forNodeTime: nodeTime),
           playerTime.isSampleTimeValid,
           playerTime.sampleRate > 0 {
            let playedFrames = playerTime.sampleTime - activeNodeSampleOrigin
            if playedFrames >= 0 {
                let samplePos = activeSegmentStartS + (Double(playedFrames) / playerTime.sampleRate)
                if samplePos.isFinite {
                    if currentDurationS > 0 {
                        return min(max(samplePos, 0), currentDurationS)
                    }
                    return max(samplePos, 0)
                }
            }
        }
        return currentPositionLocked()
    }

    private func currentPositionLocked() -> Double {
        if streamPlayer.isActive {
            if let s = streamPlayer.currentPositionSeconds() {
                currentBasePositionS = s
                return currentDurationS > 0 ? min(max(s, 0), currentDurationS) : max(s, 0)
            }
            return currentBasePositionS
        }
        var position = currentBasePositionS
        if localPlaying && (activeEntry != nil || activePcmPump != nil) {
            position += max(0, Self.uptime() - currentAnchorUptime)
        }
        if currentDurationS > 0 {
            position = min(max(position, 0), currentDurationS)
        }
        return max(position, 0)
    }

    /// Linear volume with the per-track ReplayGain dB folded in, clipped to `0...1`.
    ///
    /// `AVAudioPlayerNode.volume` is capped at 1.0, so a positive ReplayGain boost cannot
    /// push past unity (no clipping); attenuation and the app volume combine linearly.
    private func scaledVolume(linear: Double, gainDb: Double?, muted: Bool) -> Double {
        if muted { return 0 }
        let base = min(max(linear, 0), 1)
        let db = gainDb ?? 0
        let factor = db.isFinite ? pow(10.0, db / 20.0) : 1.0
        let combined = base * factor
        guard combined.isFinite else { return 0 }
        return min(max(combined, 0), 1)
    }

    private func applyActiveNodeVolumeLocked() {
        guard activeEntry != nil || activePcmPump != nil || currentItem != nil else { return }
        let volume = scaledVolume(
            linear: lockedVolumeValue(),
            gainDb: currentGainDb,
            muted: lockedMutedValue()
        )
        if streamPlayer.isActive {
            streamPlayer.setVolume(Float(volume))
        } else {
            activeNode.volume = Float(volume)
        }
    }

    private func applyDspLocked(_ chain: DspChainU) {
        IosPeqMapper.configure(eq: eqNode, chain: chain.peq)
        streamPlayer.setPeqChain(chain.peq)
        let gain = currentItem.flatMap { replayGainDb(for: $0, chain: chain) }
        currentGainDb = gain
        if var incoming = fadeIncoming {
            incoming.gainDb = replayGainDb(for: incoming.item, chain: chain)
            fadeIncoming = incoming
        }
        if var next = scheduledNextEntry {
            next.gainDb = replayGainDb(for: next.item, chain: chain)
            scheduledNextEntry = next
        }
        withLock {
            self.lockedDspChain = chain
            self.lockedGainDb = gain
        }
        if !fadeActive {
            applyActiveNodeVolumeLocked()
        }
        log.info("DSP applied: peq=\(chain.peq != nil) replayGainMode=\(chain.replayGainMode, privacy: .public) gainDb=\(gain ?? 0)")
    }

    // MARK: - Engine-driven fade (two AVAudioPlayerNodes)

    private func beginCrossfadeLocked(next: MediaItemU, durationMs: UInt64) throws -> UnitU {
        if released {
            throw ForeignCallErrorU.Failed(message: "backend released")
        }
        if durationMs == 0 {
            throw ForeignCallErrorU.Failed(message: "crossfade duration must be positive")
        }
        if fadeActive {
            throw ForeignCallErrorU.Failed(message: "crossfade already active")
        }
        guard currentItem != nil, (activeEntry != nil || activePcmPump != nil) else {
            throw ForeignCallErrorU.Failed(message: "no current track for crossfade")
        }
        if !engine.isRunning {
            guard ensureEngineStartedLocked() else {
                throw ForeignCallErrorU.Failed(message: "audio engine is not running")
            }
        }
        let incomingNode = inactiveNode
        let incomingBus = inactiveNodeBus
        let epoch = loadEpoch
        let gainDb = replayGainDb(for: next, chain: lockedDspChainValue())
        let now = Self.uptime()

        if let url = resolvedLocalURL(for: next),
           Self.rustPcmExtensions.contains(url.pathExtension.lowercased())
        {
            guard fileManager.fileExists(atPath: url.path) else {
                throw ForeignCallErrorU.Failed(message: "File not found: \(url.lastPathComponent)")
            }
            let pump: IosRustPcmPump
            do {
                pump = try IosRustPcmPump(path: url.path)
            } catch {
                throw ForeignCallErrorU.Failed(message: error.localizedDescription)
            }
            let format = pump.format
            incomingNode.stop()
            connectNodeLocked(incomingNode, bus: incomingBus, format: format, force: false)
            incomingNode.volume = 0
            fadeGeneration &+= 1
            let generation = fadeGeneration
            withLock { self.lockedFadeAbort = false }
            fadeActive = true
            fadeKey = next.key
            fadeIncoming = FadeIncoming(
                payload: .pcm(item: next, pump: pump, gainDb: gainDb),
                startedUptime: now
            )
            fadeDurationS = max(0.001, Double(durationMs) / 1000.0)
            fadeStartUptime = now
            pump.start(on: incomingNode) { [weak self] in
                self?.audioQueue.async { [weak self] in
                    guard let self = self, !self.released, self.loadEpoch == epoch else { return }
                    if self.activePcmPump === pump {
                        self.finishActivePlaybackAtEndLocked()
                    }
                }
            }
            incomingNode.play()
            applyFadeVolumesLocked(t: 0)
            log.info("crossfade begin (rust-pcm): \(next.key, privacy: .public) durationMs=\(durationMs) format=\(pump.formatInfo.format, privacy: .public) \(pump.formatInfo.rate)Hz")
            scheduleFadeTickLocked(generation: generation)
            return UnitU()
        }

        let url: URL
        let file: AVAudioFile
        switch openAudioFile(for: next) {
        case .ok(let openedURL, let openedFile):
            url = openedURL
            file = openedFile
        case .failure(let reason):
            throw ForeignCallErrorU.Failed(message: reason)
        }
        let format = file.processingFormat
        let durationS = Double(file.length) / format.sampleRate
        guard durationS > 0, format.sampleRate > 0, format.channelCount > 0 else {
            throw ForeignCallErrorU.Failed(message: "incoming track has no playable audio")
        }
        incomingNode.stop()
        connectNodeLocked(incomingNode, bus: incomingBus, format: format, force: false)
        let formatInfo = makeFormatInfo(url: url, format: format)
        let entryId = allocateEntryId()
        let entry = PlaybackEntry(
            id: entryId,
            epoch: epoch,
            item: next,
            gainDb: gainDb,
            format: formatInfo,
            durationS: durationS,
            url: url,
            file: file,
            fileFormat: format
        )
        incomingNode.volume = 0
        incomingNode.scheduleFile(
            file,
            at: nil,
            completionCallbackType: .dataPlayedBack
        ) { [weak self] _ in
            self?.entryCompleted(epoch: epoch, entryId: entryId)
        }
        fadeGeneration &+= 1
        let generation = fadeGeneration
        withLock { self.lockedFadeAbort = false }
        fadeActive = true
        fadeKey = next.key
        fadeIncoming = FadeIncoming(payload: .file(entry), startedUptime: now)
        fadeDurationS = max(0.001, Double(durationMs) / 1000.0)
        fadeStartUptime = now
        incomingNode.play()
        applyFadeVolumesLocked(t: 0)
        log.info("crossfade begin: \(next.key, privacy: .public) durationMs=\(durationMs) format=\(formatInfo.format, privacy: .public) \(formatInfo.rate)Hz")
        scheduleFadeTickLocked(generation: generation)
        return UnitU()
    }

    private func scheduleFadeTickLocked(generation: UInt64) {
        audioQueue.asyncAfter(deadline: .now() + .milliseconds(40)) { [weak self] in
            guard let self = self, self.fadeGeneration == generation else { return }
            self.fadeTickLocked(generation: generation)
        }
    }

    private func fadeTickLocked(generation: UInt64) {
        guard generation == fadeGeneration, fadeActive else { return }
        if lockedFadeAbortRequested() {
            cancelCrossfadeLocked(restoreVol: lockedVolumeValue(), muted: lockedMutedValue())
            return
        }
        let elapsed = max(0, Self.uptime() - fadeStartUptime)
        let t = fadeDurationS <= 0 ? 1.0 : min(max(elapsed / fadeDurationS, 0), 1.0)
        applyFadeVolumesLocked(t: t)
        if t >= 1.0 {
            if !commitCrossfadeLocked() {
                abandonFadeLocked("fade could not complete")
            }
            return
        }
        scheduleFadeTickLocked(generation: generation)
    }

    /// The equal-power curve matching `azurose_core::backend::equal_power_gains`:
    /// `(cos(t·π/2))^(1/3)` out, `(sin(t·π/2))^(1/3)` in.
    private func equalPowerGains(t: Double, baseVol: Double) -> (fadeOut: Double, fadeIn: Double) {
        let clampedT = min(max(t, 0), 1)
        let base = min(max(baseVol, 0), 1)
        let theta = clampedT * (Double.pi / 2.0)
        let fadeOut = base * pow(max(cos(theta), 0), 1.0 / 3.0)
        let fadeIn = base * pow(max(sin(theta), 0), 1.0 / 3.0)
        return (fadeOut, fadeIn)
    }

    private func applyFadeVolumesLocked(t: Double) {
        guard let incoming = fadeIncoming else { return }
        let gains = equalPowerGains(t: t, baseVol: 1.0)
        let volume = lockedVolumeValue()
        let muted = lockedMutedValue()
        let outgoingBase = scaledVolume(linear: volume, gainDb: currentGainDb, muted: muted)
        let incomingBase = scaledVolume(
            linear: volume,
            gainDb: incoming.gainDb,
            muted: muted
        )
        activeNode.volume = Float(min(max(outgoingBase * gains.fadeOut, 0), 1))
        inactiveNode.volume = Float(min(max(incomingBase * gains.fadeIn, 0), 1))
    }

    @discardableResult
    private func commitCrossfadeLocked() -> Bool {
        guard fadeActive, let incoming = fadeIncoming, !lockedFadeAbortRequested() else {
            return false
        }
        fadeGeneration &+= 1
        fadeActive = false
        let now = Self.uptime()
        let elapsedIncoming = max(0, now - incoming.startedUptime)
        let maxPosition = incoming.durationS > 0 ? incoming.durationS : elapsedIncoming
        let positionS = min(max(elapsedIncoming, 0), maxPosition)
        activePcmPump?.stop()
        activePcmPump = nil
        let outgoing = activeNode
        outgoing.stop()
        outgoing.volume = 0
        activeUsesSpare.toggle()
        switch incoming.payload {
        case .file(let entry):
            activeEntry = entry
            activePcmPump = nil
            activeScheduledFrameCount = entry.file.length
        case .pcm(_, let pump, _):
            activeEntry = nil
            activePcmPump = pump
            activeScheduledFrameCount = 0
        }
        activeFileFormat = incoming.fileFormat
        scheduledNextEntry = nil
        nextItem = nil
        currentItem = incoming.item
        currentGainDb = incoming.gainDb
        let previousFormat = currentFormat
        currentFormat = incoming.format
        currentDurationS = incoming.durationS
        activeNodeSampleOrigin = 0
        activeSegmentStartS = 0
        currentBasePositionS = positionS
        currentAnchorUptime = now
        // The incoming node was already playing during the fade; pause cancels the fade
        // before it can reach this point.
        setLocalPlayingLocked(true)
        fadeKey = nil
        fadeIncoming = nil
        fadeDurationS = 0
        fadeStartUptime = 0
        withLock {
            self.lockedKey = incoming.item.key
            self.lockedIsStream = Self.isStreamSource(incoming.item.source)
            self.lockedFormat = incoming.format
            self.lockedGainDb = incoming.gainDb
        }
        applyActiveNodeVolumeLocked()
        lastPolledPositionS = -1
        let swap = CrossfadeSwapU(
            key: incoming.item.key,
            positionS: positionS,
            durationS: incoming.durationS > 0 ? incoming.durationS : nil,
            stream: currentStreamInfo()
        )
        log.info("crossfade completed: \(incoming.item.key, privacy: .public) position=\(positionS)")
        emit(makeEvent(kind: "crossfade_completed", swap: swap))
        if previousFormat != incoming.format && incoming.durationS > 0 {
            lastEmittedDurationS = incoming.durationS
            emit(makeEvent(kind: "duration", durationS: incoming.durationS))
        }
        return true
    }

    private func cancelCrossfadeLocked(restoreVol: Double, muted: Bool) {
        fadeGeneration &+= 1
        let wasActive = fadeActive
        if case .pcm(_, let pump, _) = fadeIncoming?.payload {
            pump.stop()
        }
        fadeActive = false
        fadeKey = nil
        fadeIncoming = nil
        fadeDurationS = 0
        fadeStartUptime = 0
        if wasActive || inactiveNode.volume > 0 {
            inactiveNode.stop()
            inactiveNode.volume = 0
        }
        withLock {
            self.lockedVolume = min(max(restoreVol, 0), 1)
            self.lockedMuted = muted
            self.lockedFadeAbort = false
        }
        applyActiveNodeVolumeLocked()
        if wasActive {
            log.info("crossfade cancelled")
        }
    }

    private func abandonFadeLocked(_ reason: String) {
        cancelCrossfadeLocked(restoreVol: lockedVolumeValue(), muted: lockedMutedValue())
        log.warning("crossfade failed: \(reason, privacy: .public)")
        emit(makeEvent(kind: "crossfade_failed", reason: reason))
    }

    // MARK: - Session events

    private func requestEngineCommand(_ command: EngineCommandU) {
        commandQueue.async {
            do {
                try engineSend(command: command)
            } catch {
                log.error("engineSend(\(String(describing: command), privacy: .public)) failed: \(String(describing: error), privacy: .public)")
            }
        }
    }

    private func handleInterruptionBeganLocked() {
        guard !released else { return }
        if localPlaying {
            interruptionPaused = true
            interruptionWasPlaying = true
            log.info("interruption began while playing; pausing locally")
            applyPausedLocked(true)
        } else {
            interruptionPaused = false
            interruptionWasPlaying = false
            log.info("interruption began while not playing")
        }
    }

    private func handleInterruptionEndedLocked(shouldResume: Bool) {
        guard !released else { return }
        session.activate()
        let resume = shouldResume
            && interruptionPaused
            && interruptionWasPlaying
            && !localPlaying
            && currentItem != nil
        interruptionPaused = false
        interruptionWasPlaying = false
        if resume {
            log.info("interruption ended with shouldResume; asking the engine to resume")
            requestEngineCommand(.togglePlayPause)
        } else {
            log.info("interruption ended; staying paused (shouldResume=\(shouldResume))")
        }
    }

    private func handleRouteChangedLocked(_ reason: AVAudioSession.RouteChangeReason) {
        guard !released else { return }
        if reason == .oldDeviceUnavailable {
            log.info("output route removed (oldDeviceUnavailable); pausing playback")
            interruptionPaused = false
            interruptionWasPlaying = false
            applyPausedLocked(true)
        }
        refreshSessionInfoLocked(force: true)
    }

    private func refreshSessionInfoLocked(force: Bool) {
        guard !released else { return }
        let snapshot = session.outputSnapshot()
        let changed = force
            || lastRouteName != snapshot.routeName
            || abs(lastSessionSampleRate - snapshot.sampleRate) > 0.01
            || lastSessionChannels != snapshot.channels
        guard changed else { return }
        lastRouteName = snapshot.routeName
        lastSessionSampleRate = snapshot.sampleRate
        lastSessionChannels = snapshot.channels
        log.info("output refresh: route=\(snapshot.routeName, privacy: .public) rate=\(snapshot.sampleRate) channels=\(snapshot.channels)")
        emit(makeEvent(kind: "devices_changed", devices: outputs()))
        emit(makeEvent(kind: "status", status: currentOutputStatus()))
        if currentItem != nil {
            emit(makeEvent(kind: "stream_info", streamInfo: currentStreamInfo()))
        }
    }

    private func handleMediaServicesResetLocked() {
        guard !released else { return }
        log.error("handling AVAudioSession mediaServicesWereReset; recreating AVAudioEngine graph")
        let savedPosition = accuratePlayerPositionLocked()
        let savedPlaying = localPlaying
        if fadeActive {
            abandonFadeLocked("media services were reset")
        }
        // Snapshot position before tearing down the orphaned engine/nodes so
        // handleConfigurationChangeLocked restores from the right offset.
        currentBasePositionS = savedPosition
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(savedPlaying)
        recreateGraphLocked()
        if let fileRate = activeFileFormat?.sampleRate, fileRate > 0, currentItem != nil {
            session.prepareForPlayback(sampleRate: fileRate)
        } else {
            session.configureCategory()
        }
        if currentItem != nil, (activeEntry != nil || activePcmPump != nil) {
            handleConfigurationChangeLocked(forceRebuild: true)
        } else {
            refreshSessionInfoLocked(force: true)
        }
    }

    private func handleConfigurationChangeLocked(forceRebuild: Bool = false) {
        guard !released else { return }
        guard let item = currentItem, (activeEntry != nil || activePcmPump != nil) else { return }
        let hardware = hardwareFormatLocked()
        let formatUnchanged = graphHardwareSampleRate > 0
            && abs(hardware.sampleRate - graphHardwareSampleRate) < 0.5
            && hardware.channelCount == graphHardwareChannels
        if !forceRebuild && engine.isRunning && formatUnchanged {
            log.info("AVAudioEngine configuration change ignored (engine running, hardware format unchanged at \(hardware.sampleRate)Hz \(hardware.channelCount)ch)")
            refreshSessionInfoLocked(force: false)
            return
        }
        log.info("AVAudioEngine configuration change (force=\(forceRebuild)); rebuilding graph for \(hardware.sampleRate)Hz \(hardware.channelCount)ch")
        let position = accuratePlayerPositionLocked()
        let wasPlaying = localPlaying
        if fadeActive {
            abandonFadeLocked("audio output configuration changed")
        }
        if engine.isRunning {
            engine.stop()
        }
        if let pump = activePcmPump {
            pump.stop()
            primaryNode.stop()
            spareNode.stop()
            loadEpoch &+= 1
            let epoch = loadEpoch
            let format = pump.format
            rebuildGraphConnectionsLocked(activeFormat: format, spareTargetFormat: nil, force: true)
            let actualStartS = (try? pump.seek(seconds: position)) ?? position
            activeFileFormat = format
            activeNodeSampleOrigin = 0
            activeSegmentStartS = actualStartS
            activeScheduledFrameCount = 0
            currentBasePositionS = actualStartS
            currentAnchorUptime = Self.uptime()
            setLocalPlayingLocked(wasPlaying)
            applyActiveNodeVolumeLocked()
            pump.start(on: activeNode) { [weak self] in
                self?.audioQueue.async { [weak self] in
                    guard let self = self, !self.released, self.loadEpoch == epoch else { return }
                    self.finishActivePlaybackAtEndLocked()
                }
            }
            if wasPlaying {
                guard ensureEngineStartedLocked() else {
                    emit(makeEvent(
                        kind: "error",
                        key: item.key,
                        reason: "Audio output failed to restart after a configuration change",
                        errorKind: "output"
                    ))
                    setLocalPlayingLocked(false)
                    return
                }
                activeNode.play()
            }
            lastPolledPositionS = -1
            emit(makeEvent(kind: "stream_info", streamInfo: currentStreamInfo()))
            emit(makeEvent(kind: "status", status: currentOutputStatus()))
            log.info("rust-pcm graph rebuilt after configuration change at \(actualStartS)s playing=\(wasPlaying)")
            return
        }
        primaryNode.stop()
        spareNode.stop()
        loadEpoch &+= 1
        let epoch = loadEpoch
        let savedNext = nextItem
        activeEntry = nil
        scheduledNextEntry = nil
        withLock { self.lockedFadeAbort = false }

        let reopenURL: URL
        let reopenFile: AVAudioFile
        switch openAudioFile(for: item) {
        case .ok(let openedURL, let openedFile):
            reopenURL = openedURL
            reopenFile = openedFile
        case .failure(let reason):
            log.error("configuration change: could not reopen current track: \(reason, privacy: .public)")
            emit(makeEvent(
                kind: "error",
                key: item.key,
                reason: "Audio output changed and the current track could not be reloaded: \(reason)",
                errorKind: "output"
            ))
            setLocalPlayingLocked(false)
            return
        }
        let format = reopenFile.processingFormat
        let durationS = Double(reopenFile.length) / format.sampleRate
        let formatInfo = makeFormatInfo(url: reopenURL, format: format)
        let gainDb = replayGainDb(for: item, chain: lockedDspChainValue())
        rebuildGraphConnectionsLocked(
            activeFormat: format,
            spareTargetFormat: nil,
            force: true
        )
        let startS = min(max(position, 0), max(0, durationS))
        let entryId = allocateEntryId()
        let entry = PlaybackEntry(
            id: entryId,
            epoch: epoch,
            item: item,
            gainDb: gainDb,
            format: formatInfo,
            durationS: durationS,
            url: reopenURL,
            file: reopenFile,
            fileFormat: format
        )
        let node = activeNode
        let startFrame = framePosition(
            forSeconds: startS,
            sampleRate: format.sampleRate,
            length: reopenFile.length
        )
        let remaining = reopenFile.length - startFrame
        guard remaining > 0 else {
            setLocalPlayingLocked(false)
            return
        }
        let frameCount = AVAudioFrameCount(min(remaining, AVAudioFramePosition(UInt32.max)))
        if startFrame > 0 {
            node.scheduleSegment(
                reopenFile,
                startingFrame: startFrame,
                frameCount: frameCount,
                at: nil,
                completionCallbackType: .dataPlayedBack
            ) { [weak self] _ in
                self?.entryCompleted(epoch: epoch, entryId: entryId)
            }
        } else {
            node.scheduleFile(
                reopenFile,
                at: nil,
                completionCallbackType: .dataPlayedBack
            ) { [weak self] _ in
                self?.entryCompleted(epoch: epoch, entryId: entryId)
            }
        }
        let actualStartS = min(
            max(Double(startFrame) / format.sampleRate, 0),
            max(0, durationS)
        )
        activeEntry = entry
        activeFileFormat = format
        currentGainDb = gainDb
        currentFormat = formatInfo
        currentDurationS = durationS
        activeNodeSampleOrigin = 0
        activeSegmentStartS = actualStartS
        activeScheduledFrameCount = remaining
        currentBasePositionS = actualStartS
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(wasPlaying)
        nextItem = savedNext
        withLock {
            self.lockedFormat = formatInfo
            self.lockedGainDb = gainDb
        }
        applyActiveNodeVolumeLocked()
        if wasPlaying {
            guard ensureEngineStartedLocked() else {
                emit(makeEvent(
                    kind: "error",
                    key: item.key,
                    reason: "Audio output failed to restart after a configuration change",
                    errorKind: "output"
                ))
                setLocalPlayingLocked(false)
                return
            }
            node.play()
        }
        if savedNext != nil {
            scheduleGaplessNextLocked()
        }
        lastPolledPositionS = -1
        emit(makeEvent(kind: "stream_info", streamInfo: currentStreamInfo()))
        emit(makeEvent(kind: "status", status: currentOutputStatus()))
        log.info("graph rebuilt after configuration change at \(actualStartS)s playing=\(wasPlaying)")
    }

    // MARK: - Polling

    private func schedulePollLocked() {
        pollToken &+= 1
        let token = pollToken
        let state: (started: Bool, released: Bool, interval: UInt64) = withLock {
            (self.started, self.released, self.lockedPollIntervalMs)
        }
        guard state.started, !state.released, state.interval > 0, localPlaying else { return }
        let delay = Double(min(state.interval, 5_000)) / 1000.0
        audioQueue.asyncAfter(deadline: .now() + delay) { [weak self] in
            guard let self = self, self.pollToken == token, self.localPlaying else { return }
            self.pollLocked()
            self.schedulePollLocked()
        }
    }

    private func pollLocked() {
        guard !released else { return }
        guard currentItem != nil else { return }
        if streamPlayer.isActive {
            if let dur = streamPlayer.currentDurationSeconds(), dur > 0 {
                currentDurationS = dur
            }
            if localPlaying {
                streamPlayer.syncVideoToAudio(force: false)
            }
        }
        let position = currentPositionLocked()
        if lastPolledPositionS < 0 || abs(position - lastPolledPositionS) > 0.0005 {
            lastPolledPositionS = position
            emit(makeEvent(kind: "position", positionS: position))
        }
        if currentDurationS > 0 && currentDurationS != lastEmittedDurationS {
            lastEmittedDurationS = currentDurationS
            emit(makeEvent(kind: "duration", durationS: currentDurationS))
        }
    }
}
