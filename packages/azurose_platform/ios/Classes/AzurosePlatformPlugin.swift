import Dispatch
import Flutter
import Foundation
import UIKit
import os

private let log = Logger(subsystem: "dev.okarin.azurose", category: "ios-plugin")

/// Flutter plugin entry point for iOS (WP9.4–WP9.6).
///
/// Registration order mirrors Android's one-engine rule (D-12):
///
/// 1. The Swift plugin is registered by the Flutter engine before Dart `main` runs. It parks
///    the `AzuroseIosBackend` singleton and calls the uniffi `engineInit(appDir:backend:)`
///    with `Application Support/Azurose` (so backups/settings stay out of the user-visible
///    `Documents/` folder while music lives there). Dart's first bridge `init` then reuses
///    this engine instance (`reused = true`).
/// 2. The engine learns where `Documents/` is before it starts. Security-scoped bookmarks are
///    restored asynchronously off the main thread so slow cloud/file providers never stall
///    launch; `ensureEngine` waits for initial restore off main before returning to Dart, and
///    `nowPlaying` subscribes to engine events.
/// 3. The `dev.okarin.azurose/platform` channel serves `ensureEngine`, `engineInstanceId`,
///    `pickIosMusicFolders`, `forgetIosMusicFolder`, `pickIosMusicFiles`, `pickIosDocuments`,
///    `pickIosExportFile`, `takeIosSharedFiles`, `iosAccessibleRoots`, `iosLostRoots`,
///    `iosDocumentsHasAudio` and `iosDiagnosticsLog`, and notifies Dart about files shared from
///    other apps (`iosSharedFilesImported`) or changed in `Documents/` (`iosDocumentsChanged`).
///
/// The Swift side stays thin: all queue/shuffle/repeat/crossfade policy is in the Rust
/// engine. Remote commands call the engine directly through uniffi, never Dart.
@objc(AzurosePlatformPlugin)
public final class AzurosePlatformPlugin: NSObject, FlutterPlugin, FlutterSceneLifeCycleDelegate,
    @unchecked Sendable
{
    private static let channelName = "dev.okarin.azurose/platform"

    private let backend = AzuroseIosBackend.shared
    private let libraryRoots = IosLibraryRoots.shared
    private let nowPlaying = IosNowPlaying.shared
    private let engineQueue = DispatchQueue(
        label: "dev.okarin.azurose.engine-bootstrap",
        qos: .userInitiated
    )
    private let detachLock = NSLock()
    private var isDetached = false
    private var channel: FlutterMethodChannel?
    private var videoChannel: IosVideoTextureChannel?
    private var foregroundObserver: NSObjectProtocol?
    private var lastDocumentsFingerprint: String?

    private func detached() -> Bool {
        detachLock.lock()
        defer { detachLock.unlock() }
        return isDetached
    }

    private func markDetached() {
        detachLock.lock()
        isDetached = true
        detachLock.unlock()
    }
    /// Imports of shared files Dart has not asked about yet. Main thread only.
    private var sharedOutcomes: [Result<[String], IosPickerError>] = []

    public static func register(with registrar: FlutterPluginRegistrar) {
        let channel = FlutterMethodChannel(
            name: channelName,
            binaryMessenger: registrar.messenger()
        )
        let instance = AzurosePlatformPlugin()
        instance.channel = channel
        let video = IosVideoTextureChannel(
            messenger: registrar.messenger(),
            textureRegistry: registrar.textures(),
            backend: instance.backend
        )
        instance.videoChannel = video
        instance.backend.setVideoTextureChannel(video)
        registrar.addMethodCallDelegate(instance, channel: channel)
        registrar.addSceneDelegate(instance)
        instance.bootstrap()
    }

    // MARK: - Bootstrap

    private func bootstrap() {
        IosDiagnostics.start()
        libraryRoots.openDocuments()

        // Restore security-scoped roots asynchronously off the main thread so slow cloud
        // or file-provider bookmarks never stall launch or trigger a watchdog timeout.
        // `ensureEngine()` waits for initial restore off-main before returning to Dart.
        libraryRoots.restoreAccessibleRootsAsync()

        // Remote commands are configured on main during plugin registration, backed by
        // the backend's live playback state so local interruption/route pauses never get
        // masked by a stale 1 Hz engine snapshot.
        nowPlaying.setIsPlayingProvider { [weak backend = self.backend] in
            backend?.liveIsPlaying()
        }
        nowPlaying.start()

        let supportDir = Self.applicationSupportDirectory()
        // Move Rust engine startup off the main thread so cold launch renders the first frame
        // without blocking on store loads; `ensureEngine()` shares the same serial `engineQueue`.
        engineQueue.async { [weak self] in
            guard let self = self, !self.detached() else { return }
            let registered = engineRegisterBackend(backend: self.backend)
            var initDescription = "already-running"
            if !engineIsRunning() {
                do {
                    let info = try engineInit(appDir: supportDir, backend: self.backend)
                    initDescription = "appDir=\(info.appDir) backend=\(info.backend) reused=\(info.reused)"
                } catch {
                    IosDiagnostics.note("startup: the engine did not start, \(IosDiagnostics.describe(error))")
                    initDescription = "failed: \(String(describing: error))"
                    log.error("engineInit failed: \(String(describing: error), privacy: .public)")
                }
            }
            guard !self.detached() else { return }
            log.info("plugin attached: backendRegistered=\(registered) supportDir=\(supportDir, privacy: .public) init=\(initDescription, privacy: .public) running=\(engineIsRunning()) id=\(engineInstanceId())")

            self.nowPlaying.subscribeIfNeeded()
            if engineIsRunning() {
                log.info("engine running id=\(engineInstanceId()) with AVAudioEngine backend")
            }
            guard !self.detached() else { return }
            self.lastDocumentsFingerprint = self.libraryRoots.documentsAudioFingerprint()
        }
        foregroundObserver = NotificationCenter.default.addObserver(
            forName: UIApplication.willEnterForegroundNotification,
            object: nil,
            queue: nil
        ) { [weak self] _ in
            guard let self = self else { return }
            self.engineQueue.async { [weak self] in
                guard let self = self, !self.detached(), engineIsRunning() else { return }
                let next = self.libraryRoots.documentsAudioFingerprint()
                let previous = self.lastDocumentsFingerprint
                self.lastDocumentsFingerprint = next
                if let previous, previous != next {
                    log.info("Documents folder changed while backgrounded; requesting library rescan")
                    let hasFiles = !next.isEmpty
                    DispatchQueue.main.async { [weak self] in
                        guard let self = self, !self.detached() else { return }
                        if let channel = self.channel {
                            channel.invokeMethod(
                                "iosDocumentsChanged",
                                arguments: ["hasFiles": hasFiles]
                            )
                        } else {
                            self.engineQueue.async {
                                guard engineIsRunning() else { return }
                                try? engineSend(command: .rescanLibrary)
                            }
                        }
                    }
                }
            }
        }
    }

    /// `<Application Support>/Azurose`: app-private (never user-visible in Files) and
    /// distinct from the music library in `Documents/`.
    private static func applicationSupportDirectory() -> String {
        let fileManager = FileManager.default
        let base = fileManager.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSHomeDirectory())
                .appendingPathComponent("Library/Application Support", isDirectory: true)
        let directory = base.appendingPathComponent("Azurose", isDirectory: true)
        do {
            try fileManager.createDirectory(at: directory, withIntermediateDirectories: true, attributes: nil)
        } catch {
            log.error("creating Application Support/Azurose failed: \(error.localizedDescription, privacy: .public)")
        }
        return directory.path
    }

    private func ensureEngineSync() -> Bool {
        if detached() { return false }
        libraryRoots.waitForInitialRestore()
        if detached() { return false }
        if !engineIsRunning() {
            do {
                let info = try engineInit(
                    appDir: Self.applicationSupportDirectory(),
                    backend: backend
                )
                log.info("ensureEngine init: appDir=\(info.appDir, privacy: .public) backend=\(info.backend) reused=\(info.reused)")
            } catch {
                log.error("ensureEngine engineInit failed: \(String(describing: error), privacy: .public)")
                return false
            }
        }
        nowPlaying.setIsPlayingProvider { [weak backend = self.backend] in
            backend?.liveIsPlaying()
        }
        nowPlaying.start()
        let running = engineIsRunning()
        log.info("ensureEngine running=\(running) id=\(engineInstanceId())")
        return running
    }

    // MARK: - FlutterPlugin

    public func handle(_ call: FlutterMethodCall, result: @escaping FlutterResult) {
        switch call.method {
        case "ensureEngine":
            engineQueue.async { [weak self] in
                let ok = self?.ensureEngineSync() ?? false
                DispatchQueue.main.async {
                    result(ok)
                }
            }
        case "engineInstanceId":
            engineQueue.async {
                let id = Int64(bitPattern: engineInstanceId())
                DispatchQueue.main.async {
                    result(id)
                }
            }
        case "pickIosMusicFolders":
            pick(call.method, result: result) { roots, presenter, completion in
                roots.pickFolders(from: presenter, completion: completion)
            }
        case "forgetIosMusicFolder":
            guard let folder = (call.arguments as? [String: Any])?["folder"] as? String else {
                result(FlutterError(code: "bad_arguments", message: "Missing folder.", details: nil))
                return
            }
            libraryRoots.forgetFolder(folder)
            result(nil)
        case "pickIosMusicFiles":
            pick(call.method, result: result) { roots, presenter, completion in
                roots.pickFiles(from: presenter, completion: completion)
            }
        case "pickIosDocuments":
            let arguments = call.arguments as? [String: Any]
            guard let name = arguments?["kind"] as? String, let kind = IosDocumentKind(rawValue: name)
            else {
                result(FlutterError(code: "bad_arguments", message: "Unknown document kind.", details: nil))
                return
            }
            let multiple = arguments?["multiple"] as? Bool ?? false
            pick(call.method, result: result) { roots, presenter, completion in
                roots.pickDocuments(kind, multiple: multiple, from: presenter, completion: completion)
            }
        case "pickIosExportFile":
            guard let name = (call.arguments as? [String: Any])?["name"] as? String, !name.isEmpty
            else {
                result(FlutterError(code: "bad_arguments", message: "Missing file name.", details: nil))
                return
            }
            pick(call.method, result: result) { roots, presenter, completion in
                roots.pickExportFile(named: name, from: presenter, completion: completion)
            }
        case "takeIosSharedFiles":
            takeSharedFiles(result)
        case "iosAccessibleRoots":
            DispatchQueue.global(qos: .userInitiated).async {
                let roots = IosLibraryRoots.shared.restoreAccessibleRoots()
                DispatchQueue.main.async {
                    result(roots)
                }
            }
        case "iosLostRoots":
            result(libraryRoots.lostRootFolders())
        case "iosDocumentsHasAudio":
            engineQueue.async { [weak self] in
                guard let self = self, !self.detached() else {
                    DispatchQueue.main.async { result(false) }
                    return
                }
                let fp = self.lastDocumentsFingerprint ?? self.libraryRoots.documentsAudioFingerprint()
                self.lastDocumentsFingerprint = fp
                let hasFiles = !fp.isEmpty
                DispatchQueue.main.async {
                    result(hasFiles)
                }
            }
        case "iosDiagnosticsLog":
            DispatchQueue.global(qos: .utility).async {
                let text = IosDiagnostics.readLog()
                DispatchQueue.main.async {
                    result(text)
                }
            }
        case "signInYtm":
            DispatchQueue.main.async {
                guard let presenter = Self.topViewController(),
                      !presenter.isBeingDismissed,
                      presenter.presentedViewController == nil
                else {
                    result(nil)
                    return
                }
                IosYtmSignInController.present(from: presenter) { cookieHeader in
                    result(cookieHeader)
                }
            }
        default:
            result(FlutterMethodNotImplemented)
        }
    }

    public func detachFromEngine(for registrar: FlutterPluginRegistrar) {
        markDetached()
        if let obs = foregroundObserver {
            NotificationCenter.default.removeObserver(obs)
            foregroundObserver = nil
        }
        channel?.setMethodCallHandler(nil)
        channel = nil
        backend.setVideoTextureChannel(nil)
        videoChannel?.dispose()
        videoChannel = nil
        nowPlaying.shutdown()
        libraryRoots.stopAccess()
        log.info("plugin detached")
    }

    // MARK: - Files shared from other apps

    /// "Share → Azurose" while the app was not running.
    public func scene(
        _ scene: UIScene,
        willConnectTo session: UISceneSession,
        options connectionOptions: UIScene.ConnectionOptions?
    ) -> Bool {
        importShared(connectionOptions?.urlContexts ?? [])
    }

    /// "Share → Azurose" while the app was running.
    public func scene(_ scene: UIScene, openURLContexts URLContexts: Set<UIOpenURLContext>) -> Bool {
        importShared(URLContexts)
    }

    private func importShared(_ contexts: Set<UIOpenURLContext>) -> Bool {
        let files = contexts.map { $0.url }.filter { $0.isFileURL }
        if files.isEmpty { return false }
        libraryRoots.importSharedFiles(files) { [weak self] outcome in
            // Dart may not be running yet, so it fetches the outcome when it is ready.
            self?.sharedOutcomes.append(outcome)
            self?.channel?.invokeMethod("iosSharedFilesImported", arguments: nil)
        }
        return true
    }

    /// Answers with every file stored since the last call; an error only when none was.
    private func takeSharedFiles(_ result: FlutterResult) {
        let outcomes = sharedOutcomes
        sharedOutcomes = []
        let paths = outcomes.flatMap { (try? $0.get()) ?? [] }
        if paths.isEmpty, case .failure(let error)? = outcomes.last {
            result(FlutterError(code: error.code, message: error.message, details: nil))
        } else {
            result(paths)
        }
    }

    // MARK: - UIDocumentPicker presentation

    private func pick(
        _ method: String,
        result: @escaping FlutterResult,
        present: @escaping (IosLibraryRoots, UIViewController, @escaping IosLibraryRoots.PathsCompletion) -> Void
    ) {
        DispatchQueue.main.async { [weak self] in
            self?.presentPicker(method, result: result, present: present)
        }
    }

    private func presentPicker(
        _ method: String,
        result: @escaping FlutterResult,
        present: (IosLibraryRoots, UIViewController, @escaping IosLibraryRoots.PathsCompletion) -> Void
    ) {
        guard let presenter = Self.topViewController(),
              !presenter.isBeingDismissed,
              presenter.presentedViewController == nil
        else {
            IosDiagnostics.note("\(method): refused, no screen to present from")
            result(
                FlutterError(
                    code: "no_presenter",
                    message: "No active view controller is available to present the document picker.",
                    details: nil
                )
            )
            return
        }
        present(libraryRoots, presenter) { outcome in
            switch outcome {
            case .success(let paths):
                log.info("\(method, privacy: .public) returned \(paths.count) path(s)")
                result(paths)
            case .failure(let error):
                log.error("\(method, privacy: .public) failed (\(error.code, privacy: .public)): \(error.message, privacy: .public)")
                result(
                    FlutterError(
                        code: error.code,
                        message: error.message,
                        details: nil
                    )
                )
            }
        }
    }

    private static func topViewController() -> UIViewController? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let orderedScenes =
            scenes.filter { $0.activationState == .foregroundActive }
            + scenes.filter { $0.activationState == .foregroundInactive }
            + scenes.filter {
                $0.activationState != .foregroundActive && $0.activationState != .foregroundInactive
            }
        var root: UIViewController?
        for scene in orderedScenes {
            let candidates = scene.windows.filter { $0.rootViewController != nil }
            if let key = candidates.first(where: { $0.isKeyWindow }) {
                root = key.rootViewController
                break
            }
            if let visible = candidates.first(where: { !$0.isHidden }) ?? candidates.first {
                root = visible.rootViewController
                break
            }
        }
        guard var controller = root else {
            return nil
        }
        while let presented = controller.presentedViewController {
            if let navigation = presented as? UINavigationController {
                controller = navigation.visibleViewController ?? navigation
            } else if let tabs = presented as? UITabBarController {
                controller = tabs.selectedViewController ?? tabs
            } else {
                controller = presented
            }
        }
        return controller
    }
}
