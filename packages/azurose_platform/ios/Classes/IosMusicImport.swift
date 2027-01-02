import Foundation

/// Copies music files into the app's `Documents/` folder, where the library scans them.
enum IosMusicImport {
    /// The files the library scans and the iOS backend can play (`AUDIO_EXTENSIONS` in
    /// `azurose-core`, minus `wma` which neither CoreAudio nor the Rust PCM decoder plays). A copy
    /// of anything else would sit in `Documents/` without ever playing in the app.
    static let scannedExtensions: Set<String> = [
        "flac", "mp3", "wav", "aac", "ogg", "m4a", "aiff", "alac", "opus", "dsf", "dff",
    ]

    /// Stores `urls` in `documents` and returns their new paths. A file that is already there with
    /// the same content is reused; a different file under the same name gets a numbered name.
    static func run(
        _ urls: [URL],
        into documents: URL,
        label: String
    ) -> Result<[String], IosPickerError> {
        var imported: [String] = []
        var unsupported = 0
        for url in urls {
            guard let name = libraryName(for: url) else {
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
                IosDiagnostics.note(
                    "\(label): one copy failed (scoped=\(scoped)), \(IosDiagnostics.describe(error))"
                )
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

    private static func store(_ url: URL, as name: String, in folder: URL) throws -> URL {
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
        let srcAttrs = try? fileManager.attributesOfItem(atPath: url.path)
        let srcSize = (srcAttrs?[.type] as? FileAttributeType) == .typeRegular
            ? (srcAttrs?[.size] as? NSNumber)?.int64Value
            : nil
        var target = folder.appendingPathComponent(name)
        var number = 2
        while fileManager.fileExists(atPath: target.path) {
            let dstAttrs = try? fileManager.attributesOfItem(atPath: target.path)
            let dstSize = (dstAttrs?[.type] as? FileAttributeType) == .typeRegular
                ? (dstAttrs?[.size] as? NSNumber)?.int64Value
                : nil
            let sizesCanMatch: Bool
            if let s = srcSize, let d = dstSize, s > 0, d > 0 {
                sizesCanMatch = s == d
            } else {
                sizesCanMatch = true
            }
            if sizesCanMatch && fileManager.contentsEqual(atPath: url.path, andPath: target.path) {
                if isCopy { try? fileManager.removeItem(at: url) }
                return target
            }
            target = folder.appendingPathComponent(numbered(name, number))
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
    private static func copy(_ url: URL, to target: URL) throws {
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
            // Some file providers refuse coordinated reads on sideloaded builds even when direct
            // access works under the security scope.
            if coordinationError != nil {
                do {
                    try FileManager.default.copyItem(at: url, to: target)
                    return
                } catch {
                    try? FileManager.default.removeItem(at: target)
                }
            }
            throw error
        }
    }

    /// `song.flac` with number 2 is `song 2.flac`.
    static func numbered(_ fileName: String, _ number: Int) -> String {
        let url = URL(fileURLWithPath: fileName)
        let stem = url.deletingPathExtension().lastPathComponent
        let ext = url.pathExtension
        return ext.isEmpty ? "\(stem) \(number)" : "\(stem) \(number).\(ext)"
    }
}
