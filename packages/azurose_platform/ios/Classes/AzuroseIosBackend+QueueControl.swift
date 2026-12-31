import AVFoundation
import Dispatch
import Foundation
import os

extension AzuroseIosBackend {
    func handleSetNextLocked(_ item: MediaItemU?) {
        guard !released else { return }
        nextItem = item
        if let newItem = item, let nextStreamURL = Self.streamAudioURL(for: newItem) {
            if streamPlayer.isActive {
                streamPlayer.setNextStream(key: newItem.key, audioURL: nextStreamURL)
            }
        } else {
            streamPlayer.clearNextStream()
        }
        guard !fadeActive else {
            // Recorded only; the engine resyncs the slot after the fade ends or is cancelled.
            iosBackendLog.info("setNext recorded during crossfade")
            return
        }
        if let existing = scheduledNext {
            if let newItem = item, existing.payload.item.key == newItem.key {
                placeScheduledNextIfReadyLocked()
                return
            }
            dropScheduledNextLocked()
            if existing.onNode {
                // The old next track is already queued on the node; only a flush removes it.
                iosBackendLog.info("replacing gapless next: rescheduling active track")
                let position = accuratePlayerPositionLocked()
                _ = rescheduleActiveLocked(fromPositionS: position, resumePlaying: localPlaying)
                return
            }
        }
        scheduleGaplessNextLocked()
    }

    /// Opens `nextItem` and queues it behind the active track, right away or, while a Rust pump
    /// is still feeding the node, as soon as that pump has drained.
    func scheduleGaplessNextLocked() {
        guard !released, !fadeActive, scheduledNext == nil, let item = nextItem,
              activeEntry != nil || activePcmPump != nil
        else {
            return
        }
        let payload: TrackPayload
        switch openTrackLocked(item) {
        case .ok(let opened):
            payload = opened
        case .failure(let reason):
            iosBackendLog.info("gapless next \(item.key, privacy: .public) not scheduled: \(reason, privacy: .public)")
            return
        }
        guard formatsMatch(activeFileFormat, payload.fileFormat) else {
            iosBackendLog.info("gapless next \(item.key, privacy: .public) skipped: format differs from active track")
            return
        }
        scheduledNext = ScheduledNext(payload: payload)
        placeScheduledNextIfReadyLocked()
    }

    func placeScheduledNextIfReadyLocked() {
        guard !fadeActive, let next = scheduledNext, !next.onNode else { return }
        if let active = activePcmPump, !active.isDrained { return }
        putScheduledNextOnNodeLocked()
    }

    private func putScheduledNextOnNodeLocked() {
        guard let payload = scheduledNext?.payload else { return }
        scheduledNext?.onNode = true
        if let active = activePcmPump, let pump = payload.pump {
            // DSD only: keep the decimation filter running across the join.
            _ = pump.decoder.continueFrom(previous: active.decoder)
        }
        enqueueLocked(payload, on: activeNode)
        iosBackendLog.info("gapless next scheduled: \(payload.item.key, privacy: .public)")
    }

    /// Forgets the gapless next track. Audio already on the node stays there until a node stop.
    func dropScheduledNextLocked() {
        scheduledNext?.payload.pump?.stop()
        scheduledNext = nil
    }

    func promoteScheduledNextLocked() {
        guard let scheduled = scheduledNext else { return }
        if !scheduled.onNode {
            // The active track ran out before the hand-over; start late rather than never.
            putScheduledNextOnNodeLocked()
        }
        let next = scheduled.payload
        let now = Self.uptime()
        activeNodeSampleOrigin += activePcmPump?.scheduledFrameCount ?? activeScheduledFrameCount
        activePcmPump?.stop()
        switch next {
        case .file(let entry):
            activeEntry = entry
            activePcmPump = nil
            activeScheduledFrameCount = entry.file.length
        case .pcm(_, let pump, _):
            activeEntry = nil
            activePcmPump = pump
            activeScheduledFrameCount = 0
        }
        scheduledNext = nil
        nextItem = nil
        activeFileFormat = next.fileFormat
        currentItem = next.item
        currentGainDb = next.gainDb
        let previousFormat = currentFormat
        currentFormat = next.format
        currentDurationS = next.durationS
        activeSegmentStartS = 0
        currentBasePositionS = 0
        currentAnchorUptime = now
        setLocalPlayingLocked(true)
        withLock {
            self.lockedKey = next.item.key
            self.lockedIsStream = Self.isStreamSource(next.item.source)
            self.lockedFormat = next.format
            self.lockedGainDb = next.gainDb
        }
        applyActiveNodeVolumeLocked()
        lastPolledPositionS = -1
        iosBackendLog.info("gapless advanced to \(next.item.key, privacy: .public)")
        emit(makeEvent(kind: "advanced", key: next.item.key))
        if next.durationS > 0 {
            lastEmittedDurationS = next.durationS
            emit(makeEvent(kind: "duration", durationS: next.durationS))
        }
        if previousFormat != next.format {
            emit(makeEvent(kind: "stream_info", streamInfo: currentStreamInfo()))
        }
    }

    func handleSeekLocked(positionMs: UInt64) {
        guard !released, currentItem != nil else { return }
        let targetS = Double(positionMs) / 1000.0
        if streamPlayer.isActive {
            iosBackendLog.info("seek stream to \(targetS)s")
            streamPlayer.seek(seconds: targetS)
            currentBasePositionS = targetS
            currentAnchorUptime = Self.uptime()
            lastPolledPositionS = -1
            return
        }
        guard activeEntry != nil || activePcmPump != nil else { return }
        if fadeActive {
            cancelCrossfadeLocked(restoreVol: lockedVolumeValue(), muted: lockedMutedValue())
        }
        iosBackendLog.info("seek to \(targetS)s")
        let wasPlaying = localPlaying
        _ = rescheduleActiveLocked(fromPositionS: targetS, resumePlaying: wasPlaying)
        lastPolledPositionS = -1
    }

    @discardableResult
    func rescheduleActiveLocked(fromPositionS target: Double?, resumePlaying: Bool) -> Bool {
        if let pump = activePcmPump {
            return restartActivePumpLocked(
                pump,
                fromPositionS: target ?? accuratePlayerPositionLocked(),
                resumePlaying: resumePlaying
            )
        }
        guard !released, let active = activeEntry, let item = currentItem else { return false }
        let url: URL
        let file: AVAudioFile
        switch openAudioFile(for: item) {
        case .ok(let openedURL, let openedFile):
            url = openedURL
            file = openedFile
        case .failure(let reason):
            iosBackendLog.error("reschedule failed: \(reason, privacy: .public)")
            return false
        }
        let format = file.processingFormat
        guard formatsMatch(activeFileFormat, format) else {
            iosBackendLog.error("reschedule skipped: file format changed while playing")
            return false
        }
        let durationS = Double(file.length) / format.sampleRate
        let requested = target ?? accuratePlayerPositionLocked()
        let targetS: Double
        if durationS > 0 {
            targetS = min(max(requested, 0), durationS)
        } else {
            targetS = max(requested, 0)
        }
        loadEpoch &+= 1
        let epoch = loadEpoch
        let node = activeNode
        dropScheduledNextLocked()
        node.stop()
        let startFrame = framePosition(
            forSeconds: targetS,
            sampleRate: format.sampleRate,
            length: file.length
        )
        let remaining = file.length - startFrame
        guard remaining > 0 else { return false }
        let frameCount = AVAudioFrameCount(min(remaining, AVAudioFramePosition(UInt32.max)))
        let entryId = allocateEntryId()
        let entry = PlaybackEntry(
            id: entryId,
            epoch: epoch,
            item: item,
            gainDb: currentGainDb,
            format: active.format,
            durationS: durationS > 0 ? durationS : active.durationS,
            url: url,
            file: file,
            fileFormat: format
        )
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
        let actualStartS = entry.durationS > 0
            ? min(max(Double(startFrame) / format.sampleRate, 0), entry.durationS)
            : max(Double(startFrame) / format.sampleRate, 0)
        activeEntry = entry
        activeFileFormat = format
        currentDurationS = entry.durationS
        activeNodeSampleOrigin = 0
        activeSegmentStartS = actualStartS
        activeScheduledFrameCount = remaining
        currentBasePositionS = actualStartS
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(resumePlaying)
        applyActiveNodeVolumeLocked()
        if resumePlaying {
            guard ensureEngineStartedLocked() else {
                setLocalPlayingLocked(false)
                return false
            }
            node.play()
        }
        if nextItem != nil {
            scheduleGaplessNextLocked()
        }
        lastPolledPositionS = -1
        return true
    }

    /// `rescheduleActiveLocked` for a track that Rust decodes.
    private func restartActivePumpLocked(
        _ pump: IosRustPcmPump,
        fromPositionS target: Double,
        resumePlaying: Bool
    ) -> Bool {
        guard !released else { return false }
        loadEpoch &+= 1
        dropScheduledNextLocked()
        pump.stop()
        activeNode.stop()
        let landed = (try? pump.seek(seconds: target)) ?? target
        activeNodeSampleOrigin = 0
        activeSegmentStartS = landed
        activeScheduledFrameCount = 0
        currentBasePositionS = landed
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(resumePlaying)
        applyActiveNodeVolumeLocked()
        startPumpLocked(pump, on: activeNode)
        if resumePlaying {
            guard ensureEngineStartedLocked() else {
                setLocalPlayingLocked(false)
                return false
            }
            activeNode.play()
        }
        scheduleGaplessNextLocked()
        lastPolledPositionS = -1
        return true
    }

    func handleStopLocked() {
        fadeGeneration &+= 1
        fadeActive = false
        fadeKey = nil
        fadeIncoming = nil
        fadeDurationS = 0
        fadeStartUptime = 0
        loadEpoch &+= 1
        streamPlayer.stop()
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
        withLock {
            self.lockedFadeAbort = false
            self.lockedKey = nil
            self.lockedIsStream = false
            self.lockedFormat = nil
            self.lockedGainDb = nil
        }
        iosBackendLog.info("stopped")
    }

    func shutdownLocked() {
        fadeGeneration &+= 1
        fadeActive = false
        fadeKey = nil
        fadeIncoming = nil
        pollToken &+= 1
        loadEpoch &+= 1
        streamPlayer.stop()
        activePcmPump?.stop()
        activePcmPump = nil
        if engine.isRunning {
            engine.stop()
        }
        primaryNode.stop()
        spareNode.stop()
        activeEntry = nil
        dropScheduledNextLocked()
        nextItem = nil
        currentItem = nil
        setLocalPlayingLocked(false)
        activeNodeSampleOrigin = 0
        activeSegmentStartS = 0
        activeScheduledFrameCount = 0
        if let observer = configObserver {
            NotificationCenter.default.removeObserver(observer)
            configObserver = nil
        }
        session.deactivate()
        withLock {
            self.sink = nil
            self.started = false
            self.released = true
            self.lockedFadeAbort = false
        }
        iosBackendLog.info("backend shutdown")
    }
}
