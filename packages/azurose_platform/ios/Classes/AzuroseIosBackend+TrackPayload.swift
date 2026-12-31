import AVFoundation
import Foundation

extension AzuroseIosBackend {
    // MARK: - Track payloads (active, gapless next, crossfade incoming)

    /// A track scheduled as one `AVAudioFile` (the formats CoreAudio opens).
    struct PlaybackEntry {
        let id: UInt64
        let epoch: UInt64
        let item: MediaItemU
        var gainDb: Double?
        let format: AudioFormatInfoU
        let durationS: Double
        let url: URL
        let file: AVAudioFile
        let fileFormat: AVAudioFormat
    }

    /// An opened local track: a CoreAudio file, or a Rust decoder pump for DSD, Vorbis or Opus.
    enum TrackPayload {
        case file(PlaybackEntry)
        case pcm(item: MediaItemU, pump: IosRustPcmPump, gainDb: Double?)

        var item: MediaItemU {
            switch self {
            case .file(let e): return e.item
            case .pcm(let item, _, _): return item
            }
        }

        var gainDb: Double? {
            get {
                switch self {
                case .file(let e): return e.gainDb
                case .pcm(_, _, let g): return g
                }
            }
            set {
                switch self {
                case .file(var e):
                    e.gainDb = newValue
                    self = .file(e)
                case .pcm(let item, let pump, _):
                    self = .pcm(item: item, pump: pump, gainDb: newValue)
                }
            }
        }

        var format: AudioFormatInfoU {
            switch self {
            case .file(let e): return e.format
            case .pcm(_, let pump, _): return pump.formatInfo
            }
        }

        var durationS: Double {
            switch self {
            case .file(let e): return e.durationS
            case .pcm(_, let pump, _): return pump.durationS
            }
        }

        var fileFormat: AVAudioFormat {
            switch self {
            case .file(let e): return e.fileFormat
            case .pcm(_, let pump, _): return pump.format
            }
        }

        var pump: IosRustPcmPump? {
            if case .pcm(_, let pump, _) = self { return pump }
            return nil
        }
    }

    /// The gapless next track. It waits with `onNode == false` until the active track has put all
    /// of its audio on the player node, because a node plays its queue strictly in order.
    struct ScheduledNext {
        var payload: TrackPayload
        var onNode = false
    }

    struct FadeIncoming {
        var payload: TrackPayload
        var startedUptime: Double
    }

    enum OpenedTrack {
        case ok(TrackPayload)
        case failure(String)
    }

    /// Opens a local track for gapless or crossfade playback, through CoreAudio or Rust.
    func openTrackLocked(_ item: MediaItemU) -> OpenedTrack {
        let gainDb = replayGainDb(for: item, chain: lockedDspChainValue())
        if let url = resolvedLocalURL(for: item),
           Self.rustPcmExtensions.contains(url.pathExtension.lowercased())
        {
            guard fileManager.fileExists(atPath: url.path) else {
                return .failure("File not found: \(url.lastPathComponent)")
            }
            do {
                let pump = try IosRustPcmPump(path: url.path)
                return .ok(.pcm(item: item, pump: pump, gainDb: gainDb))
            } catch {
                return .failure("Cannot open \(url.lastPathComponent): \(error.localizedDescription)")
            }
        }
        switch openAudioFile(for: item) {
        case .ok(let url, let file):
            let format = file.processingFormat
            return .ok(.file(PlaybackEntry(
                id: allocateEntryId(),
                epoch: loadEpoch,
                item: item,
                gainDb: gainDb,
                format: makeFormatInfo(url: url, format: format),
                durationS: Double(file.length) / format.sampleRate,
                url: url,
                file: file,
                fileFormat: format
            )))
        case .failure(let reason):
            return .failure(reason)
        }
    }

    /// Queues a whole track on `node`, behind whatever is already there.
    func enqueueLocked(_ payload: TrackPayload, on node: AVAudioPlayerNode) {
        switch payload {
        case .file(let entry):
            node.scheduleFile(
                entry.file,
                at: nil,
                completionCallbackType: .dataPlayedBack
            ) { [weak self] _ in
                self?.entryCompleted(epoch: entry.epoch, entryId: entry.id)
            }
        case .pcm(_, let pump, _):
            startPumpLocked(pump, on: node)
        }
    }

    /// Starts `pump` on `node` with callbacks tied to the current load epoch.
    func startPumpLocked(_ pump: IosRustPcmPump, on node: AVAudioPlayerNode) {
        let epoch = loadEpoch
        pump.start(
            on: node,
            onDrained: { [weak self, weak pump] in
                self?.audioQueue.async { [weak self, weak pump] in
                    guard let self = self, let pump = pump, !self.released,
                          self.loadEpoch == epoch, self.activePcmPump === pump
                    else { return }
                    self.placeScheduledNextIfReadyLocked()
                }
            },
            onEnded: { [weak self, weak pump] in
                self?.audioQueue.async { [weak self, weak pump] in
                    guard let self = self, let pump = pump, !self.released,
                          self.loadEpoch == epoch
                    else { return }
                    self.trackEndedLocked(
                        isActive: self.activePcmPump === pump,
                        isIncoming: self.fadeIncoming?.payload.pump === pump
                    )
                }
            }
        )
    }
}
