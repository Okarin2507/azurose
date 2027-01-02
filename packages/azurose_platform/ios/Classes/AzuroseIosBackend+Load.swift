import AVFoundation
import Dispatch
import Foundation
import os

extension AzuroseIosBackend {
    // MARK: - Load / stop / seek / gapless next

    func handleLoadLocked(item: MediaItemU, startMs: UInt64, autoplay: Bool) {
        guard !released else { return }
        // A new load supersedes any running fade, queued next and old completion callback.
        fadeGeneration &+= 1
        fadeActive = false
        fadeKey = nil
        fadeIncoming = nil
        fadeDurationS = 0
        fadeStartUptime = 0
        loadEpoch &+= 1
        if !Self.isStreamSource(item.source) {
            streamPlayer.stop()
        }
        activePcmPump?.stop()
        activePcmPump = nil
        if engine.isRunning {
            engine.stop()
        }
        primaryNode.stop()
        spareNode.stop()
        primaryNode.volume = 0
        spareNode.volume = 0
        activeUsesSpare = false
        activeEntry = nil
        dropScheduledNextLocked()
        nextItem = nil
        activeFileFormat = nil
        setLocalPlayingLocked(false)
        currentItem = nil
        currentGainDb = nil
        currentFormat = nil
        currentDurationS = 0
        currentBasePositionS = 0
        activeNodeSampleOrigin = 0
        activeSegmentStartS = 0
        activeScheduledFrameCount = 0
        interruptionPaused = false
        interruptionWasPlaying = false
        lastPolledPositionS = -1
        lastEmittedDurationS = -1
        withLock { self.lockedFadeAbort = false }

        // 1. HTTPS network streams (YouTube Music audio / music video)
        switch item.source {
        case .stream(let urlStr):
            loadStreamLocked(
                item: item,
                audioUrlString: urlStr,
                videoUrlString: nil,
                startMs: startMs,
                autoplay: autoplay
            )
            return
        case .streamWithVideo(let videoUrlStr, let audioUrlStr):
            loadStreamLocked(
                item: item,
                audioUrlString: audioUrlStr,
                videoUrlString: videoUrlStr,
                startMs: startMs,
                autoplay: autoplay
            )
            return
        case .localFile(_), .uri(_):
            break
        }

        // 2. Local formats decoded via Rust PCM (DSF, DFF, Ogg Vorbis, Opus)
        if let localURL = resolvedLocalURL(for: item),
           Self.rustPcmExtensions.contains(localURL.pathExtension.lowercased())
        {
            loadRustPcmLocked(item: item, url: localURL, startMs: startMs, autoplay: autoplay)
            return
        }

        // 3. Native CoreAudio formats (FLAC, ALAC, AAC/M4A, MP3, WAV, AIFF)
        let url: URL
        let file: AVAudioFile
        switch openAudioFile(for: item) {
        case .ok(let openedURL, let openedFile):
            url = openedURL
            file = openedFile
        case .failure(let reason):
            iosBackendLog.error("load failed for \(item.key, privacy: .public): \(reason, privacy: .public)")
            failLoadLocked(item: item, reason: reason, kind: "playback")
            return
        }
        let processingFormat = file.processingFormat
        let durationS = Double(file.length) / processingFormat.sampleRate
        let formatInfo = makeFormatInfo(url: url, format: processingFormat)
        let gainDb = replayGainDb(for: item, chain: lockedDspChainValue())

        session.prepareForPlayback(sampleRate: processingFormat.sampleRate)
        rebuildGraphConnectionsLocked(
            activeFormat: processingFormat,
            spareTargetFormat: nil,
            force: true
        )
        guard ensureEngineStartedLocked() else {
            failLoadLocked(item: item, reason: "Audio output failed to start", kind: "output")
            return
        }

        let epoch = loadEpoch
        let entryId = allocateEntryId()
        let startS = Double(startMs) / 1000.0
        let startFrame = framePosition(
            forSeconds: startS,
            sampleRate: processingFormat.sampleRate,
            length: file.length
        )
        let remaining = file.length - startFrame
        guard remaining > 0 else {
            failLoadLocked(item: item, reason: "Could not schedule audio file", kind: "playback")
            return
        }
        let frameCount = AVAudioFrameCount(min(remaining, AVAudioFramePosition(UInt32.max)))
        let node = activeNode
        if startFrame > 0 {
            node.scheduleSegment(
                file,
                startingFrame: startFrame,
                frameCount: frameCount,
                at: nil,
                completionCallbackType: .dataPlayedBack
            ) { [weak self] _ in
                self?.entryCompleted(epoch: epoch, entryId: entryId)
            }
        } else {
            node.scheduleFile(
                file,
                at: nil,
                completionCallbackType: .dataPlayedBack
            ) { [weak self] _ in
                self?.entryCompleted(epoch: epoch, entryId: entryId)
            }
        }
        let entry = PlaybackEntry(
            id: entryId,
            epoch: epoch,
            item: item,
            gainDb: gainDb,
            format: formatInfo,
            durationS: durationS,
            url: url,
            file: file,
            fileFormat: processingFormat
        )
        let actualStartS = min(
            max(Double(startFrame) / processingFormat.sampleRate, 0),
            max(0, durationS)
        )
        activeEntry = entry
        activeFileFormat = processingFormat
        currentItem = item
        currentGainDb = gainDb
        currentFormat = formatInfo
        currentDurationS = durationS
        activeNodeSampleOrigin = 0
        activeSegmentStartS = actualStartS
        activeScheduledFrameCount = remaining
        currentBasePositionS = actualStartS
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(autoplay)
        withLock {
            self.lockedKey = item.key
            self.lockedIsStream = Self.isStreamSource(item.source)
            self.lockedFormat = formatInfo
            self.lockedGainDb = gainDb
        }
        applyActiveNodeVolumeLocked()
        if autoplay {
            node.play()
        }
        lastPolledPositionS = -1
        if durationS > 0 {
            lastEmittedDurationS = durationS
            emit(makeEvent(kind: "duration", durationS: durationS))
        }
        emit(makeEvent(kind: "file_loaded"))
        emit(makeEvent(kind: "stream_info", streamInfo: currentStreamInfo()))
        iosBackendLog.info("loaded \(item.key, privacy: .public) \(formatInfo.format, privacy: .public) \(formatInfo.rate)Hz \(formatInfo.channels)ch duration=\(durationS) startMs=\(startMs) autoplay=\(autoplay)")
    }

    func resolvedLocalURL(for item: MediaItemU) -> URL? {
        switch item.source {
        case .localFile(let path):
            return path.isEmpty ? nil : URL(fileURLWithPath: path)
        case .uri(let uri):
            if let parsed = URL(string: uri), parsed.isFileURL { return parsed }
            return uri.hasPrefix("/") ? URL(fileURLWithPath: uri) : nil
        case .stream(_), .streamWithVideo(_, _):
            return nil
        }
    }

    static func streamAudioURL(for item: MediaItemU) -> URL? {
        switch item.source {
        case .stream(let urlStr), .streamWithVideo(_, let urlStr):
            guard let url = URL(string: urlStr), url.scheme?.lowercased() == "https" else {
                return nil
            }
            return url
        case .localFile(_), .uri(_):
            return nil
        }
    }

    func loadStreamLocked(
        item: MediaItemU,
        audioUrlString: String,
        videoUrlString: String?,
        startMs: UInt64,
        autoplay: Bool
    ) {
        guard let audioURL = URL(string: audioUrlString),
              audioURL.scheme?.lowercased() == "https"
        else {
            streamPlayer.stop()
            failLoadLocked(item: item, reason: "Invalid stream URL", kind: "network")
            return
        }
        let videoURL: URL?
        if let vStr = videoUrlString, let parsed = URL(string: vStr),
           parsed.scheme?.lowercased() == "https"
        {
            videoURL = parsed
        } else {
            videoURL = nil
        }
        let epoch = loadEpoch
        let gainDb = replayGainDb(for: item, chain: lockedDspChainValue())
        // `session.prepareForPlayback(sampleRate:)` already configures the category and activates.
        session.prepareForPlayback(sampleRate: 44_100)

        currentItem = item
        currentGainDb = gainDb
        currentFormat = AudioFormatInfoU(format: "AAC", rate: 44_100, channels: 2)
        currentDurationS = 0
        currentBasePositionS = Double(startMs) / 1000.0
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(autoplay)
        withLock {
            self.lockedKey = item.key
            self.lockedIsStream = true
            self.lockedFormat = self.currentFormat
            self.lockedGainDb = gainDb
        }
        let vol = scaledVolume(
            linear: lockedVolumeValue(),
            gainDb: gainDb,
            muted: lockedMutedValue()
        )
        streamPlayer.setPeqChain(lockedDspChainValue()?.peq)
        streamPlayer.load(
            epoch: epoch,
            audioURL: audioURL,
            videoURL: videoURL,
            startMs: startMs,
            autoplay: autoplay,
            videoEnabled: videoEnabled && videoTextureAttached,
            linearVolume: Float(vol)
        )
        if let existingNext = nextItem,
           existingNext.key != item.key,
           let nextURL = Self.streamAudioURL(for: existingNext)
        {
            streamPlayer.setNextStream(key: existingNext.key, audioURL: nextURL)
        }
        iosBackendLog.info("loading stream \(item.key, privacy: .public) video=\(videoURL != nil) startMs=\(startMs) autoplay=\(autoplay)")
    }

    func handleStreamLoadedLocked(epoch: UInt64, durationS: Double, format: AudioFormatInfoU) {
        guard !released, epoch == loadEpoch else { return }
        currentDurationS = durationS
        currentFormat = format
        withLock { self.lockedFormat = format }
        if durationS > 0 {
            lastEmittedDurationS = durationS
            emit(makeEvent(kind: "duration", durationS: durationS))
        }
        emit(makeEvent(kind: "file_loaded"))
        emit(makeEvent(kind: "stream_info", streamInfo: currentStreamInfo()))
    }

    func handleStreamAdvancedLocked(
        epoch: UInt64,
        key: String,
        durationS: Double,
        format: AudioFormatInfoU
    ) {
        guard !released, epoch == loadEpoch else { return }
        guard let promoted = nextItem, promoted.key == key else {
            finishActivePlaybackAtEndLocked()
            return
        }
        nextItem = nil
        let gainDb = replayGainDb(for: promoted, chain: lockedDspChainValue())
        currentItem = promoted
        currentGainDb = gainDb
        currentFormat = format
        currentDurationS = durationS
        currentBasePositionS = 0
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(true)
        withLock {
            self.lockedKey = promoted.key
            self.lockedIsStream = true
            self.lockedFormat = format
            self.lockedGainDb = gainDb
        }
        let vol = scaledVolume(
            linear: lockedVolumeValue(),
            gainDb: gainDb,
            muted: lockedMutedValue()
        )
        streamPlayer.setVolume(Float(vol))
        lastPolledPositionS = -1
        iosBackendLog.info("gapless stream advanced to \(promoted.key, privacy: .public)")
        emit(makeEvent(kind: "advanced", key: promoted.key))
        if durationS > 0 {
            lastEmittedDurationS = durationS
            emit(makeEvent(kind: "duration", durationS: durationS))
        }
    }

    func loadRustPcmLocked(item: MediaItemU, url: URL, startMs: UInt64, autoplay: Bool) {
        guard fileManager.fileExists(atPath: url.path) else {
            failLoadLocked(item: item, reason: "File not found: \(url.lastPathComponent)", kind: "playback")
            return
        }
        let pump: IosRustPcmPump
        do {
            pump = try IosRustPcmPump(path: url.path)
        } catch {
            failLoadLocked(
                item: item,
                reason: "Cannot open \(url.lastPathComponent): \(error.localizedDescription)",
                kind: "playback"
            )
            return
        }
        var actualStartS: Double = 0
        if startMs > 0 {
            let targetS = Double(startMs) / 1000.0
            actualStartS = (try? pump.seek(seconds: targetS)) ?? 0
        }
        let format = pump.format
        let formatInfo = pump.formatInfo
        let durationS = pump.durationS
        let gainDb = replayGainDb(for: item, chain: lockedDspChainValue())

        session.prepareForPlayback(sampleRate: format.sampleRate)
        rebuildGraphConnectionsLocked(activeFormat: format, spareTargetFormat: nil, force: true)
        guard ensureEngineStartedLocked() else {
            pump.stop()
            failLoadLocked(item: item, reason: "Audio output failed to start", kind: "output")
            return
        }

        activePcmPump = pump
        activeFileFormat = format
        currentItem = item
        currentGainDb = gainDb
        currentFormat = formatInfo
        currentDurationS = durationS
        activeNodeSampleOrigin = 0
        activeSegmentStartS = actualStartS
        activeScheduledFrameCount = 0
        currentBasePositionS = actualStartS
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(autoplay)
        withLock {
            self.lockedKey = item.key
            self.lockedIsStream = false
            self.lockedFormat = formatInfo
            self.lockedGainDb = gainDb
        }
        applyActiveNodeVolumeLocked()
        startPumpLocked(pump, on: activeNode)
        if autoplay {
            activeNode.play()
        }
        lastPolledPositionS = -1
        if durationS > 0 {
            lastEmittedDurationS = durationS
            emit(makeEvent(kind: "duration", durationS: durationS))
        }
        emit(makeEvent(kind: "file_loaded"))
        emit(makeEvent(kind: "stream_info", streamInfo: currentStreamInfo()))
        iosBackendLog.info("loaded rust-pcm \(item.key, privacy: .public) \(formatInfo.format, privacy: .public) \(formatInfo.rate)Hz \(formatInfo.channels)ch duration=\(durationS)")
    }

    func failLoadLocked(item: MediaItemU, reason: String, kind: String) {
        setLocalPlayingLocked(false)
        currentItem = nil
        currentGainDb = nil
        currentFormat = nil
        currentDurationS = 0
        activeNodeSampleOrigin = 0
        activeSegmentStartS = 0
        activeScheduledFrameCount = 0
        activeEntry = nil
        dropScheduledNextLocked()
        withLock {
            self.lockedKey = nil
            self.lockedFormat = nil
            self.lockedGainDb = nil
        }
        emit(makeEvent(kind: "error", key: item.key, reason: reason, errorKind: kind))
    }
}
