import Dispatch
import Foundation
import UIKit
import UniformTypeIdentifiers
import os

private let log = Logger(subsystem: "dev.okarin.azurose", category: "ios-library")

/// The iOS library roots (WP9.6): the app's Files-visible `Documents/` folder plus user
/// folders chosen through `UIDocumentPickerViewController`.
///
/// iOS has no stable absolute paths across installs, so every picked folder is persisted
/// as a **security-scoped bookmark** in `UserDefaults` under
/// `dev.okarin.azurose.ios.bookmarks`, keyed by a stable `rootId` (the O-02
/// `root:<rootId>/<relPath>` identity). At startup (and whenever the roots are read) each
/// bookmark is resolved and `url.startAccessingSecurityScopedResource()` is called; the
/// access stays active for the process so the Rust `DirectoryWalker`/`AVAudioFile` can
/// read the files, and is balanced by `stopAccessingSecurityScopedResource()` on teardown.
///
/// The platform adapter currently returns **resolved absolute paths** (the engine's
/// `DirectoryWalker` walks real folders); the same `rootId` is also the stable root
/// identity needed for the O-02 `root:` track-ID mapping. Re-picking an already stored
/// folder reuses its `rootId` instead of creating a new one.
enum IosPickerError: Error {
    case busy
    case noPresenter(String)
    /// Folders were picked, but iOS granted access to none of them.
    case accessDenied
    /// Files were picked, but none could be stored in `Documents/`.
    case importFailed

    var code: String {
        switch self {
        case .busy:
            return "picker_busy"
        case .noPresenter:
            return "no_presenter"
        case .accessDenied:
            return "access_denied"
        case .importFailed:
            return "import_failed"
        }
    }

    var message: String {
        switch self {
        case .busy:
            return "A document picker is already open."
        case .noPresenter(let detail):
            return detail
        case .accessDenied:
            return "iOS did not grant access to the picked folders."
        case .importFailed:
            return "The picked files could not be copied into the app's Documents folder."
        }
    }
}

final class IosLibraryRoots: NSObject, UIDocumentPickerDelegate,
    UIAdaptivePresentationControllerDelegate, @unchecked Sendable
{
    static let shared = IosLibraryRoots()

    /// `UserDefaults` key holding `[rootId: bookmarkData]`.
    static let bookmarksKey = "dev.okarin.azurose.ios.bookmarks"

    private enum PickerKind {
        case folders
        case files
    }

    /// Lossless and lossy formats the iOS backend decodes; `UTType.audio` already covers most
    /// of them, the explicit list keeps them selectable when a provider reports a bare type.
    private static let audioFileExtensions = [
        "flac", "alac", "m4a", "aac", "mp3", "wav", "aif", "aiff",
    ]

    private struct ActiveScope {
        let url: URL
        let scoped: Bool
    }

    private let lock = NSLock()
    private let restoreQueue = DispatchQueue(
        label: "dev.okarin.azurose.ios-library-restore",
        qos: .utility
    )
    private let initialRestoreGroup = DispatchGroup()
    private var initialRestoreScheduled = false
    private var restoreGeneration: UInt64 = 0
    private var activeScopes: [String: ActiveScope] = [:]
    // Main-thread only: one document picker at a time.
    private var pendingPickerCompletion: ((Result<[String], IosPickerError>) -> Void)?
    private var pendingPickerKind: PickerKind = .folders

    private override init() {
        super.init()
    }

    // MARK: - Documents folder

    /// The app's Files-visible `Documents/` path. iOS shows it in Files when the Runner's
    /// `Info.plist` sets `UIFileSharingEnabled` and `LSSupportsOpeningDocumentsInPlace`.
    func documentsPath() -> String {
        documentsURL().path
    }

    private func documentsURL() -> URL {
        let fileManager = FileManager.default
        let url = fileManager.urls(for: .documentDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Documents", isDirectory: true)
        if !fileManager.fileExists(atPath: url.path) {
            try? fileManager.createDirectory(at: url, withIntermediateDirectories: true, attributes: nil)
        }
        return url
    }

    // MARK: - Restore / accessible roots

    /// Starts restoring persisted bookmarks on a background utility queue so plugin
    /// registration never blocks the main thread on slow cloud/file-provider bookmarks.
    func restoreAccessibleRootsAsync() {
        let generation: UInt64? = withLock {
            if self.initialRestoreScheduled { return nil }
            self.initialRestoreScheduled = true
            self.initialRestoreGroup.enter()
            return self.restoreGeneration
        }
        guard let expectedGeneration = generation else { return }
        let group = self.initialRestoreGroup
        restoreQueue.async { [weak self] in
            defer { group.leave() }
            guard let self = self else { return }
            let documents = self.documentsURL().path
            let roots: [String]? = self.withLock {
                guard self.restoreGeneration == expectedGeneration else { return nil }
                return self.restoreAccessibleRootsLocked(documents: documents)
            }
            if let roots = roots {
                log.info("background restore completed with \(roots.count) accessible iOS library root(s)")
            }
        }
    }

    /// Waits off the main thread for any in-flight startup bookmark restore to finish.
    func waitForInitialRestore() {
        assert(!Thread.isMainThread, "waitForInitialRestore must not run on the main thread")
        initialRestoreGroup.wait()
    }

    /// Resolves every persisted bookmark, starts security-scoped access for it (idempotent
    /// while the same root is already active), refreshes stale bookmarks, and returns the
    /// Documents folder followed by every accessible root as resolved absolute paths.
    func restoreAccessibleRoots() -> [String] {
        let documents = documentsURL().path
        return withLock {
            restoreAccessibleRootsLocked(documents: documents)
        }
    }

    private func restoreAccessibleRootsLocked(documents: String) -> [String] {
        let stored = storedBookmarks()
        var updated: [String: Data] = [:]
        var paths: [String] = []
        for (rootId, data) in stored {
            var stale = false
            do {
                let url = try URL(
                    resolvingBookmarkData: data,
                    options: [.withoutUI],
                    relativeTo: nil,
                    bookmarkDataIsStale: &stale
                )
                // Start security-scoped access BEFORE refreshing a stale bookmark so
                // iOS permits creating replacement bookmarkData for the URL.
                startAccessLocked(rootId: rootId, url: url)
                if stale,
                   let refreshed = try? url.bookmarkData(
                       options: .minimalBookmark,
                       includingResourceValuesForKeys: nil,
                       relativeTo: nil
                   ) {
                    updated[rootId] = refreshed
                    log.info("refreshed stale bookmark for root \(rootId, privacy: .public)")
                } else {
                    updated[rootId] = data
                }
                let path = url.standardizedFileURL.path
                if !path.isEmpty && !paths.contains(path) {
                    paths.append(path)
                }
            } catch {
                log.error("bookmark for root \(rootId, privacy: .public) failed to resolve: \(error.localizedDescription, privacy: .public)")
                // Keep the stored bookmark so a temporarily unavailable provider can
                // recover on a later launch.
                updated[rootId] = data
            }
        }
        if updated != stored {
            saveBookmarks(updated)
        }
        return [documents] + paths.sorted()
    }

    /// Balances every active security-scoped access (plugin detach / teardown).
    func stopAccess() {
        withLock {
            restoreGeneration &+= 1
            for scope in activeScopes.values where scope.scoped {
                scope.url.stopAccessingSecurityScopedResource()
            }
            activeScopes.removeAll()
            initialRestoreScheduled = false
        }
    }

    // MARK: - Folder and file pickers

    /// Presents the multi-select folder picker from `presenter` (must be called on the main
    /// thread). `completion` receives `.success(paths)` (empty when cancelled) or
    /// `.failure(IosPickerError)` when another picker is open or presentation is rejected.
    func pickFolders(
        from presenter: UIViewController,
        completion: @escaping (Result<[String], IosPickerError>) -> Void
    ) {
        present(.folders, from: presenter, completion: completion)
    }

    /// Presents the multi-select audio file picker. iOS hands over temporary copies, which are
    /// moved into the Files-visible `Documents/` folder; `completion` receives their new paths
    /// (empty when cancelled).
    func pickFiles(
        from presenter: UIViewController,
        completion: @escaping (Result<[String], IosPickerError>) -> Void
    ) {
        present(.files, from: presenter, completion: completion)
    }

    private func present(
        _ kind: PickerKind,
        from presenter: UIViewController,
        completion: @escaping (Result<[String], IosPickerError>) -> Void
    ) {
        if !Thread.isMainThread {
            DispatchQueue.main.async { [weak self] in
                self?.present(kind, from: presenter, completion: completion)
            }
            return
        }
        if pendingPickerCompletion != nil {
            log.info("document picker already presented; reporting picker_busy")
            completion(.failure(.busy))
            return
        }
        if presenter.isBeingDismissed
            || presenter.presentedViewController != nil
            || presenter.viewIfLoaded?.window == nil
        {
            log.error("document picker presenter cannot present right now")
            completion(.failure(.noPresenter("Active view controller cannot present the document picker right now.")))
            return
        }
        let picker: UIDocumentPickerViewController
        switch kind {
        case .folders:
            picker = UIDocumentPickerViewController(
                forOpeningContentTypes: [UTType.folder],
                asCopy: false
            )
        case .files:
            let types = [UTType.audio] + Self.audioFileExtensions.compactMap {
                UTType(filenameExtension: $0)
            }
            picker = UIDocumentPickerViewController(forOpeningContentTypes: types, asCopy: true)
        }
        picker.allowsMultipleSelection = true
        picker.delegate = self
        pendingPickerCompletion = completion
        pendingPickerKind = kind
        // A swipe-down dismissal must also end the pick, or the UI keeps waiting for it.
        picker.presentationController?.delegate = self
        presenter.present(picker, animated: true, completion: nil)
        if presenter.presentedViewController !== picker && picker.presentingViewController == nil {
            let failed = pendingPickerCompletion
            pendingPickerCompletion = nil
            log.error("UIKit refused to present the iOS document picker")
            failed?(.failure(.noPresenter("Unable to present the document picker.")))
            return
        }
        log.info("presented iOS document picker")
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        let completion = pendingPickerCompletion
        let kind = pendingPickerKind
        pendingPickerCompletion = nil
        guard let completion = completion else { return }
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            guard let self = self else {
                DispatchQueue.main.async { completion(.success([])) }
                return
            }
            let paths: [String]
            let failure: IosPickerError
            switch kind {
            case .folders:
                paths = self.withLock { self.registerPickedFoldersLocked(urls) }
                failure = .accessDenied
            case .files:
                paths = self.importPickedFiles(urls)
                failure = .importFailed
            }
            // An empty success means "cancelled" to Dart; a pick that yielded nothing is an error.
            let outcome: Result<[String], IosPickerError> =
                paths.isEmpty && !urls.isEmpty ? .failure(failure) : .success(paths)
            DispatchQueue.main.async {
                completion(outcome)
            }
        }
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        finishCancelledPick()
    }

    func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
        finishCancelledPick()
    }

    private func finishCancelledPick() {
        guard let completion = pendingPickerCompletion else { return }
        pendingPickerCompletion = nil
        log.info("iOS document picker cancelled")
        completion(.success([]))
    }

    // MARK: - File import

    /// Moves the picker's temporary copies into `Documents/`. A file that is already there with
    /// the same content is reused; a different file under the same name gets a numbered name.
    private func importPickedFiles(_ urls: [URL]) -> [String] {
        let fileManager = FileManager.default
        let documents = documentsURL()
        var imported: [String] = []
        for url in urls {
            let scoped = url.startAccessingSecurityScopedResource()
            defer {
                if scoped { url.stopAccessingSecurityScopedResource() }
            }
            let stem = url.deletingPathExtension().lastPathComponent
            let ext = url.pathExtension
            var target = documents.appendingPathComponent(url.lastPathComponent)
            var number = 2
            var alreadyStored = false
            while fileManager.fileExists(atPath: target.path) {
                if fileManager.contentsEqual(atPath: url.path, andPath: target.path) {
                    alreadyStored = true
                    break
                }
                let name = ext.isEmpty ? "\(stem) \(number)" : "\(stem) \(number).\(ext)"
                target = documents.appendingPathComponent(name)
                number += 1
            }
            do {
                if alreadyStored {
                    try? fileManager.removeItem(at: url)
                } else {
                    try fileManager.moveItem(at: url, to: target)
                }
                imported.append(target.path)
            } catch {
                log.error("importing a picked file failed: \(error.localizedDescription, privacy: .public)")
            }
        }
        log.info("imported \(imported.count) of \(urls.count) picked file(s)")
        return imported
    }

    // MARK: - Bookmark storage

    private func registerPickedFoldersLocked(_ urls: [URL]) -> [String] {
        var bookmarks = storedBookmarks()
        var existingByPath: [String: String] = [:]
        for (rootId, data) in bookmarks {
            var stale = false
            if let resolved = try? URL(
                resolvingBookmarkData: data,
                options: [.withoutUI],
                relativeTo: nil,
                bookmarkDataIsStale: &stale
            ) {
                existingByPath[resolved.standardizedFileURL.path] = rootId
            }
        }
        for (rootId, scope) in activeScopes {
            let path = scope.url.standardizedFileURL.path
            if existingByPath[path] == nil {
                existingByPath[path] = rootId
            }
        }

        var granted: [String] = []
        for url in urls {
            let path = url.standardizedFileURL.path
            guard !path.isEmpty else { continue }
            let rootId: String
            if let existing = existingByPath[path] {
                rootId = existing
            } else {
                rootId = "r" + UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
                existingByPath[path] = rootId
            }
            // Hold the security scope for the process before any scan/read touches the
            // folder; `restoreAccessibleRoots` keeps it alive across launches.
            let existedBefore = bookmarks[rootId] != nil
            startAccessLocked(rootId: rootId, url: url)
            do {
                let data = try url.bookmarkData(
                    options: .minimalBookmark,
                    includingResourceValuesForKeys: nil,
                    relativeTo: nil
                )
                bookmarks[rootId] = data
            } catch {
                log.error("saving bookmark for \(url.lastPathComponent, privacy: .public) failed: \(error.localizedDescription, privacy: .public); skipping unpersisted root")
                if !existedBefore {
                    stopAccessLocked(rootId: rootId)
                    existingByPath.removeValue(forKey: path)
                }
                continue
            }
            if !granted.contains(path) {
                granted.append(path)
            }
            log.info("picked iOS root \(rootId, privacy: .public) at \(path, privacy: .public)")
        }
        saveBookmarks(bookmarks)
        return granted
    }

    private func stopAccessLocked(rootId: String) {
        if let existing = activeScopes.removeValue(forKey: rootId), existing.scoped {
            existing.url.stopAccessingSecurityScopedResource()
        }
    }

    private func startAccessLocked(rootId: String, url: URL) {
        let standardizedPath = url.standardizedFileURL.path
        if let existing = activeScopes[rootId],
           existing.url.standardizedFileURL.path == standardizedPath {
            return // already holding this scope for the process
        }
        if let existing = activeScopes[rootId] {
            if existing.scoped {
                existing.url.stopAccessingSecurityScopedResource()
            }
            activeScopes.removeValue(forKey: rootId)
        }
        let scoped = url.startAccessingSecurityScopedResource()
        if !scoped {
            // URLs inside the app container (often the provider's own file) can be readable
            // without a scope; remember not to call stop for access we never started.
            log.info("root \(rootId, privacy: .public) accessible without explicit security scope: \(url.lastPathComponent, privacy: .public)")
        }
        activeScopes[rootId] = ActiveScope(url: url, scoped: scoped)
    }

    private func storedBookmarks() -> [String: Data] {
        guard let raw = UserDefaults.standard.dictionary(forKey: Self.bookmarksKey) else {
            return [:]
        }
        var bookmarks: [String: Data] = [:]
        for (rootId, value) in raw {
            if let data = value as? Data {
                bookmarks[rootId] = data
            }
        }
        return bookmarks
    }

    private func saveBookmarks(_ bookmarks: [String: Data]) {
        UserDefaults.standard.set(bookmarks, forKey: Self.bookmarksKey)
    }

    // MARK: - Lock helper

    private func withLock<T>(_ body: () -> T) -> T {
        lock.lock()
        defer { lock.unlock() }
        return body()
    }
}
