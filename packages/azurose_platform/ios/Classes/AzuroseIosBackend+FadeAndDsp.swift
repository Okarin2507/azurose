import AVFoundation
import Dispatch
import Foundation
import os

extension AzuroseIosBackend {
    // MARK: - Completion callbacks / gapless advance

    func entryCompleted(epoch: UInt64, entryId: UInt64) {
        audioQueue.async { [weak self] in
            self?.processEntryCompletionLocked(epoch: epoch, entryId: entryId)
        }
    }

    func processEntryCompletionLocked(epoch: UInt64, entryId: UInt64) {
        guard !released, epoch == loadEpoch else { return }
        var isIncoming = false
        if case .file(let incoming) = fadeIncoming?.payload {
            isIncoming = incoming.id == entryId
        }
        trackEndedLocked(isActive: activeEntry?.id == entryId, isIncoming: isIncoming)
    }

    /// The last audio of a track was played: finish or drop a running fade, move on to the
    /// gapless next track, or report the end.
    func trackEndedLocked(isActive: Bool, isIncoming: Bool) {
        if fadeActive && isIncoming {
            iosBackendLog.info("incoming track ended during crossfade")
            if commitCrossfadeLocked() {
                finishActivePlaybackAtEndLocked()
            } else if lockedFadeAbortRequested() {
                cancelCrossfadeLocked(restoreVol: lockedVolumeValue(), muted: lockedMutedValue())
            } else {
                abandonFadeLocked("incoming track ended during fade")
            }
            return
        }
        guard isActive else { return }
        if fadeActive {
            iosBackendLog.info("outgoing track ended during crossfade")
            if commitCrossfadeLocked() {
                return
            }
            if lockedFadeAbortRequested() {
                cancelCrossfadeLocked(restoreVol: lockedVolumeValue(), muted: lockedMutedValue())
            } else {
                abandonFadeLocked("outgoing track ended before spare was ready")
            }
            clearGaplessNextLocked()
            finishActivePlaybackAtEndLocked()
            return
        }
        if scheduledNext != nil {
            promoteScheduledNextLocked()
            return
        }
        finishActivePlaybackAtEndLocked()
    }

    func clearGaplessNextLocked() {
        dropScheduledNextLocked()
        nextItem = nil
    }

    func finishActivePlaybackAtEndLocked() {
        if !streamPlayer.isActive && engine.isRunning {
            engine.pause()
        }
        setLocalPlayingLocked(false)
        currentBasePositionS = currentDurationS
        currentAnchorUptime = Self.uptime()
        iosBackendLog.info("ended \(self.currentItem?.key ?? "-", privacy: .public)")
        emit(makeEvent(kind: "ended"))
    }

    // MARK: - Pause / resume / volume / DSP

    @discardableResult
    func applyPausedLocked(_ paused: Bool) -> Bool {
        if streamPlayer.isActive {
            if paused {
                if !localPlaying { return false }
                currentBasePositionS = streamPlayer.currentPositionSeconds() ?? currentBasePositionS
                currentAnchorUptime = Self.uptime()
                streamPlayer.setPaused(true)
                setLocalPlayingLocked(false)
                emit(makeEvent(kind: "pause", paused: true))
                return true
            }
            if localPlaying { return false }
            guard currentItem != nil else { return false }
            session.activate()
            currentAnchorUptime = Self.uptime()
            streamPlayer.setPaused(false)
            setLocalPlayingLocked(true)
            emit(makeEvent(kind: "pause", paused: false))
            return true
        }
        if paused {
            if !localPlaying {
                if fadeActive {
                    cancelCrossfadeLocked(restoreVol: lockedVolumeValue(), muted: lockedMutedValue())
                }
                return false
            }
            currentBasePositionS = accuratePlayerPositionLocked()
            currentAnchorUptime = Self.uptime()
            if fadeActive {
                cancelCrossfadeLocked(restoreVol: lockedVolumeValue(), muted: lockedMutedValue())
            }
            activeNode.pause()
            if engine.isRunning {
                engine.pause()
            }
            setLocalPlayingLocked(false)
            iosBackendLog.info("paused at \(self.currentBasePositionS)")
            emit(makeEvent(kind: "pause", paused: true))
            return true
        }
        if localPlaying {
            return false
        }
        guard currentItem != nil, (activeEntry != nil || activePcmPump != nil) else {
            return false
        }
        guard ensureEngineStartedLocked() else { return false }
        currentAnchorUptime = Self.uptime()
        setLocalPlayingLocked(true)
        activeNode.play()
        iosBackendLog.info("resumed")
        emit(makeEvent(kind: "pause", paused: false))
        return true
    }

    func accuratePlayerPositionLocked() -> Double {
        if streamPlayer.isActive, let s = streamPlayer.currentPositionSeconds() {
            return s
        }
        if (activeEntry != nil || activePcmPump != nil),
           let nodeTime = activeNode.lastRenderTime,
           nodeTime.isSampleTimeValid,
           let playerTime = activeNode.playerTime(forNodeTime: nodeTime),
           playerTime.isSampleTimeValid,
           playerTime.sampleRate > 0 {
            let playedFrames = playerTime.sampleTime - activeNodeSampleOrigin
            if playedFrames >= 0 {
                let samplePos = activeSegmentStartS + (Double(playedFrames) / playerTime.sampleRate)
                if samplePos.isFinite {
                    if currentDurationS > 0 {
                        return min(max(samplePos, 0), currentDurationS)
                    }
                    return max(samplePos, 0)
                }
            }
        }
        return currentPositionLocked()
    }

    func currentPositionLocked() -> Double {
        if streamPlayer.isActive {
            if let s = streamPlayer.currentPositionSeconds() {
                currentBasePositionS = s
                return currentDurationS > 0 ? min(max(s, 0), currentDurationS) : max(s, 0)
            }
            return currentBasePositionS
        }
        var position = currentBasePositionS
        if localPlaying && (activeEntry != nil || activePcmPump != nil) {
            position += max(0, Self.uptime() - currentAnchorUptime)
        }
        if currentDurationS > 0 {
            position = min(max(position, 0), currentDurationS)
        }
        return max(position, 0)
    }

    /// Linear volume with the per-track ReplayGain dB folded in, clipped to `0...1`.
    ///
    /// `AVAudioPlayerNode.volume` is capped at 1.0, so a positive ReplayGain boost cannot
    /// push past unity (no clipping); attenuation and the app volume combine linearly.
    func scaledVolume(linear: Double, gainDb: Double?, muted: Bool) -> Double {
        if muted { return 0 }
        let base = min(max(linear, 0), 1)
        let db = gainDb ?? 0
        let factor = db.isFinite ? pow(10.0, db / 20.0) : 1.0
        let combined = base * factor
        guard combined.isFinite else { return 0 }
        return min(max(combined, 0), 1)
    }

    func applyActiveNodeVolumeLocked() {
        guard activeEntry != nil || activePcmPump != nil || currentItem != nil else { return }
        let volume = scaledVolume(
            linear: lockedVolumeValue(),
            gainDb: currentGainDb,
            muted: lockedMutedValue()
        )
        if streamPlayer.isActive {
            streamPlayer.setVolume(Float(volume))
        } else {
            activeNode.volume = Float(volume)
        }
    }

    func applyDspLocked(_ chain: DspChainU) {
        IosPeqMapper.configure(eq: eqNode, chain: chain.peq)
        streamPlayer.setPeqChain(chain.peq)
        let gain = currentItem.flatMap { replayGainDb(for: $0, chain: chain) }
        currentGainDb = gain
        if var incoming = fadeIncoming {
            incoming.payload.gainDb = replayGainDb(for: incoming.payload.item, chain: chain)
            fadeIncoming = incoming
        }
        if var next = scheduledNext {
            next.payload.gainDb = replayGainDb(for: next.payload.item, chain: chain)
            scheduledNext = next
        }
        withLock {
            self.lockedDspChain = chain
            self.lockedGainDb = gain
        }
        if !fadeActive {
            applyActiveNodeVolumeLocked()
        }
        iosBackendLog.info("DSP applied: peq=\(chain.peq != nil) replayGainMode=\(chain.replayGainMode, privacy: .public) gainDb=\(gain ?? 0)")
    }

    // MARK: - Engine-driven fade (two AVAudioPlayerNodes)

    func beginCrossfadeLocked(next: MediaItemU, durationMs: UInt64) throws -> UnitU {
        if released {
            throw ForeignCallErrorU.Failed(message: "backend released")
        }
        if durationMs == 0 {
            throw ForeignCallErrorU.Failed(message: "crossfade duration must be positive")
        }
        if fadeActive {
            throw ForeignCallErrorU.Failed(message: "crossfade already active")
        }
        guard currentItem != nil, (activeEntry != nil || activePcmPump != nil) else {
            throw ForeignCallErrorU.Failed(message: "no current track for crossfade")
        }
        if !engine.isRunning {
            guard ensureEngineStartedLocked() else {
                throw ForeignCallErrorU.Failed(message: "audio engine is not running")
            }
        }
        let payload: TrackPayload
        switch openTrackLocked(next) {
        case .ok(let opened):
            payload = opened
        case .failure(let reason):
            throw ForeignCallErrorU.Failed(message: reason)
        }
        let format = payload.fileFormat
        guard format.sampleRate > 0, format.channelCount > 0,
              payload.pump != nil || payload.durationS > 0
        else {
            throw ForeignCallErrorU.Failed(message: "incoming track has no playable audio")
        }
        let incomingNode = inactiveNode
        incomingNode.stop()
        connectNodeLocked(incomingNode, bus: inactiveNodeBus, format: format, force: false)
        incomingNode.volume = 0
        let now = Self.uptime()
        fadeGeneration &+= 1
        let generation = fadeGeneration
        withLock { self.lockedFadeAbort = false }
        fadeActive = true
        fadeKey = next.key
        fadeIncoming = FadeIncoming(payload: payload, startedUptime: now)
        fadeDurationS = max(0.001, Double(durationMs) / 1000.0)
        fadeStartUptime = now
        enqueueLocked(payload, on: incomingNode)
        incomingNode.play()
        applyFadeVolumesLocked(t: 0)
        iosBackendLog.info("crossfade begin: \(next.key, privacy: .public) durationMs=\(durationMs) format=\(payload.format.format, privacy: .public) \(payload.format.rate)Hz")
        scheduleFadeTickLocked(generation: generation)
        return UnitU()
    }

    func scheduleFadeTickLocked(generation: UInt64) {
        audioQueue.asyncAfter(deadline: .now() + .milliseconds(40)) { [weak self] in
            guard let self = self, self.fadeGeneration == generation else { return }
            self.fadeTickLocked(generation: generation)
        }
    }

    func fadeTickLocked(generation: UInt64) {
        guard generation == fadeGeneration, fadeActive else { return }
        if lockedFadeAbortRequested() {
            cancelCrossfadeLocked(restoreVol: lockedVolumeValue(), muted: lockedMutedValue())
            return
        }
        let elapsed = max(0, Self.uptime() - fadeStartUptime)
        let t = fadeDurationS <= 0 ? 1.0 : min(max(elapsed / fadeDurationS, 0), 1.0)
        applyFadeVolumesLocked(t: t)
        if t >= 1.0 {
            if !commitCrossfadeLocked() {
                abandonFadeLocked("fade could not complete")
            }
            return
        }
        scheduleFadeTickLocked(generation: generation)
    }

    /// The equal-power curve matching `azurose_core::backend::equal_power_gains`:
    /// `(cos(t·π/2))^(1/3)` out, `(sin(t·π/2))^(1/3)` in.
    func equalPowerGains(t: Double, baseVol: Double) -> (fadeOut: Double, fadeIn: Double) {
        let clampedT = min(max(t, 0), 1)
        let base = min(max(baseVol, 0), 1)
        let theta = clampedT * (Double.pi / 2.0)
        let fadeOut = base * pow(max(cos(theta), 0), 1.0 / 3.0)
        let fadeIn = base * pow(max(sin(theta), 0), 1.0 / 3.0)
        return (fadeOut, fadeIn)
    }

    func applyFadeVolumesLocked(t: Double) {
        guard let incoming = fadeIncoming else { return }
        let gains = equalPowerGains(t: t, baseVol: 1.0)
        let volume = lockedVolumeValue()
        let muted = lockedMutedValue()
        let outgoingBase = scaledVolume(linear: volume, gainDb: currentGainDb, muted: muted)
        let incomingBase = scaledVolume(
            linear: volume,
            gainDb: incoming.payload.gainDb,
            muted: muted
        )
        activeNode.volume = Float(min(max(outgoingBase * gains.fadeOut, 0), 1))
        inactiveNode.volume = Float(min(max(incomingBase * gains.fadeIn, 0), 1))
    }

    @discardableResult
    func commitCrossfadeLocked() -> Bool {
        guard fadeActive, let fade = fadeIncoming, !lockedFadeAbortRequested() else {
            return false
        }
        let incoming = fade.payload
        fadeGeneration &+= 1
        fadeActive = false
        let now = Self.uptime()
        let elapsedIncoming = max(0, now - fade.startedUptime)
        let maxPosition = incoming.durationS > 0 ? incoming.durationS : elapsedIncoming
        let positionS = min(max(elapsedIncoming, 0), maxPosition)
        activePcmPump?.stop()
        activePcmPump = nil
        let outgoing = activeNode
        outgoing.stop()
        outgoing.volume = 0
        activeUsesSpare.toggle()
        switch incoming {
        case .file(let entry):
            activeEntry = entry
            activePcmPump = nil
            activeScheduledFrameCount = entry.file.length
        case .pcm(_, let pump, _):
            activeEntry = nil
            activePcmPump = pump
            activeScheduledFrameCount = 0
        }
        activeFileFormat = incoming.fileFormat
        dropScheduledNextLocked()
        nextItem = nil
        currentItem = incoming.item
        currentGainDb = incoming.gainDb
        let previousFormat = currentFormat
        currentFormat = incoming.format
        currentDurationS = incoming.durationS
        activeNodeSampleOrigin = 0
        activeSegmentStartS = 0
        currentBasePositionS = positionS
        currentAnchorUptime = now
        // The incoming node was already playing during the fade; pause cancels the fade
        // before it can reach this point.
        setLocalPlayingLocked(true)
        fadeKey = nil
        fadeIncoming = nil
        fadeDurationS = 0
        fadeStartUptime = 0
        withLock {
            self.lockedKey = incoming.item.key
            self.lockedIsStream = Self.isStreamSource(incoming.item.source)
            self.lockedFormat = incoming.format
            self.lockedGainDb = incoming.gainDb
        }
        applyActiveNodeVolumeLocked()
        lastPolledPositionS = -1
        let swap = CrossfadeSwapU(
            key: incoming.item.key,
            positionS: positionS,
            durationS: incoming.durationS > 0 ? incoming.durationS : nil,
            stream: currentStreamInfo()
        )
        iosBackendLog.info("crossfade completed: \(incoming.item.key, privacy: .public) position=\(positionS)")
        emit(makeEvent(kind: "crossfade_completed", swap: swap))
        if previousFormat != incoming.format && incoming.durationS > 0 {
            lastEmittedDurationS = incoming.durationS
            emit(makeEvent(kind: "duration", durationS: incoming.durationS))
        }
        return true
    }

    func cancelCrossfadeLocked(restoreVol: Double, muted: Bool) {
        fadeGeneration &+= 1
        let wasActive = fadeActive
        fadeIncoming?.payload.pump?.stop()
        fadeActive = false
        fadeKey = nil
        fadeIncoming = nil
        fadeDurationS = 0
        fadeStartUptime = 0
        if wasActive || inactiveNode.volume > 0 {
            inactiveNode.stop()
            inactiveNode.volume = 0
        }
        withLock {
            self.lockedVolume = min(max(restoreVol, 0), 1)
            self.lockedMuted = muted
            self.lockedFadeAbort = false
        }
        applyActiveNodeVolumeLocked()
        if wasActive {
            iosBackendLog.info("crossfade cancelled")
        }
    }

    func abandonFadeLocked(_ reason: String) {
        cancelCrossfadeLocked(restoreVol: lockedVolumeValue(), muted: lockedMutedValue())
        iosBackendLog.warning("crossfade failed: \(reason, privacy: .public)")
        emit(makeEvent(kind: "crossfade_failed", reason: reason))
    }
}
