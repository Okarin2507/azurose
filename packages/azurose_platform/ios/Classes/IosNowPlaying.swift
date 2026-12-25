import Dispatch
import Foundation
import MediaPlayer
import UIKit
import os

private let log = Logger(subsystem: "dev.okarin.azurose", category: "ios-nowplaying")

/// Now Playing / lock-screen / Control Center integration (WP9.5).
///
/// Subscribes to the Rust engine through the uniffi `engineEvents` stream (the one
/// `EngineEventSink` in this process) and mirrors its snapshot into
/// `MPNowPlayingInfoCenter.default().nowPlayingInfo`. Rich metadata (artist, album, cover
/// path) comes from the uniffi `trackById` query and artwork is decoded off the main
/// thread. A 1 Hz snapshot poll keeps the elapsed time / seek position fresh while the
/// player is alive.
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

    // Lock-protected state (synchronous reads from callbacks / remote commands).
    private var subscribed = false
    private var latestSnapshot: SnapshotU?
    private var isPlayingProvider: (() -> Bool?)?
    private var commandsConfigured = false
    private var commandTargets: [(MPRemoteCommand, Any)] = []
    private var timerStarted = false
    private var timer: DispatchSourceTimer?

    // Queue-only state.
    private var currentSnapshot: SnapshotU?
    private var detail: TrackDetailU?
    private var detailKey: String?
    private var ytmArtRetryCount = 0
    private var artwork: MPMediaItemArtwork?
    private var artworkKey: String?
    private var artworkRequest: UInt64 = 0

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

    /// Configures remote commands, starts the 1 Hz refresh timer and subscribes to the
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
        startTimerIfNeeded()
        subscribeIfNeeded()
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

    /// Tears down commands, timers and the Now Playing info (plugin detach).
    func shutdown() {
        withLock {
            self.subscribed = false
            self.latestSnapshot = nil
            self.timerStarted = false
            self.commandsConfigured = false
        }
        let pendingTimer: DispatchSourceTimer? = withLock {
            let value = self.timer
            self.timer = nil
            return value
        }
        pendingTimer?.cancel()
        queue.async { [weak self] in
            guard let self = self else { return }
            self.currentSnapshot = nil
            self.detail = nil
            self.detailKey = nil
            self.artwork = nil
            self.artworkKey = nil
            self.artworkRequest &+= 1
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
            self.currentSnapshot = nil
            self.detail = nil
            self.detailKey = nil
            self.artwork = nil
            self.artworkKey = nil
            self.artworkRequest &+= 1
            self.applyNowPlayingInfo()
        }
    }

    // MARK: - Snapshot -> Now Playing

    private func applySnapshot(_ snapshot: SnapshotU) {
        let key = snapshot.currentKey
        if key != detailKey {
            detail = nil
            artwork = nil
            artworkKey = nil
            artworkRequest &+= 1
            ytmArtRetryCount = 0
            if key == nil || key == "" {
                detailKey = key
            } else {
                // Leave detailKey uncommitted until trackById succeeds so the next
                // snapshot or 1 Hz poll retries transient failures.
                detailKey = nil
            }
        }
        if let key = key, !key.isEmpty {
            let needsYtmArtRefresh = detailKey == key
                && key.hasPrefix("ytm:")
                && (detail?.thumbPath ?? "").isEmpty
                && (detail?.fullPath ?? "").isEmpty
                && ytmArtRetryCount < 15
            if detailKey != key || needsYtmArtRefresh {
                if needsYtmArtRefresh {
                    ytmArtRetryCount += 1
                }
                do {
                    detail = try trackById(trackId: key)
                    detailKey = key
                } catch {
                    log.error("trackById(\(key, privacy: .public)) failed: \(String(describing: error), privacy: .public)")
                    if detailKey != key {
                        detail = nil
                    }
                }
            }
            startArtworkLoad(key: key, detail: detail)
        }
        currentSnapshot = snapshot
        applyNowPlayingInfo()
    }

    private func startArtworkLoad(key: String, detail: TrackDetailU?) {
        let thumb = detail?.thumbPath ?? ""
        let full = detail?.fullPath ?? ""
        let path = !thumb.isEmpty ? thumb : full
        let expectedKey = key + "|" + path
        if path.isEmpty || artworkKey == expectedKey {
            return
        }
        artworkKey = expectedKey
        artworkRequest &+= 1
        let request = artworkRequest
        DispatchQueue.global(qos: .utility).async { [weak self] in
            guard let image = UIImage(contentsOfFile: path) else {
                log.info("Now Playing artwork unavailable at \(path, privacy: .public)")
                self?.queue.async { [weak self] in
                    guard let self = self, self.artworkRequest == request else { return }
                    // Clear artworkKey so a later snapshot / 1 Hz poll retries once the
                    // cover file is ready.
                    self.artworkKey = nil
                }
                return
            }
            let loaded = MPMediaItemArtwork(boundsSize: image.size) { _ in image }
            self?.queue.async { [weak self] in
                guard let self = self, self.artworkRequest == request else { return }
                self.artwork = loaded
                self.applyNowPlayingInfo()
            }
        }
    }

    private func applyNowPlayingInfo() {
        let snapshot = currentSnapshot
        let detail = self.detail
        let artwork = self.artwork
        var info: [String: Any]?
        var playing = false

        if let snapshot = snapshot, !(snapshot.currentKey ?? "").isEmpty {
            let detailDuration = detail?.durationS ?? 0
            let duration = detailDuration > 0 ? detailDuration : snapshot.durationS
            let rawElapsed = snapshot.positionS
            let elapsed: Double
            if duration > 0 {
                elapsed = min(max(rawElapsed, 0), duration)
            } else {
                elapsed = max(rawElapsed, 0)
            }
            let detailTitle = detail?.title ?? ""
            let title = detailTitle.isEmpty ? snapshot.currentTitle : detailTitle
            var dict: [String: Any] = [
                MPMediaItemPropertyTitle: title,
                MPNowPlayingInfoPropertyElapsedPlaybackTime: elapsed,
                MPNowPlayingInfoPropertyPlaybackRate: snapshot.playing ? 1.0 : 0.0,
                MPNowPlayingInfoPropertyMediaType: MPNowPlayingInfoMediaType.audio.rawValue,
                MPNowPlayingInfoPropertyIsLiveStream: false,
            ]
            let artist = detail?.artist ?? ""
            if !artist.isEmpty {
                dict[MPMediaItemPropertyArtist] = artist
            }
            let album = detail?.album ?? ""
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
        }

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

    // MARK: - 1 Hz engine snapshot poll

    private func startTimerIfNeeded() {
        let shouldStart: Bool = withLock {
            if self.timerStarted { return false }
            self.timerStarted = true
            return true
        }
        guard shouldStart else { return }
        queue.async { [weak self] in
            guard let self = self else { return }
            let timer = DispatchSource.makeTimerSource(queue: self.queue)
            timer.schedule(deadline: .now() + 1.0, repeating: 1.0, leeway: .milliseconds(100))
            timer.setEventHandler { [weak self] in
                self?.pollEngineSnapshot()
            }
            timer.resume()
            self.stateLock.lock()
            if self.timer == nil {
                self.timer = timer
                self.stateLock.unlock()
            } else {
                self.stateLock.unlock()
                timer.cancel()
            }
        }
    }

    private func pollEngineSnapshot() {
        guard engineIsRunning() else { return }
        do {
            let latest = try snapshot()
            withLock { self.latestSnapshot = latest }
            applySnapshot(latest)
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
                        self?.pollEngineSnapshot()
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
