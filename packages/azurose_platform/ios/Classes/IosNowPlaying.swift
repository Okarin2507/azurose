import Dispatch
import Foundation
import ImageIO
import MediaPlayer
import UIKit
import os

private let log = Logger(subsystem: "dev.okarin.azurose", category: "ios-nowplaying")

/// Now Playing / lock-screen / Control Center integration (WP9.5).
///
/// Subscribes to the Rust engine through the uniffi `engineEvents` stream (the one
/// `EngineEventSink` in this process) and mirrors its snapshot into
/// `MPNowPlayingInfoCenter.default().nowPlayingInfo`. Rich metadata (artist, album, cover
/// path) comes from the uniffi `trackById` query and artwork is downsampled off the main
/// thread to 600px max to keep background RAM Jetsam-safe. Updates are strictly event-driven:
/// iOS interpolates elapsed time from `ElapsedPlaybackTime` + `PlaybackRate`, so no 1 Hz
/// poll timer runs while idle or playing.
///
/// `MPRemoteCommandCenter` handlers send their commands straight to the Rust engine
/// (`engineSend` / `engineSeek`) on a background queue — never through Dart.
final class IosNowPlaying: EngineEventSink, @unchecked Sendable {
    static let shared = IosNowPlaying()

    private let queue = DispatchQueue(label: "dev.okarin.azurose.nowplaying", qos: .utility)
    private let commandQueue = DispatchQueue(
        label: "dev.okarin.azurose.nowplaying-commands",
        qos: .userInitiated
    )
    private let stateLock = NSLock()

    private static let maxArtworkPixelSize: CGFloat = 600
    private static let maxTransientRetries = 15

    // Lock-protected state (synchronous reads from callbacks / remote commands).
    private var subscribed = false
    private var latestSnapshot: SnapshotU?
    private var isPlayingProvider: (() -> Bool?)?
    private var commandsConfigured = false
    private var commandTargets: [(MPRemoteCommand, Any)] = []

    // Queue-only state.
    private var currentSnapshot: SnapshotU?
    private var detail: TrackDetailU?
    private var lastSeenKey: String?
    private var detailKey: String?
    private var ytmArtRetryCount = 0
    private var artworkRetryCount = 0
    private var nextDetailRetryUptime: Double = 0
    private var nextArtworkRetryUptime: Double = 0
    private var artwork: MPMediaItemArtwork?
    private var artworkKey: String?
    private var artworkRequest: UInt64 = 0
    private var pendingRetry: DispatchWorkItem?
    private var lastPushedState: PushedState?
    private var lastPushedElapsed: Double = 0
    private var lastPushedUptime: Double = 0

    private struct PushedState: Equatable {
        let key: String
        let title: String
        let artist: String
        let album: String
        let duration: Double
        let playing: Bool
        let hasArtwork: Bool
        let artworkKey: String
        let canNext: Bool
        let canPrevious: Bool
        let shuffle: Bool
        let repeatMode: String
    }

    private init() {}

    // MARK: - Lifecycle

    /// Installs a live playback-state provider backed by `AzuroseIosBackend` so remote
    /// `playCommand`/`pauseCommand` handlers never drop taps due to a stale 1 Hz snapshot
    /// after a local interruption or route-change pause.
    func setIsPlayingProvider(_ provider: @escaping () -> Bool?) {
        withLock {
            self.isPlayingProvider = provider
        }
    }

    /// Configures remote commands, fetches the initial snapshot once, and subscribes to the
    /// engine's snapshot stream. Idempotent; safe from any thread.
    func start() {
        let shouldConfigure: Bool = withLock {
            if self.commandsConfigured { return false }
            self.commandsConfigured = true
            return true
        }
        if shouldConfigure {
            if Thread.isMainThread {
                configureRemoteCommands()
            } else {
                DispatchQueue.main.async { [weak self] in self?.configureRemoteCommands() }
            }
        }
        subscribeIfNeeded()
        queue.async { [weak self] in
            self?.pollEngineSnapshot()
        }
    }

    /// Attaches the uniffi `engineEvents` subscription if the engine is running.
    func subscribeIfNeeded() {
        let alreadySubscribed: Bool = withLock {
            if self.subscribed { return true }
            self.subscribed = true
            return false
        }
        if alreadySubscribed { return }
        guard engineIsRunning() else {
            withLock { self.subscribed = false }
            return
        }
        do {
            try engineEvents(sink: self)
            log.info("subscribed to engine events for Now Playing")
        } catch {
            withLock { self.subscribed = false }
            log.error("engineEvents(sink:) failed: \(String(describing: error), privacy: .public)")
        }
    }

    /// Tears down commands, pending retries and the Now Playing info (plugin detach).
    func shutdown() {
        withLock {
            self.subscribed = false
            self.latestSnapshot = nil
            self.commandsConfigured = false
        }
        queue.async { [weak self] in
            guard let self = self else { return }
            self.cancelPendingRetry()
            self.currentSnapshot = nil
            self.detail = nil
            self.lastSeenKey = nil
            self.detailKey = nil
            self.artwork = nil
            self.artworkKey = nil
            self.artworkRequest &+= 1
            self.ytmArtRetryCount = 0
            self.artworkRetryCount = 0
            self.nextDetailRetryUptime = 0
            self.nextArtworkRetryUptime = 0
            self.lastPushedState = nil
        }
        let teardown: () -> Void = { [weak self] in
            guard let self = self else { return }
            let targets: [(MPRemoteCommand, Any)] = self.withLock {
                let values = self.commandTargets
                self.commandTargets.removeAll()
                return values
            }
            for (command, token) in targets {
                command.removeTarget(token)
            }
            let center = MPNowPlayingInfoCenter.default()
            center.nowPlayingInfo = nil
            center.playbackState = .stopped
        }
        if Thread.isMainThread {
            teardown()
        } else {
            DispatchQueue.main.async(execute: teardown)
        }
    }

    // MARK: - EngineEventSink

    func onSnapshot(snapshot: SnapshotU) {
        withLock { self.latestSnapshot = snapshot }
        queue.async { [weak self] in
            self?.applySnapshot(snapshot)
        }
    }

    func onEngineStopped() {
        withLock {
            self.subscribed = false
            self.latestSnapshot = nil
        }
        queue.async { [weak self] in
            guard let self = self else { return }
            self.cancelPendingRetry()
            self.currentSnapshot = nil
            self.detail = nil
            self.lastSeenKey = nil
            self.detailKey = nil
            self.artwork = nil
            self.artworkKey = nil
            self.artworkRequest &+= 1
            self.ytmArtRetryCount = 0
            self.artworkRetryCount = 0
            self.nextDetailRetryUptime = 0
            self.nextArtworkRetryUptime = 0
            self.lastPushedState = nil
            self.applyNowPlayingInfo(force: true)
        }
    }

    // MARK: - Snapshot -> Now Playing

    private func applySnapshot(_ snapshot: SnapshotU, forcePush: Bool = false) {
        let key = snapshot.currentKey
        let nowUptime = ProcessInfo.processInfo.systemUptime
        if key != lastSeenKey {
            lastSeenKey = key
            cancelPendingRetry()
            detail = nil
            artwork = nil
            artworkKey = nil
            artworkRequest &+= 1
            ytmArtRetryCount = 0
            artworkRetryCount = 0
            nextDetailRetryUptime = 0
            nextArtworkRetryUptime = 0
            if key == nil || key == "" {
                detailKey = key
            } else {
                // Leave detailKey uncommitted until trackById succeeds so a bounded
                // retry or the next snapshot picks it up.
                detailKey = nil
            }
        }
        var shouldRetry = false
        if let key = key, !key.isEmpty {
            let needsDetailFetch = detailKey != key
            let needsYtmArtRefresh = detailKey == key
                && key.hasPrefix("ytm:")
                && (detail?.thumbPath ?? "").isEmpty
                && (detail?.fullPath ?? "").isEmpty
            let canAttemptDetail = (nextDetailRetryUptime == 0 || nowUptime >= nextDetailRetryUptime)
                && ytmArtRetryCount < Self.maxTransientRetries
            if (needsDetailFetch || needsYtmArtRefresh) && canAttemptDetail {
                do {
                    detail = try trackById(trackId: key)
                    detailKey = key
                    if key.hasPrefix("ytm:")
                        && (detail?.thumbPath ?? "").isEmpty
                        && (detail?.fullPath ?? "").isEmpty
                    {
                        ytmArtRetryCount += 1
                        nextDetailRetryUptime = nowUptime + 1.0
                        shouldRetry = ytmArtRetryCount < Self.maxTransientRetries
                    }
                } catch {
                    log.error("trackById(\(key, privacy: .public)) failed: \(String(describing: error), privacy: .public)")
                    if detailKey != key {
                        detail = nil
                    }
                    ytmArtRetryCount += 1
                    nextDetailRetryUptime = nowUptime + 1.0
                    shouldRetry = ytmArtRetryCount < Self.maxTransientRetries
                }
            } else if (needsDetailFetch || needsYtmArtRefresh)
                && ytmArtRetryCount < Self.maxTransientRetries
            {
                shouldRetry = true
            }
            if startArtworkLoad(key: key, detail: detail, nowUptime: nowUptime) {
                shouldRetry = true
            }
        }
        currentSnapshot = snapshot
        applyNowPlayingInfo(force: forcePush)
        if shouldRetry {
            if pendingRetry == nil {
                scheduleTransientRetry()
            }
        } else {
            cancelPendingRetry()
        }
    }

    @discardableResult
    private func startArtworkLoad(key: String, detail: TrackDetailU?, nowUptime: Double) -> Bool {
        let thumb = detail?.thumbPath ?? ""
        let full = detail?.fullPath ?? ""
        let path = !thumb.isEmpty ? thumb : full
        let expectedKey = key + "|" + path
        if path.isEmpty || artworkKey == expectedKey {
            return false
        }
        if nextArtworkRetryUptime > 0 && nowUptime < nextArtworkRetryUptime {
            return key.hasPrefix("ytm:") && artworkRetryCount < Self.maxTransientRetries
        }
        if key.hasPrefix("ytm:") && artworkRetryCount >= Self.maxTransientRetries {
            return false
        }
        artworkKey = expectedKey
        artworkRequest &+= 1
        let request = artworkRequest
        DispatchQueue.global(qos: .utility).async { [weak self] in
            guard let image = Self.loadDownsampledArtwork(at: path) else {
                log.info("Now Playing artwork unavailable at \(path, privacy: .public)")
                self?.queue.async { [weak self] in
                    guard let self = self, self.artworkRequest == request else { return }
                    // Clear artworkKey so a later snapshot or bounded retry picks up the cover.
                    self.artworkKey = nil
                    if key.hasPrefix("ytm:") && self.artworkRetryCount < Self.maxTransientRetries {
                        self.artworkRetryCount += 1
                        self.nextArtworkRetryUptime = ProcessInfo.processInfo.systemUptime + 1.0
                        if self.artworkRetryCount < Self.maxTransientRetries && self.pendingRetry == nil {
                            self.scheduleTransientRetry()
                        }
                    }
                }
                return
            }
            let loaded = MPMediaItemArtwork(boundsSize: image.size) { _ in image }
            self?.queue.async { [weak self] in
                guard let self = self, self.artworkRequest == request else { return }
                self.artworkRetryCount = 0
                self.nextArtworkRetryUptime = 0
                self.artwork = loaded
                self.applyNowPlayingInfo(force: true)
            }
        }
        return false
    }

    private static func loadDownsampledArtwork(at path: String) -> UIImage? {
        let url = URL(fileURLWithPath: path)
        guard let source = CGImageSourceCreateWithURL(
            url as CFURL,
            [kCGImageSourceShouldCache: false] as CFDictionary
        ) else {
            return nil
        }
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceShouldCacheImmediately: false,
            kCGImageSourceThumbnailMaxPixelSize: maxArtworkPixelSize,
        ]
        guard let cgImage = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else {
            return nil
        }
        return UIImage(cgImage: cgImage)
    }

    private func applyNowPlayingInfo(force: Bool) {
        let snapshot = currentSnapshot
        let detail = self.detail
        let artwork = self.artwork
        var info: [String: Any]?
        var playing = false
        let now = ProcessInfo.processInfo.systemUptime
        var nextState: PushedState?
        var elapsed = 0.0

        if let snapshot = snapshot, let key = snapshot.currentKey, !key.isEmpty {
            let detailDuration = detail?.durationS ?? 0
            let duration = detailDuration > 0 ? detailDuration : snapshot.durationS
            let rawElapsed = snapshot.positionS
            if duration > 0 {
                elapsed = min(max(rawElapsed, 0), duration)
            } else {
                elapsed = max(rawElapsed, 0)
            }
            let detailTitle = detail?.title ?? ""
            let title = detailTitle.isEmpty ? snapshot.currentTitle : detailTitle
            let artist = detail?.artist ?? ""
            let album = detail?.album ?? ""
            nextState = PushedState(
                key: key,
                title: title,
                artist: artist,
                album: album,
                duration: duration,
                playing: snapshot.playing,
                hasArtwork: artwork != nil,
                artworkKey: artworkKey ?? "",
                canNext: snapshot.canNext,
                canPrevious: snapshot.canPrevious,
                shuffle: snapshot.shuffle,
                repeatMode: snapshot.repeatMode
            )
            if !force, let prev = lastPushedState, prev == nextState {
                let predicted = prev.playing
                    ? lastPushedElapsed + max(0, now - lastPushedUptime)
                    : lastPushedElapsed
                let threshold = prev.playing ? 1.5 : 0.1
                if abs(elapsed - predicted) <= threshold {
                    return
                }
            }
            var dict: [String: Any] = [
                MPMediaItemPropertyTitle: title,
                MPNowPlayingInfoPropertyElapsedPlaybackTime: elapsed,
                MPNowPlayingInfoPropertyPlaybackRate: snapshot.playing ? 1.0 : 0.0,
                MPNowPlayingInfoPropertyMediaType: MPNowPlayingInfoMediaType.audio.rawValue,
                MPNowPlayingInfoPropertyIsLiveStream: false,
            ]
            if !artist.isEmpty {
                dict[MPMediaItemPropertyArtist] = artist
            }
            if !album.isEmpty {
                dict[MPMediaItemPropertyAlbumTitle] = album
            }
            if duration > 0 {
                dict[MPMediaItemPropertyPlaybackDuration] = duration
            }
            if let artwork = artwork {
                dict[MPMediaItemPropertyArtwork] = artwork
            }
            info = dict
            playing = snapshot.playing
        } else if !force, lastPushedState == nil {
            return
        }

        lastPushedState = nextState
        lastPushedElapsed = elapsed
        lastPushedUptime = now

        let nextInfo = info
        let hasTrack = nextInfo != nil
        let isPlaying = playing
        let canNext = snapshot?.canNext ?? false
        let canPrevious = snapshot?.canPrevious ?? false
        let isShuffled = snapshot?.shuffle ?? false
        let repeatType: MPRepeatType
        switch snapshot?.repeatMode {
        case "all": repeatType = .all
        case "one": repeatType = .one
        default: repeatType = .off
        }
        DispatchQueue.main.async {
            let center = MPNowPlayingInfoCenter.default()
            center.nowPlayingInfo = nextInfo
            if hasTrack {
                center.playbackState = isPlaying ? .playing : .paused
            } else {
                center.playbackState = .stopped
            }
            let commands = MPRemoteCommandCenter.shared()
            commands.playCommand.isEnabled = true
            commands.pauseCommand.isEnabled = true
            commands.togglePlayPauseCommand.isEnabled = true
            commands.nextTrackCommand.isEnabled = canNext
            commands.previousTrackCommand.isEnabled = canPrevious
            commands.changePlaybackPositionCommand.isEnabled = hasTrack
            commands.changeRepeatModeCommand.isEnabled = hasTrack
            commands.changeRepeatModeCommand.currentRepeatType = repeatType
            commands.changeShuffleModeCommand.isEnabled = hasTrack
            commands.changeShuffleModeCommand.currentShuffleType = isShuffled ? .items : .off
        }
    }

    // MARK: - On-demand snapshot & bounded transient retry

    private func scheduleTransientRetry() {
        cancelPendingRetry()
        let work = DispatchWorkItem { [weak self] in
            guard let self = self else { return }
            self.pendingRetry = nil
            self.pollEngineSnapshot()
        }
        pendingRetry = work
        queue.asyncAfter(deadline: .now() + 1.0, execute: work)
    }

    private func cancelPendingRetry() {
        pendingRetry?.cancel()
        pendingRetry = nil
    }

    private func pollEngineSnapshot(forcePush: Bool = false) {
        guard engineIsRunning() else { return }
        do {
            let latest = try snapshot()
            withLock { self.latestSnapshot = latest }
            applySnapshot(latest, forcePush: forcePush)
        } catch {
            // Engine not initialized yet or shutting down; the event stream (when active)
            // still delivers the next state change.
        }
    }

    // MARK: - Remote Command Center

    private func configureRemoteCommands() {
        let center = MPRemoteCommandCenter.shared()
        center.playCommand.isEnabled = true
        center.pauseCommand.isEnabled = true
        center.togglePlayPauseCommand.isEnabled = true
        center.nextTrackCommand.isEnabled = true
        center.previousTrackCommand.isEnabled = true
        center.changePlaybackPositionCommand.isEnabled = true
        center.changeRepeatModeCommand.isEnabled = true
        center.changeShuffleModeCommand.isEnabled = true

        addRemoteTarget(center.playCommand) { [weak self] _ in
            guard let self = self else { return .commandFailed }
            if self.currentIsPlaying() == true {
                return .success
            }
            return self.sendEngineCommand(.togglePlayPause)
        }

        addRemoteTarget(center.pauseCommand) { [weak self] _ in
            guard let self = self else { return .commandFailed }
            if self.currentIsPlaying() == false {
                return .success
            }
            return self.sendEngineCommand(.togglePlayPause)
        }

        addRemoteTarget(center.togglePlayPauseCommand) { [weak self] _ in
            guard let self = self else { return .commandFailed }
            return self.sendEngineCommand(.togglePlayPause)
        }

        addRemoteTarget(center.nextTrackCommand) { [weak self] _ in
            guard let self = self else { return .commandFailed }
            return self.sendEngineCommand(.next)
        }

        addRemoteTarget(center.previousTrackCommand) { [weak self] _ in
            guard let self = self else { return .commandFailed }
            return self.sendEngineCommand(.previous)
        }

        addRemoteTarget(center.changePlaybackPositionCommand) { [weak self] event in
            guard let self = self,
                  let seekEvent = event as? MPChangePlaybackPositionCommandEvent
            else {
                return .commandFailed
            }
            let seconds = seekEvent.positionTime
            guard seconds.isFinite else { return .commandFailed }
            self.commandQueue.async { [weak self] in
                do {
                    try engineSeek(seconds: max(0, seconds))
                    self?.queue.asyncAfter(deadline: .now() + .milliseconds(150)) { [weak self] in
                        self?.pollEngineSnapshot(forcePush: true)
                    }
                } catch {
                    log.error("remote seek failed: \(String(describing: error), privacy: .public)")
                }
            }
            return .success
        }

        addRemoteTarget(center.changeRepeatModeCommand) { [weak self] _ in
            guard let self = self else { return .commandFailed }
            return self.sendEngineCommand(.cycleRepeat)
        }

        addRemoteTarget(center.changeShuffleModeCommand) { [weak self] _ in
            guard let self = self else { return .commandFailed }
            return self.sendEngineCommand(.toggleShuffle)
        }

        log.info("remote command center configured")
    }

    private func addRemoteTarget(
        _ command: MPRemoteCommand,
        handler: @escaping (MPRemoteCommandEvent) -> MPRemoteCommandHandlerStatus
    ) {
        let token = command.addTarget { event in
            handler(event)
        }
        withLock {
            self.commandTargets.append((command, token))
        }
    }

    private func currentIsPlaying() -> Bool? {
        let (provider, snapshotPlaying): ((() -> Bool?)?, Bool?) = withLock {
            (self.isPlayingProvider, self.latestSnapshot?.playing)
        }
        if let live = provider?() {
            return live
        }
        return snapshotPlaying
    }

    private func sendEngineCommand(_ command: EngineCommandU) -> MPRemoteCommandHandlerStatus {
        commandQueue.async {
            do {
                try engineSend(command: command)
            } catch {
                log.error("remote command \(String(describing: command), privacy: .public) failed: \(String(describing: error), privacy: .public)")
            }
        }
        return .success
    }

    // MARK: - Lock helper

    private func withLock<T>(_ body: () -> T) -> T {
        stateLock.lock()
        defer { stateLock.unlock() }
        return body()
    }
}
