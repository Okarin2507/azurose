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
final class IosLibraryRoots: @unchecked Sendable {
    static let shared = IosLibraryRoots()

    /// `UserDefaults` key holding `[rootId: bookmarkData]`.
    static let bookmarksKey = "dev.okarin.azurose.ios.bookmarks"

    /// Receives the picked paths, empty when the user cancelled.
    typealias PathsCompletion = (Result<[String], IosPickerError>) -> Void

    /// The files the library scans (`AUDIO_EXTENSIONS` in `azurose-core`). A copy of anything
    /// else would sit in `Documents/` without ever showing up in the app.
    private static let scannedExtensions: Set<String> = [
        "flac", "mp3", "wav", "aac", "ogg", "m4a", "wma", "aiff", "alac", "opus", "dsf", "dff",
    ]

    /// How long startup waits for the bookmarks; a file provider that is offline can take
    /// minutes to resolve one.
    private static let restoreTimeout: TimeInterval = 5

    private struct ActiveScope {
        let url: URL
        let scoped: Bool
    }

    private let lock = NSLock()
    private let restoreQueue = DispatchQueue(
        label: "dev.okarin.azurose.ios-library-restore",
        qos: .utility
    )
    private let importQueue = DispatchQueue(
        label: "dev.okarin.azurose.ios-library-import",
        qos: .userInitiated
    )
    private let initialRestoreGroup = DispatchGroup()
    private var initialRestoreScheduled = false
    private var restoreGeneration: UInt64 = 0
    private var activeScopes: [String: ActiveScope] = [:]
    /// The folder of the last export; the engine writes there after the picker returned.
    private var exportScope: ActiveScope?

    private init() {}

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
        let scheduled: UInt64? = withLock {
            if self.initialRestoreScheduled { return nil }
            self.initialRestoreScheduled = true
            self.initialRestoreGroup.enter()
            return self.restoreGeneration
        }
        guard let generation = scheduled else { return }
        let group = self.initialRestoreGroup
        restoreQueue.async { [weak self] in
            defer { group.leave() }
            guard let self = self else { return }
            let roots = self.restoreRoots(generation: generation)
            log.info("background restore completed with \(roots.count) accessible iOS library root(s)")
        }
    }

    /// Waits off the main thread for the startup restore, but never longer than
    /// `restoreTimeout`: a slow file provider must not keep the app on its launch screen.
    /// The restore goes on; a root that is still closed keeps its tracks.
    func waitForInitialRestore() {
        assert(!Thread.isMainThread, "waitForInitialRestore must not run on the main thread")
        if initialRestoreGroup.wait(timeout: .now() + Self.restoreTimeout) == .timedOut {
            IosDiagnostics.note("startup: still waiting for the saved folders, going on without them")
        }
    }

    /// Resolves every persisted bookmark, starts security-scoped access for it (idempotent
    /// while the same root is already active), refreshes stale bookmarks, and returns the
    /// Documents folder followed by every accessible root as resolved absolute paths.
    func restoreAccessibleRoots() -> [String] {
        restoreRoots(generation: withLock { self.restoreGeneration })
    }

    /// Resolving can block for minutes while a provider is offline, so it happens without the
    /// lock: a folder the user picks meanwhile must not wait for it.
    private func restoreRoots(generation: UInt64) -> [String] {
        let documents = documentsURL().path
        var paths: [String] = []
        for (rootId, data) in withLock({ self.storedBookmarks() }) {
            var stale = false
            let url: URL
            do {
                url = try URL(
                    resolvingBookmarkData: data,
                    options: [.withoutUI],
                    relativeTo: nil,
                    bookmarkDataIsStale: &stale
                )
            } catch {
                // The bookmark stays stored so a temporarily unavailable provider can recover
                // on a later launch.
                IosDiagnostics.note("startup: a saved folder did not open, \(IosDiagnostics.describe(error))")
                continue
            }
            let started: Bool = withLock {
                guard self.restoreGeneration == generation else { return false }
                // Access starts BEFORE a stale bookmark is refreshed, or iOS refuses to
                // create the replacement.
                self.startAccessLocked(rootId: rootId, url: url)
                return true
            }
            guard started else { return [documents] }
            if stale,
               let refreshed = try? url.bookmarkData(
                   options: .minimalBookmark,
                   includingResourceValuesForKeys: nil,
                   relativeTo: nil
               ) {
                withLock { self.storeBookmarkLocked(refreshed, rootId: rootId) }
                log.info("refreshed stale bookmark for root \(rootId, privacy: .public)")
            }
            let path = url.standardizedFileURL.path
            if !path.isEmpty && !paths.contains(path) {
                paths.append(path)
            }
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
            replaceExportScopeLocked(with: nil)
            initialRestoreScheduled = false
        }
    }

    // MARK: - Folder and file pickers

    /// Lets the user pick music folders and keeps access to them across launches.
    func pickFolders(from presenter: UIViewController, completion: @escaping PathsCompletion) {
        pick(
            IosDocumentPicker.Request(
                label: "music folders",
                types: [.folder],
                asCopy: false,
                multiple: true
            ),
            from: presenter,
            completion: completion,
            work: registerPickedFolders
        )
    }

    /// Lets the user pick audio files. iOS hands over temporary copies, which are moved into
    /// the Files-visible `Documents/` folder; `completion` receives their new paths.
    func pickFiles(from presenter: UIViewController, completion: @escaping PathsCompletion) {
        // `UTType.audio` already covers these; the explicit types keep a file selectable when
        // its provider reports a bare type. An extension iOS does not know has no usable type.
        let types = Self.scannedExtensions.sorted()
            .compactMap { UTType(filenameExtension: $0) }
            .filter { !$0.isDynamic }
        pick(
            IosDocumentPicker.Request(
                label: "music files",
                types: [UTType.audio] + types,
                asCopy: true,
                multiple: true
            ),
            from: presenter,
            completion: completion,
            work: { self.importFiles($0, label: "music files") }
        )
    }

    /// Lets the user pick a document the engine reads once (cover, playlist, backup, history,
    /// PEQ profile). `completion` receives temporary copies that last until the app quits.
    func pickDocuments(
        _ kind: IosDocumentKind,
        multiple: Bool,
        from presenter: UIViewController,
        completion: @escaping PathsCompletion
    ) {
        pick(
            IosDocumentPicker.Request(
                label: "\(kind.rawValue) file",
                types: kind.types,
                asCopy: true,
                multiple: multiple
            ),
            from: presenter,
            completion: completion,
            work: { .success($0.map { $0.path }) }
        )
    }

    /// Lets the user pick the folder an export is written to; `completion` receives the path of
    /// the new file. The engine writes it after the picker is gone (some exports through a
    /// temporary file beside it), so access to the folder lasts until the next export.
    func pickExportFile(
        named name: String,
        from presenter: UIViewController,
        completion: @escaping PathsCompletion
    ) {
        pick(
            IosDocumentPicker.Request(
                label: "export folder",
                types: [.folder],
                asCopy: false,
                multiple: false
            ),
            from: presenter,
            completion: completion,
            work: { self.openExportFolder($0, name: name) }
        )
    }

    /// Runs `work` on the picked URLs off the main thread, because copying a file or opening a
    /// folder can wait for its provider.
    private func pick(
        _ request: IosDocumentPicker.Request,
        from presenter: UIViewController,
        completion: @escaping PathsCompletion,
        work: @escaping ([URL]) -> Result<[String], IosPickerError>
    ) {
        IosDocumentPicker.shared.present(request, from: presenter) { outcome in
            switch outcome {
            case .failure(let error):
                completion(.failure(error))
            case .success(let urls):
                if urls.isEmpty {
                    completion(.success([]))
                    return
                }
                DispatchQueue.global(qos: .userInitiated).async {
                    let result = work(urls)
                    DispatchQueue.main.async {
                        completion(result)
                    }
                }
            }
        }
    }

    private func openExportFolder(_ urls: [URL], name: String) -> Result<[String], IosPickerError> {
        guard let folder = urls.first else { return .success([]) }
        let scoped = folder.startAccessingSecurityScopedResource()
        withLock { self.replaceExportScopeLocked(with: ActiveScope(url: folder, scoped: scoped)) }
        // Only a hint for the log: the engine reports the export itself when it cannot write.
        let writable = FileManager.default.isWritableFile(atPath: folder.path)
        IosDiagnostics.note("export folder: scoped=\(scoped) writable=\(writable)")
        // Only the last component: the name must not lead out of the picked folder.
        let fileName = URL(fileURLWithPath: name).lastPathComponent
        var target = folder.appendingPathComponent(fileName)
        var number = 2
        while FileManager.default.fileExists(atPath: target.path) {
            target = folder.appendingPathComponent(Self.numbered(fileName, number))
            number += 1
        }
        return .success([target.path])
    }

    private func replaceExportScopeLocked(with scope: ActiveScope?) {
        if let previous = exportScope, previous.scoped {
            previous.url.stopAccessingSecurityScopedResource()
        }
        exportScope = scope
    }

    /// `song.flac` with number 2 is `song 2.flac`.
    private static func numbered(_ fileName: String, _ number: Int) -> String {
        let url = URL(fileURLWithPath: fileName)
        let stem = url.deletingPathExtension().lastPathComponent
        let ext = url.pathExtension
        return ext.isEmpty ? "\(stem) \(number)" : "\(stem) \(number).\(ext)"
    }

    // MARK: - File import

    /// Copies files another app shared with Azurose into `Documents/`, off the main thread. The
    /// completion runs on the main thread.
    func importSharedFiles(_ urls: [URL], completion: @escaping PathsCompletion) {
        importQueue.async {
            let result = self.importFiles(urls, label: "shared files")
            DispatchQueue.main.async {
                completion(result)
            }
        }
    }

    /// Stores `urls` in `Documents/`. A file that is already there with the same content is
    /// reused; a different file under the same name gets a numbered name.
    private func importFiles(_ urls: [URL], label: String) -> Result<[String], IosPickerError> {
        let documents = documentsURL()
        var imported: [String] = []
        var unsupported = 0
        for url in urls {
            guard let name = Self.libraryName(for: url) else {
                unsupported += 1
                continue
            }
            let scoped = url.startAccessingSecurityScopedResource()
            defer {
                if scoped { url.stopAccessingSecurityScopedResource() }
            }
            do {
                imported.append(try store(url, as: name, in: documents).path)
            } catch {
                IosDiagnostics.note("\(label): one copy failed, \(IosDiagnostics.describe(error))")
            }
        }
        IosDiagnostics.note(
            "\(label): imported \(imported.count) of \(urls.count), \(unsupported) unsupported"
        )
        if !imported.isEmpty { return .success(imported) }
        return .failure(unsupported == urls.count ? .unsupportedFiles : .importFailed)
    }

    /// The name a picked file gets in the library, or nil when the library cannot scan it.
    private static func libraryName(for url: URL) -> String? {
        let ext = url.pathExtension.lowercased()
        if ext == "aif" {
            // The same format as `.aiff`, but the library only scans the long extension.
            return url.deletingPathExtension().lastPathComponent + ".aiff"
        }
        return scannedExtensions.contains(ext) ? url.lastPathComponent : nil
    }

    private func store(_ url: URL, as name: String, in folder: URL) throws -> URL {
        let fileManager = FileManager.default
        let source = url.resolvingSymlinksInPath().path
        let library = folder.resolvingSymlinksInPath().path + "/"
        let isInboxCopy = source.hasPrefix(library + "Inbox/")
        if source.hasPrefix(library) && !isInboxCopy {
            return url // already in the library
        }
        // Only a copy iOS made for the app may be moved or removed. Everything else is the
        // user's own file.
        let isCopy = isInboxCopy
            || source.hasPrefix(fileManager.temporaryDirectory.resolvingSymlinksInPath().path + "/")
        var target = folder.appendingPathComponent(name)
        var number = 2
        while fileManager.fileExists(atPath: target.path) {
            if fileManager.contentsEqual(atPath: url.path, andPath: target.path) {
                if isCopy { try? fileManager.removeItem(at: url) }
                return target
            }
            target = folder.appendingPathComponent(Self.numbered(name, number))
            number += 1
        }
        if isCopy, (try? fileManager.moveItem(at: url, to: target)) != nil {
            return target
        }
        try copy(url, to: target)
        return target
    }

    /// Reads through a file coordinator, so a file that is still in the cloud is downloaded first
    /// and its owner does not change it halfway.
    private func copy(_ url: URL, to target: URL) throws {
        var coordinationError: NSError?
        var copyError: Error?
        NSFileCoordinator().coordinate(
            readingItemAt: url,
            options: .withoutChanges,
            error: &coordinationError
        ) { readable in
            do {
                try FileManager.default.copyItem(at: readable, to: target)
            } catch {
                copyError = error
            }
        }
        if let error = coordinationError ?? copyError {
            try? FileManager.default.removeItem(at: target) // half a file is worse than none
            throw error
        }
    }

    // MARK: - Bookmark storage

    /// Starts access to every picked folder and saves its bookmark. Re-picking an active root
    /// keeps its `rootId`.
    private func registerPickedFolders(_ urls: [URL]) -> Result<[String], IosPickerError> {
        var granted: [String] = []
        for url in urls {
            let path = url.standardizedFileURL.path
            guard !path.isEmpty, !granted.contains(path) else { continue }
            let (rootId, isNew): (String, Bool) = withLock {
                let known = self.activeScopes.first { $0.value.url.standardizedFileURL.path == path }
                let rootId = known?.key
                    ?? "r" + UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
                // Hold the security scope for the process before any scan/read touches the
                // folder; `restoreAccessibleRoots` keeps it alive across launches.
                self.startAccessLocked(rootId: rootId, url: url)
                return (rootId, known == nil)
            }
            do {
                let data = try url.bookmarkData(
                    options: .minimalBookmark,
                    includingResourceValuesForKeys: nil,
                    relativeTo: nil
                )
                withLock { self.storeBookmarkLocked(data, rootId: rootId) }
                granted.append(path)
                let readable = FileManager.default.isReadableFile(atPath: path)
                IosDiagnostics.note("music folders: added one, readable=\(readable)")
            } catch {
                IosDiagnostics.note("music folders: iOS refused lasting access, \(IosDiagnostics.describe(error))")
                if isNew {
                    withLock { self.stopAccessLocked(rootId: rootId) }
                }
            }
        }
        return granted.isEmpty ? .failure(.accessDenied) : .success(granted)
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

    private func storeBookmarkLocked(_ data: Data, rootId: String) {
        var bookmarks = storedBookmarks()
        bookmarks[rootId] = data
        UserDefaults.standard.set(bookmarks, forKey: Self.bookmarksKey)
    }

    // MARK: - Lock helper

    private func withLock<T>(_ body: () -> T) -> T {
        lock.lock()
        defer { lock.unlock() }
        return body()
    }
}

/// The documents the app imports besides music.
enum IosDocumentKind: String {
    case image
    case playlist
    case history
    case peq

    var types: [UTType] {
        switch self {
        case .image:
            return [.jpeg, .png, .webP]
        case .playlist, .history, .peq:
            // iOS knows no type for some of these extensions (`.jsonl`) and greys such files
            // out, so every file stays selectable; the engine checks what it reads.
            return [.data]
        }
    }
}
