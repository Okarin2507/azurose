import AVFoundation
import Dispatch
import Foundation
import os

extension AzuroseIosBackend {
    // MARK: - Session events

    func requestEngineCommand(_ command: EngineCommandU) {
        commandQueue.async {
            do {
                try engineSend(command: command)
            } catch {
                iosBackendLog.error("engineSend(\(String(describing: command), privacy: .public)) failed: \(String(describing: error), privacy: .public)")
            }
        }
    }

    func handleInterruptionBeganLocked() {
        guard !released else { return }
        if localPlaying {
            interruptionPaused = true
            interruptionWasPlaying = true
            iosBackendLog.info("interruption began while playing; pausing locally")
            applyPausedLocked(true)
        } else {
            interruptionPaused = false
            interruptionWasPlaying = false
            iosBackendLog.info("interruption began while not playing")
        }
    }

    func handleInterruptionEndedLocked(shouldResume: Bool) {
        guard !released else { return }
        session.activate()
        let resume = shouldResume
            && interruptionPaused
            && interruptionWasPlaying
            && !localPlaying
            && currentItem != nil
        interruptionPaused = false
        interruptionWasPlaying = false
        if resume {
            iosBackendLog.info("interruption ended with shouldResume; asking the engine to resume")
            requestEngineCommand(.togglePlayPause)
        } else {
            iosBackendLog.info("interruption ended; staying paused (shouldResume=\(shouldResume))")
        }
    }

    func handleRouteChangedLocked(_ reason: AVAudioSession.RouteChangeReason) {
        guard !released else { return }
        if reason == .oldDeviceUnavailable {
            iosBackendLog.info("output route removed (oldDeviceUnavailable); pausing playback")
            interruptionPaused = false
            interruptionWasPlaying = false
            applyPausedLocked(true)
        }
        refreshSessionInfoLocked(force: true)
    }

    func refreshSessionInfoLocked(force: Bool) {
        guard !released else { return }
        let snapshot = session.outputSnapshot()
        let changed = force
            || lastRouteName != snapshot.routeName
            || abs(lastSessionSampleRate - snapshot.sampleRate) > 0.01
            || lastSessionChannels != snapshot.channels
        guard changed else { return }
        lastRouteName = snapshot.routeName
        lastSessionSampleRate = snapshot.sampleRate
        lastSessionChannels = snapshot.channels
        iosBackendLog.info("output refresh: route=\(snapshot.routeName, privacy: .public) rate=\(snapshot.sampleRate) channels=\(snapshot.channels)")
        emit(makeEvent(kind: "devices_changed", devices: outputs()))
        emit(makeEvent(kind: "status", status: currentOutputStatus()))
        if currentItem != nil {
            emit(makeEvent(kind: "stream_info", streamInfo: currentStreamInfo()))
        }
    }

    func handleMediaServicesResetLocked() {
        guard !released else { return }
        iosBackendLog.error("handling AVAudioSession mediaServicesWereReset; recreating AVAudioEngine graph")
        let savedPosition = accuratePlayerPositionLocked()
        let savedPlaying = localPlaying
        if fadeActive {
            abandonFadeLocked("media services were reset")
        }
        // Snapshot position before tearing down the orphaned engine/nodes so
        // handleConfigurationChangeLocked restores from the right offset.
        currentBasePositionS = savedPosition
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(savedPlaying)
        recreateGraphLocked()
        if let fileRate = activeFileFormat?.sampleRate, fileRate > 0, currentItem != nil {
            session.prepareForPlayback(sampleRate: fileRate)
        } else {
            session.configureCategory()
        }
        if currentItem != nil, (activeEntry != nil || activePcmPump != nil) {
            handleConfigurationChangeLocked(forceRebuild: true)
        } else {
            refreshSessionInfoLocked(force: true)
        }
    }

    func handleConfigurationChangeLocked(forceRebuild: Bool = false) {
        guard !released else { return }
        guard let item = currentItem, (activeEntry != nil || activePcmPump != nil) else { return }
        let hardware = hardwareFormatLocked()
        let formatUnchanged = graphHardwareSampleRate > 0
            && abs(hardware.sampleRate - graphHardwareSampleRate) < 0.5
            && hardware.channelCount == graphHardwareChannels
        if !forceRebuild && engine.isRunning && formatUnchanged {
            iosBackendLog.info("AVAudioEngine configuration change ignored (engine running, hardware format unchanged at \(hardware.sampleRate)Hz \(hardware.channelCount)ch)")
            refreshSessionInfoLocked(force: false)
            return
        }
        iosBackendLog.info("AVAudioEngine configuration change (force=\(forceRebuild)); rebuilding graph for \(hardware.sampleRate)Hz \(hardware.channelCount)ch")
        let position = accuratePlayerPositionLocked()
        let wasPlaying = localPlaying
        if fadeActive {
            abandonFadeLocked("audio output configuration changed")
        }
        if engine.isRunning {
            engine.stop()
        }
        if let pump = activePcmPump {
            pump.stop()
            primaryNode.stop()
            spareNode.stop()
            loadEpoch &+= 1
            let epoch = loadEpoch
            let format = pump.format
            rebuildGraphConnectionsLocked(activeFormat: format, spareTargetFormat: nil, force: true)
            let actualStartS = (try? pump.seek(seconds: position)) ?? position
            activeFileFormat = format
            activeNodeSampleOrigin = 0
            activeSegmentStartS = actualStartS
            activeScheduledFrameCount = 0
            currentBasePositionS = actualStartS
            currentAnchorUptime = Self.uptime()
            setLocalPlayingLocked(wasPlaying)
            applyActiveNodeVolumeLocked()
            pump.start(on: activeNode) { [weak self] in
                self?.audioQueue.async { [weak self] in
                    guard let self = self, !self.released, self.loadEpoch == epoch else { return }
                    self.finishActivePlaybackAtEndLocked()
                }
            }
            if wasPlaying {
                guard ensureEngineStartedLocked() else {
                    emit(makeEvent(
                        kind: "error",
                        key: item.key,
                        reason: "Audio output failed to restart after a configuration change",
                        errorKind: "output"
                    ))
                    setLocalPlayingLocked(false)
                    return
                }
                activeNode.play()
            }
            lastPolledPositionS = -1
            emit(makeEvent(kind: "stream_info", streamInfo: currentStreamInfo()))
            emit(makeEvent(kind: "status", status: currentOutputStatus()))
            iosBackendLog.info("rust-pcm graph rebuilt after configuration change at \(actualStartS)s playing=\(wasPlaying)")
            return
        }
        primaryNode.stop()
        spareNode.stop()
        loadEpoch &+= 1
        let epoch = loadEpoch
        let savedNext = nextItem
        activeEntry = nil
        scheduledNextEntry = nil
        withLock { self.lockedFadeAbort = false }

        let reopenURL: URL
        let reopenFile: AVAudioFile
        switch openAudioFile(for: item) {
        case .ok(let openedURL, let openedFile):
            reopenURL = openedURL
            reopenFile = openedFile
        case .failure(let reason):
            iosBackendLog.error("configuration change: could not reopen current track: \(reason, privacy: .public)")
            emit(makeEvent(
                kind: "error",
                key: item.key,
                reason: "Audio output changed and the current track could not be reloaded: \(reason)",
                errorKind: "output"
            ))
            setLocalPlayingLocked(false)
            return
        }
        let format = reopenFile.processingFormat
        let durationS = Double(reopenFile.length) / format.sampleRate
        let formatInfo = makeFormatInfo(url: reopenURL, format: format)
        let gainDb = replayGainDb(for: item, chain: lockedDspChainValue())
        rebuildGraphConnectionsLocked(
            activeFormat: format,
            spareTargetFormat: nil,
            force: true
        )
        let startS = min(max(position, 0), max(0, durationS))
        let entryId = allocateEntryId()
        let entry = PlaybackEntry(
            id: entryId,
            epoch: epoch,
            item: item,
            gainDb: gainDb,
            format: formatInfo,
            durationS: durationS,
            url: reopenURL,
            file: reopenFile,
            fileFormat: format
        )
        let node = activeNode
        let startFrame = framePosition(
            forSeconds: startS,
            sampleRate: format.sampleRate,
            length: reopenFile.length
        )
        let remaining = reopenFile.length - startFrame
        guard remaining > 0 else {
            setLocalPlayingLocked(false)
            return
        }
        let frameCount = AVAudioFrameCount(min(remaining, AVAudioFramePosition(UInt32.max)))
        if startFrame > 0 {
            node.scheduleSegment(
                reopenFile,
                startingFrame: startFrame,
                frameCount: frameCount,
                at: nil,
                completionCallbackType: .dataPlayedBack
            ) { [weak self] _ in
                self?.entryCompleted(epoch: epoch, entryId: entryId)
            }
        } else {
            node.scheduleFile(
                reopenFile,
                at: nil,
                completionCallbackType: .dataPlayedBack
            ) { [weak self] _ in
                self?.entryCompleted(epoch: epoch, entryId: entryId)
            }
        }
        let actualStartS = min(
            max(Double(startFrame) / format.sampleRate, 0),
            max(0, durationS)
        )
        activeEntry = entry
        activeFileFormat = format
        currentGainDb = gainDb
        currentFormat = formatInfo
        currentDurationS = durationS
        activeNodeSampleOrigin = 0
        activeSegmentStartS = actualStartS
        activeScheduledFrameCount = remaining
        currentBasePositionS = actualStartS
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(wasPlaying)
        nextItem = savedNext
        withLock {
            self.lockedFormat = formatInfo
            self.lockedGainDb = gainDb
        }
        applyActiveNodeVolumeLocked()
        if wasPlaying {
            guard ensureEngineStartedLocked() else {
                emit(makeEvent(
                    kind: "error",
                    key: item.key,
                    reason: "Audio output failed to restart after a configuration change",
                    errorKind: "output"
                ))
                setLocalPlayingLocked(false)
                return
            }
            node.play()
        }
        if savedNext != nil {
            scheduleGaplessNextLocked()
        }
        lastPolledPositionS = -1
        emit(makeEvent(kind: "stream_info", streamInfo: currentStreamInfo()))
        emit(makeEvent(kind: "status", status: currentOutputStatus()))
        iosBackendLog.info("graph rebuilt after configuration change at \(actualStartS)s playing=\(wasPlaying)")
    }

    // MARK: - Polling

    func schedulePollLocked() {
        pollToken &+= 1
        let token = pollToken
        let state: (started: Bool, released: Bool, interval: UInt64) = withLock {
            (self.started, self.released, self.lockedPollIntervalMs)
        }
        guard state.started, !state.released, state.interval > 0, localPlaying else { return }
        let delay = Double(min(state.interval, 5_000)) / 1000.0
        audioQueue.asyncAfter(deadline: .now() + delay) { [weak self] in
            guard let self = self, self.pollToken == token, self.localPlaying else { return }
            self.pollLocked()
            self.schedulePollLocked()
        }
    }

    func pollLocked() {
        guard !released else { return }
        guard currentItem != nil else { return }
        if streamPlayer.isActive {
            if let dur = streamPlayer.currentDurationSeconds(), dur > 0 {
                currentDurationS = dur
            }
            if localPlaying {
                streamPlayer.syncVideoToAudio(force: false)
            }
        }
        let position = currentPositionLocked()
        if lastPolledPositionS < 0 || abs(position - lastPolledPositionS) > 0.0005 {
            lastPolledPositionS = position
            emit(makeEvent(kind: "position", positionS: position))
        }
        if currentDurationS > 0 && currentDurationS != lastEmittedDurationS {
            lastEmittedDurationS = currentDurationS
            emit(makeEvent(kind: "duration", durationS: currentDurationS))
        }
    }
}
