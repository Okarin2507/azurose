import AVFoundation
import Dispatch
import Foundation
import os

let iosBackendLog = Logger(subsystem: "dev.okarin.azurose", category: "ios-backend")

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

    let stateLock = NSLock()
    var sink: EngineBackendEventSink?
    var started = false
    var released = false
    var lockedKey: String?
    var lockedIsStream = false
    var lockedFormat: AudioFormatInfoU?
    var lockedGainDb: Double?
    var lockedDspChain: DspChainU?
    var lockedVolume: Double = 1.0
    var lockedMuted = false
    var lockedPollIntervalMs: UInt64 = 250
    var lockedFadeAbort = false
    var lockedPlaying = false

    // MARK: - Queues and session

    static let audioQueueKey = DispatchSpecificKey<UInt8>()
    let audioQueue = DispatchQueue(label: "dev.okarin.azurose.audio", qos: .userInteractive)
    let commandQueue = DispatchQueue(
        label: "dev.okarin.azurose.audio-commands",
        qos: .userInitiated
    )
    let session = IosAudioSession.shared
    let fileManager = FileManager.default

    // MARK: - Audio graph

    var engine = AVAudioEngine()
    var primaryNode = AVAudioPlayerNode()
    var spareNode = AVAudioPlayerNode()
    var crossfadeMixer = AVAudioMixerNode()
    var eqNode = AVAudioUnitEQ(numberOfBands: IosPeqMapper.maxBands)

    var graphAttached = false
    var configObserver: NSObjectProtocol?
    var primaryFormat: AVAudioFormat?
    var spareFormat: AVAudioFormat?
    var activeUsesSpare = false
    var activeFileFormat: AVAudioFormat?
    var graphHardwareSampleRate: Double = 0
    var graphHardwareChannels: AVAudioChannelCount = 0

    // MARK: - Audio-queue playback state

    struct PlaybackEntry {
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

    struct FadeIncoming {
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

    enum LoadedAudioFile {
        case ok(url: URL, file: AVAudioFile)
        case failure(String)
    }

    var activeEntry: PlaybackEntry?
    var scheduledNextEntry: PlaybackEntry?
    var activePcmPump: IosRustPcmPump?
    var nextItem: MediaItemU?
    var loadEpoch: UInt64 = 0
    var entryCounter: UInt64 = 0
    var localPlaying = false
    var currentItem: MediaItemU?
    var currentGainDb: Double?
    var currentFormat: AudioFormatInfoU?
    var currentDurationS: Double = 0
    var currentBasePositionS: Double = 0
    var currentAnchorUptime: Double = 0
    var activeNodeSampleOrigin: AVAudioFramePosition = 0
    var activeSegmentStartS: Double = 0
    var activeScheduledFrameCount: AVAudioFramePosition = 0
    var lastPolledPositionS: Double = -1
    var lastEmittedDurationS: Double = -1
    var pollToken: UInt64 = 0
    var interruptionPaused = false
    var interruptionWasPlaying = false
    var lastRouteName: String?
    var lastSessionSampleRate: Double = 0
    var lastSessionChannels: Int = 0
    var fadeActive = false
    var fadeKey: String?
    var fadeIncoming: FadeIncoming?
    var fadeDurationS: Double = 0
    var fadeStartUptime: Double = 0
    var fadeGeneration: UInt64 = 0

    // MARK: - Stream & music-video state (YouTube Music)

    weak var videoTextureChannel: IosVideoTextureChannel?
    var videoEnabled = false
    var videoTextureAttached = false
    lazy var streamPlayer: IosStreamPlayer = IosStreamPlayer(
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
    static let rustPcmExtensions: Set<String> = [
        "dsf", "dff", "ogg", "oga",
    ]

    /// Extensions neither CoreAudio nor the embedded Rust decoders support yet.
    static let unsupportedExtensions: Set<String> = [
        "opus", "ape", "wv", "wma", "mpc", "tak", "tta",
    ]

    var activeNode: AVAudioPlayerNode { activeUsesSpare ? spareNode : primaryNode }
    var inactiveNode: AVAudioPlayerNode { activeUsesSpare ? primaryNode : spareNode }
    var activeNodeBus: AVAudioNodeBus { activeUsesSpare ? 1 : 0 }
    var inactiveNodeBus: AVAudioNodeBus { activeUsesSpare ? 0 : 1 }

    // MARK: - Init / teardown

    init() {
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

    func registerConfigObserverLocked() {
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

    func recreateGraphLocked() {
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
        iosBackendLog.info("recreated AVAudioEngine graph and audio units")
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
        iosBackendLog.info("backend started: gapless + backend-driven crossfade + PEQ")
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
}
