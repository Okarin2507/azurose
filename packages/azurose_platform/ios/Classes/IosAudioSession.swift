import AVFoundation
import Foundation
import os

private let log = Logger(subsystem: "dev.okarin.azurose", category: "ios-session")

/// A snapshot of the current output route, read off the audio session.
struct IosAudioOutputSnapshot {
    let routeName: String
    let sampleRate: Double
    let channels: Int
}

/// Owns the `AVAudioSession` configuration and notification observers for the iOS backend.
///
/// - Category is `.playback` (background audio with the app's `UIBackgroundModes: audio`
///   entitlement, ignores the silent switch).
/// - Interruptions (phone calls, Siri, alarms, other apps taking over) pause playback; on
///   `.ended` with `.shouldResume` the backend asks the Rust engine to resume (through
///   `engineSend`, never by toggling the player locally behind the engine's back).
/// - Route changes (headphone unplug and friends) are reported so the backend can pause on
///   `.oldDeviceUnavailable` and refresh the reported route / sample rate.
/// - `setPreferredSampleRate(fileRate)` asks USB DACs and external interfaces to run at the
///   file's rate. That is sample-rate matching only, **not** bit-perfect: the shared iOS
///   audio path always goes through the system mixer / `AVAudioEngine`.
final class IosAudioSession: @unchecked Sendable {
    static let shared = IosAudioSession()

    private let lock = NSLock()
    private var configuredCategory = false
    private var observers: [NSObjectProtocol] = []

    private var interruptionBeganHandler: (() -> Void)?
    private var interruptionEndedHandler: ((Bool) -> Void)?
    private var routeChangedHandler: ((AVAudioSession.RouteChangeReason) -> Void)?
    private var mediaServicesResetHandler: (() -> Void)?

    private init() {
        registerObservers()
    }

    deinit {
        for observer in observers {
            NotificationCenter.default.removeObserver(observer)
        }
    }

    /// Installs the backend callbacks. Called once from `AzuroseIosBackend.init`.
    func setHandlers(
        onInterruptionBegan: @escaping () -> Void,
        onInterruptionEnded: @escaping (Bool) -> Void,
        onRouteChanged: @escaping (AVAudioSession.RouteChangeReason) -> Void,
        onMediaServicesReset: @escaping () -> Void
    ) {
        lock.lock()
        interruptionBeganHandler = onInterruptionBegan
        interruptionEndedHandler = onInterruptionEnded
        routeChangedHandler = onRouteChanged
        mediaServicesResetHandler = onMediaServicesReset
        lock.unlock()
    }

    /// Sets the playback category once. Deliberately does not activate the session: audio
    /// hardware is only taken when a file actually loads.
    func configureCategory() {
        lock.lock()
        let alreadyConfigured = configuredCategory
        lock.unlock()
        if alreadyConfigured {
            return
        }
        let session = AVAudioSession.sharedInstance()
        do {
            try session.setCategory(.playback, mode: .default, options: [])
            lock.lock()
            configuredCategory = true
            lock.unlock()
            log.info("AVAudioSession category=.playback mode=.default")
        } catch {
            log.error("setCategory(.playback) failed: \(error.localizedDescription, privacy: .public)")
        }
    }

    /// Activates the session for playback, requesting `sampleRate` on the hardware when the
    /// engine knows the file's rate. Safe to call repeatedly.
    func prepareForPlayback(sampleRate: Double) {
        configureCategory()
        let session = AVAudioSession.sharedInstance()
        if sampleRate.isFinite && sampleRate > 0 {
            do {
                try session.setPreferredSampleRate(sampleRate)
                log.info("preferred sample rate requested: \(sampleRate) Hz")
            } catch {
                log.error("setPreferredSampleRate(\(sampleRate)) failed: \(error.localizedDescription, privacy: .public)")
            }
        }
        do {
            try session.setActive(true)
        } catch {
            log.error("AVAudioSession.setActive(true) failed: \(error.localizedDescription, privacy: .public)")
        }
        let snapshot = outputSnapshot()
        let preferred = session.preferredSampleRate
        log.info("audio session ready: route=\(snapshot.routeName, privacy: .public) rate=\(snapshot.sampleRate) channels=\(snapshot.channels) preferred=\(preferred)")
    }

    /// Re-activates the session after an interruption or before resuming playback.
    func activate() {
        configureCategory()
        let session = AVAudioSession.sharedInstance()
        do {
            try session.setActive(true)
        } catch {
            log.error("AVAudioSession.setActive(true) failed: \(error.localizedDescription, privacy: .public)")
        }
    }

    /// Releases the audio session on engine shutdown.
    func deactivate() {
        let session = AVAudioSession.sharedInstance()
        do {
            try session.setActive(false, options: .notifyOthersOnDeactivation)
            log.info("audio session deactivated")
        } catch {
            log.error("AVAudioSession.setActive(false) failed: \(error.localizedDescription, privacy: .public)")
        }
    }

    /// Current hardware output route name, rate and channel count.
    func outputSnapshot() -> IosAudioOutputSnapshot {
        let session = AVAudioSession.sharedInstance()
        let outputs = session.currentRoute.outputs
        let name = outputs.first?.portName ?? "Speaker"
        let rate = session.sampleRate
        let channels = session.outputNumberOfChannels
        return IosAudioOutputSnapshot(
            routeName: name.isEmpty ? "Speaker" : name,
            sampleRate: rate.isFinite && rate > 0 ? rate : 0,
            channels: channels > 0 ? channels : 2
        )
    }

    // MARK: - Notifications

    private func registerObservers() {
        let center = NotificationCenter.default

        let interruption = center.addObserver(
            forName: AVAudioSession.interruptionNotification,
            object: nil,
            queue: nil
        ) { [weak self] notification in
            self?.handleInterruption(notification)
        }

        let route = center.addObserver(
            forName: AVAudioSession.routeChangeNotification,
            object: nil,
            queue: nil
        ) { [weak self] notification in
            self?.handleRouteChange(notification)
        }

        let reset = center.addObserver(
            forName: AVAudioSession.mediaServicesWereResetNotification,
            object: nil,
            queue: nil
        ) { [weak self] _ in
            self?.handleMediaServicesReset()
        }

        observers = [interruption, route, reset]
    }

    private func handleMediaServicesReset() {
        log.error("AVAudioSession media services were reset; reconfiguring session")
        lock.lock()
        configuredCategory = false
        let handler = mediaServicesResetHandler
        lock.unlock()
        configureCategory()
        handler?()
    }

    private func handleInterruption(_ notification: Notification) {
        let info = notification.userInfo
        let rawType = (info?[AVAudioSessionInterruptionTypeKey] as? NSNumber)?.uintValue
            ?? (info?[AVAudioSessionInterruptionTypeKey] as? UInt)
        guard let rawType = rawType,
              let type = AVAudioSession.InterruptionType(rawValue: rawType)
        else {
            log.error("interruption notification without a valid type")
            return
        }
        switch type {
        case .began:
            log.info("AVAudioSession interruption began")
            lock.lock()
            let handler = interruptionBeganHandler
            lock.unlock()
            handler?()
        case .ended:
            let rawOptions = (info?[AVAudioSessionInterruptionOptionKey] as? NSNumber)?.uintValue
                ?? (info?[AVAudioSessionInterruptionOptionKey] as? UInt)
                ?? 0
            let shouldResume = AVAudioSession.InterruptionOptions(rawValue: rawOptions)
                .contains(.shouldResume)
            log.info("AVAudioSession interruption ended shouldResume=\(shouldResume)")
            lock.lock()
            let handler = interruptionEndedHandler
            lock.unlock()
            handler?(shouldResume)
        @unknown default:
            log.info("AVAudioSession interruption with unknown type \(rawType)")
        }
    }

    private func handleRouteChange(_ notification: Notification) {
        let info = notification.userInfo
        let rawReason = (info?[AVAudioSessionRouteChangeReasonKey] as? NSNumber)?.uintValue
            ?? (info?[AVAudioSessionRouteChangeReasonKey] as? UInt)
            ?? 0
        let reason = AVAudioSession.RouteChangeReason(rawValue: rawReason)
            ?? .routeConfigurationChange
        let snapshot = outputSnapshot()
        log.info("AVAudioSession route change: reason=\(rawReason) route=\(snapshot.routeName, privacy: .public) rate=\(snapshot.sampleRate) channels=\(snapshot.channels)")
        lock.lock()
        let handler = routeChangedHandler
        lock.unlock()
        handler?(reason)
    }
}
