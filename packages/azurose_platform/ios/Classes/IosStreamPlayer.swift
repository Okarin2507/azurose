import AVFoundation
import CoreMedia
import Foundation
import UIKit
import os

private let streamLog = Logger(subsystem: "dev.okarin.azurose", category: "ios-stream")

/// Plays HTTPS audio streams (`.stream`) and paired music-video streams (`.streamWithVideo`) on
/// iOS through `AVPlayer` + `IosGooglevideoLoader`.
///
/// All mutating calls run on the backend's serial `audioQueue`. Callbacks are dispatched back onto
/// `audioQueue` so `AzuroseIosBackend` can treat stream playback identically to local-file playback.
final class IosStreamPlayer: @unchecked Sendable {
    struct Callbacks {
        let onLoaded: (_ epoch: UInt64, _ durationS: Double, _ format: AudioFormatInfoU) -> Void
        let onAdvanced: (_ epoch: UInt64, _ key: String, _ durationS: Double, _ format: AudioFormatInfoU) -> Void
        let onBuffering: (_ epoch: UInt64, _ buffering: Bool) -> Void
        let onEnded: (_ epoch: UInt64) -> Void
        let onError: (_ epoch: UInt64, _ reason: String) -> Void
        let onVideoItemChanged: (_ item: AVPlayerItem?) -> Void
    }

    private let audioQueue: DispatchQueue
    private let callbacks: Callbacks

    private var activeEpoch: UInt64 = 0
    private var audioURL: URL?
    private var videoURL: URL?
    private var audioLoader: IosGooglevideoLoader?
    private var videoLoader: IosGooglevideoLoader?
    private var audioPlayer: AVQueuePlayer?
    private var videoPlayer: AVPlayer?
    private var audioItem: AVPlayerItem?
    private var videoItem: AVPlayerItem?
    private var queuedNextInPlayer = false

    private var statusObservation: NSKeyValueObservation?
    private var timeControlObservation: NSKeyValueObservation?
    private var endObserver: NSObjectProtocol?
    private var failObserver: NSObjectProtocol?
    private var backgroundObserver: NSObjectProtocol?
    private var foregroundObserver: NSObjectProtocol?

    private struct NextStreamSpec: Equatable {
        let key: String
        let url: URL
    }

    private struct PreloadedStream {
        let key: String
        let url: URL
        let loader: IosGooglevideoLoader
        let item: AVPlayerItem
    }

    private let peqProcessor = IosStreamPeqProcessor()
    private var audioMixAttached = false
    private var currentFullyLoaded = false
    private var nextStreamSpec: NextStreamSpec?
    private var preloadedNext: PreloadedStream?

    private var wantPlaying = false
    private var readySent = false
    private var pendingSeekS: Double = 0
    private var linearVolume: Float = 1.0
    private var videoEnabled = false
    private var inBackground = false
    private var lastBuffering = false

    init(audioQueue: DispatchQueue, callbacks: Callbacks) {
        self.audioQueue = audioQueue
        self.callbacks = callbacks
        installLifecycleObservers()
    }

    deinit {
        if let obs = backgroundObserver {
            NotificationCenter.default.removeObserver(obs)
        }
        if let obs = foregroundObserver {
            NotificationCenter.default.removeObserver(obs)
        }
    }

    func setPeqChain(_ chain: PeqChainU?) {
        peqProcessor.update(config: IosStreamPeqTap.config(from: chain))
    }

    var isActive: Bool {
        audioPlayer != nil
    }

    func setNextStream(key: String, audioURL: URL) {
        let spec = NextStreamSpec(key: key, url: audioURL)
        if nextStreamSpec == spec {
            return
        }
        nextStreamSpec = spec
        if preloadedNext?.url != audioURL {
            clearPreloadedNext()
        }
        startPreloadingNextIfEligible()
    }

    func clearNextStream() {
        nextStreamSpec = nil
        clearPreloadedNext()
    }

    func load(
        epoch: UInt64,
        audioURL: URL,
        videoURL: URL?,
        startMs: UInt64,
        autoplay: Bool,
        videoEnabled: Bool,
        linearVolume: Float
    ) {
        // Fast path: if the requested track is already queued as the next item on the live
        // `AVQueuePlayer` (start == 0, audio-only), advance in place without tearing down the
        // player or re-opening the stream.
        if startMs == 0,
           videoURL == nil,
           queuedNextInPlayer,
           let player = audioPlayer,
           let pre = preloadedNext,
           pre.url == audioURL,
           pre.item.status != .failed
        {
            clearItemObservers()
            teardownVideoPlayer()
            let oldLoader = audioLoader
            preloadedNext = nil
            queuedNextInPlayer = false
            if nextStreamSpec?.url == audioURL {
                nextStreamSpec = nil
            }
            self.activeEpoch = epoch
            self.audioURL = audioURL
            self.videoURL = nil
            self.wantPlaying = autoplay
            self.readySent = false
            self.pendingSeekS = 0
            self.linearVolume = linearVolume
            self.videoEnabled = videoEnabled
            self.audioMixAttached = false
            self.audioLoader = pre.loader
            self.audioItem = pre.item
            self.currentFullyLoaded = pre.loader.isFullyLoaded
            player.volume = linearVolume
            player.advanceToNextItem()
            oldLoader?.cancelAll()
            pre.loader.onFullyLoaded = { [weak self] in
                guard let self = self else { return }
                self.audioQueue.async {
                    guard self.activeEpoch == epoch else { return }
                    self.currentFullyLoaded = true
                    self.startPreloadingNextIfEligible()
                }
            }
            let alreadyReady = (pre.item.status == .readyToPlay && self.currentFullyLoaded)
            self.lastBuffering = !alreadyReady
            if !alreadyReady {
                callbacks.onBuffering(epoch, true)
            }
            observeAudioItem(pre.item, player: player, epoch: epoch)
            callbacks.onVideoItemChanged(nil)
            if autoplay {
                player.playImmediately(atRate: 1.0)
            } else {
                player.pause()
            }
            if self.currentFullyLoaded {
                startPreloadingNextIfEligible()
            }
            streamLog.info("promoted queued stream \(pre.key, privacy: .public) in place")
            return
        }

        let reusedLoader: IosGooglevideoLoader?
        let reusedItem: AVPlayerItem?
        let reusedKey: String?
        if let pre = preloadedNext, pre.url == audioURL, pre.item.status != .failed {
            let wasQueued = queuedNextInPlayer
            if wasQueued {
                audioPlayer?.remove(pre.item)
                queuedNextInPlayer = false
            }
            reusedLoader = pre.loader
            // Never attach an `AVPlayerItem` that was previously associated with another
            // `AVPlayer` to a new `AVQueuePlayer`; create a fresh item backed by the same
            // pre-buffered `IosGooglevideoLoader` instead.
            reusedItem = wasQueued ? nil : pre.item
            reusedKey = pre.key
            preloadedNext = nil
            if nextStreamSpec?.url == audioURL {
                nextStreamSpec = nil
            }
        } else {
            reusedLoader = nil
            reusedItem = nil
            reusedKey = nil
            clearPreloadedNext()
        }

        stopActiveOnly()
        self.activeEpoch = epoch
        self.audioURL = audioURL
        self.videoURL = videoURL
        self.wantPlaying = autoplay
        self.readySent = false
        self.pendingSeekS = Double(startMs) / 1000.0
        self.linearVolume = linearVolume
        self.videoEnabled = videoEnabled
        self.audioMixAttached = false

        let aLoader: IosGooglevideoLoader
        let aItem: AVPlayerItem
        if let loader = reusedLoader {
            aLoader = loader
            if let existing = reusedItem {
                aItem = existing
            } else {
                let asset = aLoader.makeAsset()
                aItem = AVPlayerItem(asset: asset)
                aItem.preferredForwardBufferDuration = 12
            }
            self.currentFullyLoaded = aLoader.isFullyLoaded
            streamLog.info("reused preloaded stream \(reusedKey ?? "-", privacy: .public) fullyLoaded=\(self.currentFullyLoaded)")
        } else {
            aLoader = IosGooglevideoLoader(originalURL: audioURL, isVideo: false)
            // Before `AVPlayer` asks: its size probe and its first read join this one download.
            aLoader.startPreload()
            let aAsset = aLoader.makeAsset()
            aItem = AVPlayerItem(asset: aAsset)
            // Keep initial forward buffer small for fast time-to-first-audio; expanded to 12 s
            // once `readyToPlay` fires.
            aItem.preferredForwardBufferDuration = 2
            self.currentFullyLoaded = false
        }
        aLoader.onFullyLoaded = { [weak self] in
            guard let self = self else { return }
            self.audioQueue.async {
                guard self.activeEpoch == epoch else { return }
                self.currentFullyLoaded = true
                self.startPreloadingNextIfEligible()
            }
        }

        let aPlayer = AVQueuePlayer(items: [aItem])
        aPlayer.actionAtItemEnd = .advance
        aPlayer.automaticallyWaitsToMinimizeStalling = true
        aPlayer.volume = linearVolume

        self.audioLoader = aLoader
        self.audioItem = aItem
        self.audioPlayer = aPlayer

        let alreadyReady = (aItem.status == .readyToPlay && self.currentFullyLoaded)
        self.lastBuffering = !alreadyReady
        if !alreadyReady {
            callbacks.onBuffering(epoch, true)
        }
        observeAudioItem(aItem, player: aPlayer, epoch: epoch)

        if videoEnabled && !inBackground, let vURL = videoURL {
            attachVideoPlayer(url: vURL, startS: pendingSeekS)
        } else {
            callbacks.onVideoItemChanged(nil)
        }

        if autoplay {
            aPlayer.play()
            videoPlayer?.play()
        }
        if self.currentFullyLoaded {
            startPreloadingNextIfEligible()
        }
    }

    func setPaused(_ paused: Bool) {
        wantPlaying = !paused
        if paused {
            audioPlayer?.pause()
            videoPlayer?.pause()
        } else {
            audioPlayer?.play()
            if let vPlayer = videoPlayer {
                syncVideoToAudio(force: true)
                vPlayer.play()
            }
        }
    }

    func seek(seconds: Double) {
        let target = max(0, seconds)
        pendingSeekS = target
        let cm = CMTime(seconds: target, preferredTimescale: 1000)
        audioPlayer?.seek(to: cm, toleranceBefore: .zero, toleranceAfter: .zero)
        videoPlayer?.seek(to: cm, toleranceBefore: .zero, toleranceAfter: .zero)
    }

    func setVolume(_ linear: Float) {
        linearVolume = linear
        audioPlayer?.volume = linear
    }

    func setVideoEnabled(_ enabled: Bool) {
        guard videoEnabled != enabled else { return }
        videoEnabled = enabled
        guard audioPlayer != nil else { return }
        if enabled && !inBackground, let vURL = videoURL {
            let pos = currentPositionSeconds() ?? pendingSeekS
            attachVideoPlayer(url: vURL, startS: pos)
            if wantPlaying {
                videoPlayer?.play()
            }
        } else {
            teardownVideoPlayer()
        }
    }

    func currentPositionSeconds() -> Double? {
        guard let player = audioPlayer else { return nil }
        let t = player.currentTime()
        guard t.isValid && !t.isIndefinite else { return nil }
        let s = CMTimeGetSeconds(t)
        return s.isFinite ? max(0, s) : nil
    }

    func currentDurationSeconds() -> Double? {
        guard let item = audioItem else { return nil }
        let d = item.duration
        guard d.isValid && !d.isIndefinite else { return nil }
        let s = CMTimeGetSeconds(d)
        return (s.isFinite && s > 0) ? s : nil
    }

    func isPlayingNow() -> Bool {
        guard let player = audioPlayer else { return false }
        return wantPlaying && player.timeControlStatus == .playing
    }

    func syncVideoToAudio(force: Bool = false) {
        guard let aPlayer = audioPlayer, let vPlayer = videoPlayer else { return }
        let aTime = aPlayer.currentTime()
        let vTime = vPlayer.currentTime()
        guard aTime.isValid && !aTime.isIndefinite else { return }
        if !force && vTime.isValid && !vTime.isIndefinite {
            let drift = abs(CMTimeGetSeconds(aTime) - CMTimeGetSeconds(vTime))
            if drift < 0.20 {
                return
            }
        }
        vPlayer.seek(to: aTime, toleranceBefore: .zero, toleranceAfter: .zero)
    }

    func stop() {
        stopActiveOnly()
        clearNextStream()
    }

    private func clearItemObservers() {
        statusObservation?.invalidate()
        statusObservation = nil
        timeControlObservation?.invalidate()
        timeControlObservation = nil
        if let obs = endObserver {
            NotificationCenter.default.removeObserver(obs)
            endObserver = nil
        }
        if let obs = failObserver {
            NotificationCenter.default.removeObserver(obs)
            failObserver = nil
        }
    }

    private func stopActiveOnly() {
        clearItemObservers()

        audioPlayer?.pause()
        audioPlayer?.removeAllItems()
        audioPlayer = nil
        queuedNextInPlayer = false
        audioItem = nil
        audioLoader?.cancelAll()
        audioLoader = nil

        teardownVideoPlayer()

        audioURL = nil
        videoURL = nil
        audioMixAttached = false
        currentFullyLoaded = false
        wantPlaying = false
        readySent = false
        lastBuffering = false
    }

    private func clearPreloadedNext() {
        if let pre = preloadedNext {
            if queuedNextInPlayer {
                audioPlayer?.remove(pre.item)
                queuedNextInPlayer = false
            }
            pre.loader.cancelAll()
            preloadedNext = nil
        }
    }

    /// Starts preloading the next queued audio stream after the current track has finished
    /// buffering and inserts it into `AVQueuePlayer` for zero-gap automatic handoff.
    private func startPreloadingNextIfEligible() {
        guard let player = audioPlayer,
              let currentItem = audioItem,
              videoPlayer == nil,
              currentFullyLoaded,
              preloadedNext == nil,
              let spec = nextStreamSpec,
              spec.url != audioURL
        else {
            return
        }
        let loader = IosGooglevideoLoader(originalURL: spec.url, isVideo: false)
        loader.startPreload()
        let asset = loader.makeAsset()
        let item = AVPlayerItem(asset: asset)
        item.preferredForwardBufferDuration = 12
        asset.loadValuesAsynchronously(forKeys: ["playable", "duration", "tracks"]) {}
        if player.canInsert(item, after: currentItem) {
            player.insert(item, after: currentItem)
            queuedNextInPlayer = true
        }
        preloadedNext = PreloadedStream(key: spec.key, url: spec.url, loader: loader, item: item)
        streamLog.info("preloading next stream \(spec.key, privacy: .public) queued=\(self.queuedNextInPlayer)")
    }

    // MARK: - Internals

    private func installLifecycleObservers() {
        backgroundObserver = NotificationCenter.default.addObserver(
            forName: UIApplication.didEnterBackgroundNotification,
            object: nil,
            queue: nil
        ) { [weak self] _ in
            guard let self = self else { return }
            self.audioQueue.async {
                self.inBackground = true
                // Pause and detach the muted video track while backgrounded so iOS keeps the
                // audio stream playing smoothly with the screen locked and saves battery.
                if self.videoPlayer != nil {
                    self.teardownVideoPlayer()
                }
            }
        }
        foregroundObserver = NotificationCenter.default.addObserver(
            forName: UIApplication.willEnterForegroundNotification,
            object: nil,
            queue: nil
        ) { [weak self] _ in
            guard let self = self else { return }
            self.audioQueue.async {
                self.inBackground = false
                guard self.audioPlayer != nil, self.videoEnabled, let vURL = self.videoURL else {
                    return
                }
                let pos = self.currentPositionSeconds() ?? self.pendingSeekS
                self.attachVideoPlayer(url: vURL, startS: pos)
                if self.wantPlaying {
                    self.videoPlayer?.play()
                }
            }
        }
    }

    private func attachPeqMixIfReady(_ item: AVPlayerItem) {
        guard !audioMixAttached else { return }
        guard let audioTrack = item.asset.tracks(withMediaType: .audio).first else { return }
        if let mix = IosStreamPeqTap.makeAudioMix(for: audioTrack, processor: peqProcessor) {
            item.audioMix = mix
            audioMixAttached = true
        }
    }

    private func attachVideoPlayer(url: URL, startS: Double) {
        clearPreloadedNext()
        teardownVideoPlayer()
        let vLoader = IosGooglevideoLoader(originalURL: url, isVideo: true)
        let vAsset = vLoader.makeAsset()
        let vItem = AVPlayerItem(asset: vAsset)
        vItem.preferredForwardBufferDuration = 8
        let vPlayer = AVPlayer(playerItem: vItem)
        vPlayer.isMuted = true
        vPlayer.automaticallyWaitsToMinimizeStalling = true
        if startS > 0.1 {
            let cm = CMTime(seconds: startS, preferredTimescale: 1000)
            vPlayer.seek(to: cm, toleranceBefore: .zero, toleranceAfter: .zero)
        }
        self.videoLoader = vLoader
        self.videoItem = vItem
        self.videoPlayer = vPlayer
        callbacks.onVideoItemChanged(vItem)
    }

    private func teardownVideoPlayer() {
        videoPlayer?.pause()
        videoPlayer?.replaceCurrentItem(with: nil)
        videoPlayer = nil
        videoItem = nil
        videoLoader?.cancelAll()
        videoLoader = nil
        callbacks.onVideoItemChanged(nil)
    }

    private func observeAudioItem(_ item: AVPlayerItem, player: AVPlayer, epoch: UInt64) {
        statusObservation = item.observe(\.status, options: [.initial, .new]) { [weak self] observed, _ in
            guard let self = self else { return }
            self.audioQueue.async {
                guard self.activeEpoch == epoch else { return }
                switch observed.status {
                case .readyToPlay:
                    observed.preferredForwardBufferDuration = 12
                    self.attachPeqMixIfReady(observed)
                    guard !self.readySent else { return }
                    self.readySent = true
                    let durationS = self.currentDurationSeconds() ?? 0
                    let format = AudioFormatInfoU(format: "AAC", rate: 44_100, channels: 2)
                    self.callbacks.onLoaded(epoch, durationS, format)
                    if self.pendingSeekS > 0.05 {
                        let cm = CMTime(seconds: self.pendingSeekS, preferredTimescale: 1000)
                        self.videoPlayer?.seek(to: cm, toleranceBefore: .zero, toleranceAfter: .zero)
                        player.seek(to: cm, toleranceBefore: .zero, toleranceAfter: .zero) { [weak self] _ in
                            guard let self = self else { return }
                            self.audioQueue.async {
                                guard self.activeEpoch == epoch, self.wantPlaying else { return }
                                player.playImmediately(atRate: 1.0)
                                self.videoPlayer?.play()
                            }
                        }
                    } else if self.wantPlaying {
                        // Start on the first buffered audio instead of waiting until AVPlayer
                        // expects to reach the end without a stall.
                        player.playImmediately(atRate: 1.0)
                        self.videoPlayer?.play()
                    }
                case .failed:
                    let msg = observed.error?.localizedDescription ?? "Stream failed to load"
                    streamLog.error("stream item failed: \(msg, privacy: .public)")
                    self.callbacks.onError(epoch, msg)
                case .unknown:
                    break
                @unknown default:
                    break
                }
            }
        }

        timeControlObservation = player.observe(\.timeControlStatus, options: [.new]) { [weak self] p, _ in
            guard let self = self else { return }
            self.audioQueue.async {
                guard self.activeEpoch == epoch else { return }
                let buffering = self.wantPlaying && p.timeControlStatus == .waitingToPlayAtSpecifiedRate
                if buffering != self.lastBuffering {
                    self.lastBuffering = buffering
                    self.callbacks.onBuffering(epoch, buffering)
                }
                if p.timeControlStatus == .playing && self.videoPlayer != nil {
                    self.syncVideoToAudio(force: false)
                    self.videoPlayer?.play()
                } else if p.timeControlStatus != .playing {
                    self.videoPlayer?.pause()
                }
            }
        }

        endObserver = NotificationCenter.default.addObserver(
            forName: .AVPlayerItemDidPlayToEndTime,
            object: item,
            queue: nil
        ) { [weak self] _ in
            guard let self = self else { return }
            self.audioQueue.async {
                guard self.activeEpoch == epoch else { return }
                if self.queuedNextInPlayer,
                   let pre = self.preloadedNext,
                   let player = self.audioPlayer,
                   (player.currentItem === pre.item || player.items().contains { $0 === pre.item })
                {
                    // `AVQueuePlayer` already advanced (or is advancing) onto `pre.item` with zero gap.
                    if player.currentItem !== pre.item {
                        player.advanceToNextItem()
                    }
                    self.clearItemObservers()
                    self.teardownVideoPlayer()
                    self.videoURL = nil
                    let oldLoader = self.audioLoader
                    self.audioLoader = pre.loader
                    self.audioItem = pre.item
                    self.audioURL = pre.url
                    self.preloadedNext = nil
                    self.queuedNextInPlayer = false
                    if self.nextStreamSpec?.url == pre.url {
                        self.nextStreamSpec = nil
                    }
                    self.audioMixAttached = false
                    self.pendingSeekS = 0
                    self.readySent = true
                    self.currentFullyLoaded = pre.loader.isFullyLoaded
                    oldLoader?.cancelAll()
                    pre.loader.onFullyLoaded = { [weak self] in
                        guard let self = self else { return }
                        self.audioQueue.async {
                            guard self.activeEpoch == epoch else { return }
                            self.currentFullyLoaded = true
                            self.startPreloadingNextIfEligible()
                        }
                    }
                    self.attachPeqMixIfReady(pre.item)
                    self.observeAudioItem(pre.item, player: player, epoch: epoch)
                    let durationS = self.currentDurationSeconds() ?? 0
                    let format = AudioFormatInfoU(format: "AAC", rate: 44_100, channels: 2)
                    streamLog.info("gapless AVQueuePlayer advanced to \(pre.key, privacy: .public)")
                    self.callbacks.onAdvanced(epoch, pre.key, durationS, format)
                    if self.currentFullyLoaded {
                        self.startPreloadingNextIfEligible()
                    }
                    return
                }
                self.wantPlaying = false
                self.videoPlayer?.pause()
                self.callbacks.onEnded(epoch)
            }
        }

        failObserver = NotificationCenter.default.addObserver(
            forName: .AVPlayerItemFailedToPlayToEndTime,
            object: item,
            queue: nil
        ) { [weak self] note in
            guard let self = self else { return }
            let err = note.userInfo?[AVPlayerItemFailedToPlayToEndTimeErrorKey] as? Error
            let msg = err?.localizedDescription ?? "Stream interrupted"
            self.audioQueue.async {
                guard self.activeEpoch == epoch else { return }
                self.callbacks.onError(epoch, msg)
            }
        }
    }
}
