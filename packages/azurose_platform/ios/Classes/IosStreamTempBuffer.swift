import Foundation

/// Temporary on-disk contiguous prefix buffer for an iOS audio stream (`IosGooglevideoLoader`).
///
/// Storing the buffered audio track in `temporaryDirectory` avoids holding 5–15 MiB per track in
/// Jetsam-accounted RAM (important under LiveContainer) while giving `AVPlayer` instant random
/// access for seeking and zero-latency handoff to a preloaded next track.
final class IosStreamTempBuffer {
    static let defaultDirectoryName = "azurose-stream-buf"
    /// Streams larger than 64 MiB (e.g. multi-hour mixes) bypass disk caching and stream on demand.
    static let maxCachedStreamBytes: Int64 = 64 << 20
    /// First 256 KiB live in RAM so initial audio startup and quick skips avoid APFS flash I/O.
    static let ramHeadBytes: Int64 = 256 << 10

    private static let purgeStaleOnce: Void = {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent(defaultDirectoryName, isDirectory: true)
        try? FileManager.default.removeItem(at: dir)
    }()

    private let baseDirectory: URL
    private let maxBytes: Int64
    private var ramHead = Data()
    private var fileURL: URL?
    private var handle: FileHandle?
    private(set) var contiguousBytes: Int64 = 0
    private(set) var isClosed = false

    init(
        baseDirectory: URL? = nil,
        maxBytes: Int64 = IosStreamTempBuffer.maxCachedStreamBytes
    ) {
        if baseDirectory == nil {
            _ = Self.purgeStaleOnce
        }
        self.baseDirectory = baseDirectory
            ?? FileManager.default.temporaryDirectory.appendingPathComponent(
                Self.defaultDirectoryName,
                isDirectory: true
            )
        self.maxBytes = maxBytes
    }

    deinit {
        closeAndRemove()
    }

    /// Reads up to `maxChunkBytes` starting at `offset` if `offset` lies within the cached prefix.
    func readPrefix(offset: Int64, requestedEnd: Int64?, maxChunkBytes: Int64) -> Data? {
        guard !isClosed, offset >= 0, offset < contiguousBytes else {
            return nil
        }
        let endExclusive = Self.cachedReadEnd(
            offset: offset,
            requestedEnd: requestedEnd,
            contiguousBytes: contiguousBytes,
            maxChunkBytes: maxChunkBytes
        )
        let ramLen = Int64(ramHead.count)
        if offset < ramLen {
            let ramEnd = min(endExclusive, ramLen)
            guard ramEnd > offset else { return nil }
            return ramHead.subdata(in: Int(offset)..<Int(ramEnd))
        }
        guard let handle else { return nil }
        let fileOffset = offset - ramLen
        let count = Int(endExclusive - offset)
        guard fileOffset >= 0, count > 0 else { return nil }
        do {
            try handle.seek(toOffset: UInt64(fileOffset))
            return try handle.read(upToCount: count)
        } catch {
            return nil
        }
    }

    /// Appends bytes that touch or overlap the contiguous frontier. Returns `true` when the buffer
    /// has now reached `totalLength`.
    @discardableResult
    func append(offset: Int64, data: Data, totalLength: Int64) -> Bool {
        guard !isClosed, totalLength > 0, totalLength <= maxBytes else { return false }
        guard let sliceStart = Self.contiguousAppendSliceStart(
            chunkOffset: offset,
            chunkLength: Int64(data.count),
            contiguousBytes: contiguousBytes
        ) else {
            return contiguousBytes >= totalLength
        }
        let toWrite = sliceStart == 0
            ? data
            : data.subdata(in: (data.startIndex + Int(sliceStart))..<data.endIndex)
        guard !toWrite.isEmpty else { return contiguousBytes >= totalLength }

        var writeCursor = 0
        let ramSpace = Int(Self.ramHeadBytes) - ramHead.count
        if ramSpace > 0 {
            let take = min(ramSpace, toWrite.count)
            ramHead.append(toWrite.subdata(in: toWrite.startIndex..<(toWrite.startIndex + take)))
            contiguousBytes += Int64(take)
            writeCursor = take
        }
        if writeCursor < toWrite.count {
            let spill = writeCursor == 0
                ? toWrite
                : toWrite.subdata(in: (toWrite.startIndex + writeCursor)..<toWrite.endIndex)
            guard let handle = ensureHandle() else {
                closeAndRemove()
                return false
            }
            let fileOffset = contiguousBytes - Int64(ramHead.count)
            do {
                try handle.seek(toOffset: UInt64(fileOffset))
                try handle.write(contentsOf: spill)
                contiguousBytes += Int64(spill.count)
            } catch {
                closeAndRemove()
                return false
            }
        }
        return contiguousBytes >= totalLength
    }

    /// Closes the file handle and deletes the temporary file immediately.
    func closeAndRemove() {
        isClosed = true
        ramHead.removeAll(keepingCapacity: false)
        if let handle {
            try? handle.close()
            self.handle = nil
        }
        if let url = fileURL {
            try? FileManager.default.removeItem(at: url)
            self.fileURL = nil
        }
        contiguousBytes = 0
    }

    private func ensureHandle() -> FileHandle? {
        if let handle {
            return handle
        }
        do {
            try FileManager.default.createDirectory(
                at: baseDirectory,
                withIntermediateDirectories: true
            )
            let url = baseDirectory.appendingPathComponent("stream-\(UUID().uuidString).bin")
            guard FileManager.default.createFile(atPath: url.path, contents: nil) else {
                return nil
            }
            let opened = try FileHandle(forUpdating: url)
            fileURL = url
            handle = opened
            return opened
        } catch {
            return nil
        }
    }

    // MARK: - Pure range helpers (unit-tested)

    static func cachedReadEnd(
        offset: Int64,
        requestedEnd: Int64?,
        contiguousBytes: Int64,
        maxChunkBytes: Int64
    ) -> Int64 {
        var end = min(contiguousBytes, offset + maxChunkBytes)
        if let requestedEnd {
            end = min(end, requestedEnd)
        }
        return max(offset, end)
    }

    static func contiguousAppendSliceStart(
        chunkOffset: Int64,
        chunkLength: Int64,
        contiguousBytes: Int64
    ) -> Int64? {
        guard chunkLength > 0, chunkOffset <= contiguousBytes else { return nil }
        let chunkEnd = chunkOffset + chunkLength
        guard chunkEnd > contiguousBytes else { return nil }
        return contiguousBytes - chunkOffset
    }
}
