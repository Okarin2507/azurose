import AVFoundation
import Dispatch
import Foundation
import os

private let pcmLog = Logger(subsystem: "dev.okarin.azurose", category: "ios-rust-pcm")

/// Feeds float32 PCM chunks from Rust's `IosPcmDecoder` (DSD `.dsf`/`.dff` and Ogg Vorbis
/// `.ogg`/`.oga`) into an `AVAudioPlayerNode` so non-CoreAudio formats go through the same
/// `AVAudioEngine` graph (32-band PEQ, ReplayGain, volume and session routing).
///
/// Keeps a small ring of queued buffers (`maxInFlight = 3`) on `playerNode`; as each buffer
/// finishes playing, the next chunk is decoded on `decodeQueue` and scheduled immediately.
final class IosRustPcmPump: @unchecked Sendable {
    static let chunkFrames: UInt32 = 4096
    static let maxInFlight = 3

    let decoder: IosPcmDecoder
    let format: AVAudioFormat
    let formatInfo: AudioFormatInfoU
    let durationS: Double

    private let decodeQueue = DispatchQueue(label: "dev.okarin.azurose.rust-pcm-decode", qos: .userInitiated)
    private let lock = NSLock()
    private var generation: UInt64 = 0
    private var inFlight = 0
    private var reachedEof = false
    private var stopped = false
    private var onEnded: (() -> Void)?

    init(path: String) throws {
        let dec = try IosPcmDecoder.open(path: path)
        let rate = Double(dec.sampleRate())
        let ch = AVAudioChannelCount(max(1, dec.channels()))
        guard rate > 0, let fmt = AVAudioFormat(standardFormatWithSampleRate: rate, channels: ch) else {
            throw NSError(
                domain: "AzuroseRustPcm",
                code: -1,
                userInfo: [NSLocalizedDescriptionKey: "Unsupported decoded PCM format (\(rate) Hz, \(ch) ch)"]
            )
        }
        self.decoder = dec
        self.format = fmt
        self.durationS = dec.durationS()
        self.formatInfo = AudioFormatInfoU(
            format: dec.codecLabel(),
            rate: Int32(dec.sampleRate()),
            channels: Int32(dec.channels())
        )
    }

    /// Seeks the underlying Rust decoder and returns the landed position in seconds.
    func seek(seconds: Double) throws -> Double {
        withLock {
            self.generation &+= 1
            self.inFlight = 0
            self.reachedEof = false
            self.stopped = false
        }
        return try decoder.seekSeconds(seconds: seconds)
    }

    /// Begins pumping PCM buffers into `node`. Must be called after `node` is connected with `format`.
    func start(on node: AVAudioPlayerNode, onEnded: @escaping () -> Void) {
        let gen: UInt64 = withLock {
            self.generation &+= 1
            self.inFlight = 0
            self.reachedEof = false
            self.stopped = false
            self.onEnded = onEnded
            return self.generation
        }
        scheduleMore(on: node, generation: gen)
    }

    func stop() {
        withLock {
            self.generation &+= 1
            self.stopped = true
            self.inFlight = 0
            self.onEnded = nil
        }
    }

    private func scheduleMore(on node: AVAudioPlayerNode, generation expectedGen: UInt64) {
        decodeQueue.async { [weak self, weak node] in
            guard let self = self, let node = node else { return }
            while true {
                let shouldDecode: Bool = self.withLock {
                    guard !self.stopped && self.generation == expectedGen && !self.reachedEof else {
                        return false
                    }
                    guard self.inFlight < Self.maxInFlight else { return false }
                    self.inFlight += 1
                    return true
                }
                if !shouldDecode { return }

                let bytes: Data
                do {
                    bytes = try self.decoder.readF32Bytes(maxFrames: Self.chunkFrames)
                } catch {
                    pcmLog.error("PCM decode error: \(error.localizedDescription, privacy: .public)")
                    self.finishBuffer(node: node, generation: expectedGen, markEof: true)
                    return
                }

                let channels = Int(self.format.channelCount)
                let frameStride = channels * MemoryLayout<Float>.size
                let frameCount = frameStride > 0 ? bytes.count / frameStride : 0
                if frameCount == 0 {
                    self.finishBuffer(node: node, generation: expectedGen, markEof: true)
                    return
                }

                guard let buffer = AVAudioPCMBuffer(
                    pcmFormat: self.format,
                    frameCapacity: AVAudioFrameCount(frameCount)
                ),
                    let channelData = buffer.floatChannelData
                else {
                    self.finishBuffer(node: node, generation: expectedGen, markEof: true)
                    return
                }
                buffer.frameLength = AVAudioFrameCount(frameCount)
                bytes.withUnsafeBytes { raw in
                    guard let src = raw.bindMemory(to: Float.self).baseAddress else { return }
                    for f in 0..<frameCount {
                        let base = f * channels
                        for c in 0..<channels {
                            channelData[c][f] = src[base + c]
                        }
                    }
                }

                let stillValid: Bool = self.withLock {
                    !self.stopped && self.generation == expectedGen
                }
                guard stillValid else { return }

                node.scheduleBuffer(buffer, completionCallbackType: .dataPlayedBack) { [weak self, weak node] _ in
                    guard let self = self, let node = node else { return }
                    self.finishBuffer(node: node, generation: expectedGen, markEof: false)
                }
            }
        }
    }

    private func finishBuffer(node: AVAudioPlayerNode, generation expectedGen: UInt64, markEof: Bool) {
        enum Action {
            case ignore
            case ended(() -> Void)
            case pump
        }
        let action: Action = withLock {
            guard !self.stopped && self.generation == expectedGen else { return .ignore }
            self.inFlight = max(0, self.inFlight - 1)
            if markEof {
                self.reachedEof = true
            }
            if self.reachedEof && self.inFlight == 0 {
                let cb = self.onEnded
                self.onEnded = nil
                return cb.map(Action.ended) ?? .ignore
            }
            return self.reachedEof ? .ignore : .pump
        }
        switch action {
        case .ignore:
            break
        case .ended(let cb):
            cb()
        case .pump:
            scheduleMore(on: node, generation: expectedGen)
        }
    }

    private func withLock<T>(_ body: () -> T) -> T {
        lock.lock()
        defer { lock.unlock() }
        return body()
    }
}
