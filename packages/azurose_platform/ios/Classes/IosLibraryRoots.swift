import Dispatch
import Foundation
import UIKit
import UniformTypeIdentifiers
import os

private let log = Logger(subsystem: "dev.okarin.azurose", category: "ios-library")

/// The iOS library roots (WP9.6, ADR 0002): the app's Files-visible `Documents/` folder plus
/// user folders chosen through `UIDocumentPickerViewController`.
///
/// iOS has no stable absolute paths across installs, so the library only stores
/// `root:<rootId>/<relPath>` IDs. This class owns the `rootId`s: every picked folder is
/// persisted as a **security-scoped bookmark** in `UserDefaults` under
/// `dev.okarin.azurose.ios.bookmarks`, keyed by its `rootId`. At startup (and whenever the
/// roots are read) each bookmark is resolved, `url.startAccessingSecurityScopedResource()` is
/// called and the engine is told where the root is in this run. The access stays active for the
/// process so the Rust folder walker and `AVAudioFile` can read the files; it ends when the user
/// removes the folder, or on teardown.
///
/// A `rootId` is the name of its folder, because it is what the user sees in the library
/// settings, and it lets playlists and backups from other devices match by folder name.
final class IosLibraryRoots: @unchecked Sendable {
    static let shared = IosLibraryRoots()

    /// `UserDefaults` key holding `[rootId: bookmarkData]`.
    static let bookmarksKey = "dev.okarin.azurose.ios.bookmarks"

    /// The `rootId` of the app's own `Documents/` folder, which needs no bookmark. Dart knows the
    /// same name (`iosDocumentsFolder`).
    static let documentsRootId = "documents"

    /// The library stores the root `rootId` as the folder `root:<rootId>`.
    private static let folderPrefix = "root:"

    /// Receives the picked paths, empty when the user cancelled.
    typealias PathsCompletion = (Result<[String], IosPickerError>) -> Void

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
    /// The `rootId`s whose bookmark did not open in this run.
    private var lostRoots: Set<String> = []
    /// The folder of the last export; the engine writes there after the picker returned.
    private var exportScope: ActiveScope?

    private init() {}

    // MARK: - Documents folder

    /// Tells the engine where `Documents/` is in this install. Call it before the engine starts.
    func openDocuments() {
        _ = engineOpenLibraryRoot(rootId: Self.documentsRootId, path: documentsURL().path)
    }

    /// The app's `Documents/` folder. iOS shows it in Files when the Runner's `Info.plist` sets
    /// `UIFileSharingEnabled` and `LSSupportsOpeningDocumentsInPlace`.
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
            self.restoreRoots(generation: generation)
            log.info("background restore completed")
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
    /// while the same root is already active), refreshes stale bookmarks, and returns the library
    /// folders the app can read now as `root:<rootId>`: `Documents/`, then every open root.
    func restoreAccessibleRoots() -> [String] {
        restoreRoots(generation: withLock { self.restoreGeneration })
        let picked = withLock { self.activeScopes.keys.sorted() }
        return ([Self.documentsRootId] + picked).map { Self.folderPrefix + $0 }
    }

    /// The `root:<rootId>` folders whose saved security-scoped bookmark failed to open in this
    /// run so the UI can warn the user and offer to reconnect them.
    func lostRootFolders() -> [String] {
        withLock { self.lostRoots.sorted().map { Self.folderPrefix + $0 } }
    }

    /// Lightweight signature of audio files inside the Files-visible `Documents/` folder so
    /// returning from the Files app can trigger a background rescan only when tracks were added,
    /// removed or modified. Runs off the main thread.
    func documentsAudioFingerprint() -> String {
        guard let root = Self.documentsDirectoryURL() else { return "" }
        let fm = FileManager.default
        let keys: [URLResourceKey] = [.isRegularFileKey, .fileSizeKey, .contentModificationDateKey]
        guard let enumerator = fm.enumerator(
            at: root,
            includingPropertiesForKeys: keys,
            options: [.skipsHiddenFiles]
        ) else { return "" }
        var entries: [String] = []
        let basePath = root.path
        for case let url as URL in enumerator {
            guard url.lastPathComponent != IosDiagnostics.fileName else { continue }
            guard let values = try? url.resourceValues(forKeys: Set(keys)),
                  values.isRegularFile == true
            else { continue }
            let ext = url.pathExtension.lowercased()
            guard ext == "aif" || IosMusicImport.scannedExtensions.contains(ext) else { continue }
            let rel = url.path.hasPrefix(basePath)
                ? String(url.path.dropFirst(basePath.count))
                : url.lastPathComponent
            let size = values.fileSize ?? 0
            let mtime = Int64(values.contentModificationDate?.timeIntervalSince1970 ?? 0)
            entries.append("\(rel)|\(size)|\(mtime)")
        }
        entries.sort()
        return entries.joined(separator: "\n")
    }

    /// Resolving can block for minutes while a provider is offline, so it happens without the
    /// lock: a folder the user picks meanwhile must not wait for it.
    private func restoreRoots(generation: UInt64) {
        for (storedId, data) in withLock({ self.storedBookmarks() }) {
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
                withLock { _ = self.lostRoots.insert(storedId) }
                continue
            }
            let name = Self.displayName(of: url)
            let opened: String? = withLock {
                // The user may have removed or replaced the folder while iOS looked for it.
                guard self.restoreGeneration == generation, self.storedBookmarks()[storedId] == data
                else { return nil }
                let rootId = self.settledIdLocked(storedId, name: name)
                // Access starts BEFORE a stale bookmark is refreshed, or iOS refuses to
                // create the replacement.
                self.startAccessLocked(rootId: rootId, url: url)
                return rootId
            }
            guard let rootId = opened else { continue }
            if stale,
               let refreshed = try? url.bookmarkData(
                   options: .minimalBookmark,
                   includingResourceValuesForKeys: nil,
                   relativeTo: nil
               ) {
                withLock {
                    if self.activeScopes[rootId] != nil {
                        self.updateBookmarksLocked { $0[rootId] = refreshed }
                    }
                }
                log.info("refreshed a stale bookmark")
            }
        }
    }

    /// Balances every active security-scoped access (plugin detach / teardown).
    func stopAccess() {
        withLock {
            restoreGeneration &+= 1
            for rootId in Array(activeScopes.keys) {
                stopAccessLocked(rootId: rootId)
            }
            replaceExportScopeLocked(with: nil)
            initialRestoreScheduled = false
        }
    }

    // MARK: - Folder and file pickers

    /// Lets the user pick a music folder and keeps access to it across launches. `completion`
    /// receives library folders (`root:<rootId>`), not paths.
    ///
    /// Uses single selection: `allowsMultipleSelection = true` with `[.folder]` hides or breaks
    /// the Open button on several iOS releases. Users can run the picker again for another folder.
    func pickFolders(from presenter: UIViewController, completion: @escaping PathsCompletion) {
        pick(
            IosDocumentPicker.Request(
                label: "music folders",
                types: [.folder],
                asCopy: false,
                multiple: false
            ),
            from: presenter,
            completion: completion,
            work: registerPickedFolders
        )
    }

    /// Lets the user pick audio files and copies them into the Files-visible `Documents/` folder;
    /// `completion` receives their new paths.
    ///
    /// Includes `.data` so formats without a built-in iOS UTType (`.ogg`, `.opus`, `.wma`,
    /// `.dsf`, `.dff`, or `.flac` from providers that report a generic type) stay selectable;
    /// `IosMusicImport` filters to the extensions the library scans. Uses `asCopy: false` so the
    /// sheet dismisses right away and `IosMusicImport` copies with security-scoped access off the
    /// main thread instead of stalling inside DocumentsUI.
    func pickFiles(from presenter: UIViewController, completion: @escaping PathsCompletion) {
        pick(
            IosDocumentPicker.Request(
                label: "music files",
                types: [.audio, .data],
                asCopy: false,
                multiple: true
            ),
            from: presenter,
            completion: completion,
            work: { IosMusicImport.run($0, into: self.documentsURL(), label: "music files") }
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
            target = folder.appendingPathComponent(IosMusicImport.numbered(fileName, number))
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

    // MARK: - Files shared from other apps

    /// Copies files another app shared with Azurose into `Documents/`, off the main thread. The
    /// completion runs on the main thread.
    func importSharedFiles(_ urls: [URL], completion: @escaping PathsCompletion) {
        importQueue.async {
            let result = IosMusicImport.run(urls, into: self.documentsURL(), label: "shared files")
            DispatchQueue.main.async {
                completion(result)
            }
        }
    }

    // MARK: - Roots

    /// The folder's name as the Files app shows it, fit to be a `rootId`.
    private static func displayName(of url: URL, scopedAlready: Bool = false) -> String {
        let scoped = scopedAlready ? false : url.startAccessingSecurityScopedResource()
        defer {
            if scoped { url.stopAccessingSecurityScopedResource() }
        }
        let shown = (try? url.resourceValues(forKeys: [.localizedNameKey]))?.localizedName
        return (shown ?? url.lastPathComponent)
            .precomposedStringWithCanonicalMapping
            .replacingOccurrences(of: "/", with: "-")
            .replacingOccurrences(of: "\\", with: "-")
    }

    private static func isReadableDirectory(_ url: URL) -> Bool {
        if FileManager.default.isReadableFile(atPath: url.path) {
            return true
        }
        return (try? FileManager.default.contentsOfDirectory(atPath: url.path)) != nil
    }

    /// Starts access to every picked folder and saves its bookmark. A folder that is a root
    /// already is returned as it is.
    private func registerPickedFolders(_ urls: [URL]) -> Result<[String], IosPickerError> {
        var granted: [String] = []
        for url in urls {
            // Start the security scope once and keep it held; stopping it between reading the
            // display name and saving the bookmark can drop access on some providers.
            let scoped = url.startAccessingSecurityScopedResource()
            let name = Self.displayName(of: url, scopedAlready: true)
            let (rootId, isNew): (String, Bool) = withLock {
                if let known = self.openRootLocked(at: url) { return (known, false) }
                let rootId = self.newRootIdLocked(name: name)
                // Hold the security scope for the process before any scan/read touches the
                // folder; `restoreAccessibleRoots` keeps it alive across launches.
                self.startAccessLocked(rootId: rootId, url: url, alreadyScoped: scoped)
                return (rootId, true)
            }
            let folder = Self.folderPrefix + rootId
            if !isNew {
                if scoped { url.stopAccessingSecurityScopedResource() }
                if !granted.contains(folder) { granted.append(folder) }
                continue
            }
            let readable = Self.isReadableDirectory(url)
            do {
                let data = try Self.makeBookmark(for: url)
                withLock { self.updateBookmarksLocked { $0[rootId] = data } }
                granted.append(folder)
                IosDiagnostics.note("music folders: added one, scoped=\(scoped) readable=\(readable) bookmark=ok")
            } catch {
                if readable {
                    // The folder is readable in this run even though iOS refused a lasting
                    // bookmark (common with some providers or sideloaded profiles): let the user
                    // scan and play it now rather than blocking import completely.
                    granted.append(folder)
                    IosDiagnostics.note(
                        "music folders: lasting bookmark refused (\(IosDiagnostics.describe(error))), "
                            + "scoped=\(scoped) readable=true, kept access for this session only"
                    )
                } else {
                    IosDiagnostics.note(
                        "music folders: iOS refused access, scoped=\(scoped) readable=false, "
                            + "\(IosDiagnostics.describe(error))"
                    )
                    withLock { self.stopAccessLocked(rootId: rootId) }
                }
            }
        }
        return granted.isEmpty ? .failure(.accessDenied) : .success(granted)
    }

    private static func makeBookmark(for url: URL) throws -> Data {
        do {
            return try url.bookmarkData(
                options: .minimalBookmark,
                includingResourceValuesForKeys: nil,
                relativeTo: nil
            )
        } catch {
            return try url.bookmarkData(
                options: [],
                includingResourceValuesForKeys: nil,
                relativeTo: nil
            )
        }
    }

    /// Gives up a folder the user removed from the library: its access and its bookmark. The
    /// app's own `Documents/` folder always stays.
    func forgetFolder(_ folder: String) {
        guard folder.hasPrefix(Self.folderPrefix) else { return }
        let rootId = String(folder.dropFirst(Self.folderPrefix.count))
        guard rootId != Self.documentsRootId else { return }
        withLock {
            stopAccessLocked(rootId: rootId)
            lostRoots.remove(rootId)
            updateBookmarksLocked { $0[rootId] = nil }
        }
    }

    /// The root that is this very folder, if there is one.
    private func openRootLocked(at url: URL) -> String? {
        // Also makes `/var` and `/private/var` equal.
        let path = url.resolvingSymlinksInPath().path
        if path == documentsURL().resolvingSymlinksInPath().path { return Self.documentsRootId }
        return activeScopes.first { $0.value.url.resolvingSymlinksInPath().path == path }?.key
    }

    /// The ID of a new root: the name of its folder, numbered while another root has it. A root
    /// whose bookmark did not open gives its ID up, so picking such a folder again keeps its
    /// tracks in favourites and playlists.
    private func newRootIdLocked(name: String) -> String {
        let taken = Set(storedBookmarks().keys).subtracting(lostRoots)
            .union(activeScopes.keys).union([Self.documentsRootId])
        var rootId = name
        var number = 2
        while taken.contains(rootId) {
            rootId = "\(name) \(number)"
            number += 1
        }
        return rootId
    }

    /// The ID a stored bookmark goes by. It never changes, except that builds before ADR 0002
    /// stored random keys: no track refers to those, so they get a readable ID.
    private func settledIdLocked(_ storedId: String, name: String) -> String {
        guard storedId.range(of: "^r[0-9a-f]{32}$", options: .regularExpression) != nil else {
            return storedId
        }
        let rootId = newRootIdLocked(name: name)
        updateBookmarksLocked { $0[rootId] = $0.removeValue(forKey: storedId) }
        return rootId
    }

    private func stopAccessLocked(rootId: String) {
        guard let existing = activeScopes.removeValue(forKey: rootId) else { return }
        engineCloseLibraryRoot(rootId: rootId)
        if existing.scoped {
            existing.url.stopAccessingSecurityScopedResource()
        }
    }

    private func startAccessLocked(rootId: String, url: URL, alreadyScoped: Bool? = nil) {
        if let existing = activeScopes[rootId] {
            if existing.url.standardizedFileURL.path == url.standardizedFileURL.path {
                if alreadyScoped == true {
                    url.stopAccessingSecurityScopedResource()
                }
                return // already holding this scope for the process
            }
            stopAccessLocked(rootId: rootId)
        }
        let scoped = alreadyScoped ?? url.startAccessingSecurityScopedResource()
        if !scoped {
            // URLs inside the app container (often the provider's own file) can be readable
            // without a scope; remember not to call stop for access we never started.
            log.info("root \(rootId) accessible without explicit security scope")
        }
        activeScopes[rootId] = ActiveScope(url: url, scoped: scoped)
        lostRoots.remove(rootId)
        _ = engineOpenLibraryRoot(rootId: rootId, path: url.path)
    }

    // MARK: - Bookmark storage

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

    private func updateBookmarksLocked(_ change: (inout [String: Data]) -> Void) {
        var bookmarks = storedBookmarks()
        change(&bookmarks)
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
