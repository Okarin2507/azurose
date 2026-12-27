import Foundation
#if canImport(AVFoundation) && canImport(MediaToolbox)
import AVFoundation
import CoreAudio
import CoreMedia
import MediaToolbox
#endif

/// Filter shape for the real-time stream PEQ processor, matching `PeqFilterTypeU` and
/// Android's `ParametricEqAudioProcessor.kt`.
enum IosStreamPeqFilterType: Equatable, Sendable {
    case pk
    case lsq
    case hsq
    case lp
    case hp
}

/// One PEQ band specification (pure Foundation, unit-testable on Linux and macOS).
struct IosStreamPeqBand: Equatable, Sendable {
    let enabled: Bool
    let filterType: IosStreamPeqFilterType
    let freq: Double
    let gain: Double
    let q: Double
}

/// Immutable PEQ configuration snapshot swapped atomically between the engine thread and the
/// real-time audio render callback.
struct IosStreamPeqConfig: Equatable, Sendable {
    let enabled: Bool
    let preampDb: Double
    let bands: [IosStreamPeqBand]

    static let disabled = IosStreamPeqConfig(enabled: false, preampDb: 0.0, bands: [])
}

/// Real-time double-precision Transposed Direct Form II (TDF-II) RBJ biquad Parametric EQ
/// matching `azurose-core::peq` and Android's `ParametricEqAudioProcessor.kt`.
///
/// Used by `IosStreamPeqTap` so YouTube Music (`AVPlayer`) streams receive the same 32-band
/// PEQ and preamp as local `AVAudioEngine` tracks.
final class IosStreamPeqProcessor: @unchecked Sendable {
    static let maxBands = 32

    private struct Biquad {
        let b0: Double
        let b1: Double
        let b2: Double
        let a1: Double
        let a2: Double
    }

    private let lock = NSLock()
    private var pendingConfig: IosStreamPeqConfig = .disabled
    private var pendingVersion: UInt64 = 0

    // Audio-thread-owned state (never touched outside process/reset).
    private var appliedVersion: UInt64 = UInt64.max
    private var configuredRate: Double = 0
    private var configuredChannels: Int = 0
    private var enabled: Bool = false
    private var preampLinear: Double = 1.0
    private var filters: [Biquad] = []
    private var z1: [Double] = []
    private var z2: [Double] = []

    func update(config: IosStreamPeqConfig) {
        lock.lock()
        if config != pendingConfig {
            pendingConfig = config
            pendingVersion &+= 1
        }
        lock.unlock()
    }

    func resetState() {
        for i in 0..<z1.count {
            z1[i] = 0
            z2[i] = 0
        }
    }

    /// Processes a single non-interleaved float32 channel buffer in place.
    /// Pass `sync: false` when the caller already ran `syncIfNeeded` once for the slice.
    func processChannel(
        _ samples: UnsafeMutablePointer<Float>,
        frameCount: Int,
        channel: Int,
        totalChannels: Int,
        sampleRate: Double,
        sync: Bool = true
    ) {
        guard frameCount > 0, channel >= 0, channel < totalChannels, sampleRate > 0 else { return }
        if sync {
            syncIfNeeded(sampleRate: sampleRate, channels: totalChannels)
        }
        let isFlat = !enabled || (filters.isEmpty && abs(preampLinear - 1.0) < 1e-6)
        guard !isFlat,
              totalChannels == configuredChannels,
              abs(sampleRate - configuredRate) <= 0.5
        else { return }

        let count = filters.count
        let gain = preampLinear
        let chCount = configuredChannels
        for frame in 0..<frameCount {
            var x = Double(samples[frame]) * gain
            for b in 0..<count {
                let f = filters[b]
                let idx = b * chCount + channel
                let y = f.b0 * x + z1[idx]
                z1[idx] = f.b1 * x - f.a1 * y + z2[idx]
                z2[idx] = f.b2 * x - f.a2 * y
                x = y
            }
            if !x.isFinite {
                x = 0
            } else if x > 1.0 {
                x = 1.0
            } else if x < -1.0 {
                x = -1.0
            }
            samples[frame] = Float(x)
        }
    }

    /// Processes an interleaved float32 buffer in place (`frameCount * channels` floats).
    func processInterleaved(
        _ samples: UnsafeMutablePointer<Float>,
        frameCount: Int,
        channels: Int,
        sampleRate: Double
    ) {
        guard frameCount > 0, channels > 0, sampleRate > 0 else { return }
        syncIfNeeded(sampleRate: sampleRate, channels: channels)
        let isFlat = !enabled || (filters.isEmpty && abs(preampLinear - 1.0) < 1e-6)
        guard !isFlat,
              channels == configuredChannels,
              abs(sampleRate - configuredRate) <= 0.5
        else { return }

        let count = filters.count
        let gain = preampLinear
        let chCount = configuredChannels
        for frame in 0..<frameCount {
            let base = frame * channels
            for ch in 0..<channels {
                var x = Double(samples[base + ch]) * gain
                for b in 0..<count {
                    let f = filters[b]
                    let idx = b * chCount + ch
                    let y = f.b0 * x + z1[idx]
                    z1[idx] = f.b1 * x - f.a1 * y + z2[idx]
                    z2[idx] = f.b2 * x - f.a2 * y
                    x = y
                }
                if !x.isFinite {
                    x = 0
                } else if x > 1.0 {
                    x = 1.0
                } else if x < -1.0 {
                    x = -1.0
                }
                samples[base + ch] = Float(x)
            }
        }
    }

    func syncIfNeeded(sampleRate: Double, channels: Int) {
        // Non-blocking try() on the CoreAudio real-time thread to avoid priority inversion;
        // if the control thread holds the lock, apply the update on the next render slice.
        guard lock.try() else { return }
        let version = pendingVersion
        let needsRebuild = version != appliedVersion
            || abs(sampleRate - configuredRate) > 0.5
            || channels != configuredChannels
        let config = needsRebuild ? pendingConfig : nil
        lock.unlock()

        guard let config else { return }
        rebuild(config: config, version: version, sampleRate: sampleRate, channels: channels)
    }

    private func rebuild(
        config: IosStreamPeqConfig,
        version: UInt64,
        sampleRate: Double,
        channels: Int
    ) {
        let rateChanged = abs(sampleRate - configuredRate) > 0.5
        let chChanged = channels != configuredChannels
        appliedVersion = version
        configuredRate = sampleRate
        configuredChannels = channels

        guard config.enabled, sampleRate > 0, channels > 0 else {
            enabled = false
            preampLinear = 1.0
            filters = []
            resetState()
            return
        }

        enabled = true
        let clampedPreamp = config.preampDb.isFinite
            ? min(max(config.preampDb, -24.0), 12.0)
            : 0.0
        preampLinear = pow(10.0, clampedPreamp / 20.0)

        var built: [Biquad] = []
        let limit = min(config.bands.count, Self.maxBands)
        built.reserveCapacity(limit)

        for i in 0..<limit {
            let band = config.bands[i]
            guard band.enabled else { continue }
            let freq = band.freq.isFinite ? min(max(band.freq, 20.0), 20_000.0) : 1_000.0
            guard freq < sampleRate * 0.495 else { continue }

            let usesGain = band.filterType == .pk || band.filterType == .lsq || band.filterType == .hsq
            let gainDb: Double
            if usesGain {
                gainDb = band.gain.isFinite ? min(max(band.gain, -24.0), 24.0) : 0.0
                if abs(gainDb) < 1e-4 { continue }
            } else {
                gainDb = 0.0
            }

            let defaultQ = band.filterType == .pk ? 1.0 : 0.707
            let q = band.q.isFinite ? min(max(band.q, 0.1), 20.0) : defaultQ

            let w0 = 2.0 * Double.pi * freq / sampleRate
            let cosW0 = cos(w0)
            let sinW0 = sin(w0)
            let alpha = sinW0 / (2.0 * q)

            let rawB0: Double
            let rawB1: Double
            let rawB2: Double
            let rawA0: Double
            let rawA1: Double
            let rawA2: Double

            switch band.filterType {
            case .pk:
                let a = pow(10.0, gainDb / 40.0)
                rawB0 = 1.0 + alpha * a
                rawB1 = -2.0 * cosW0
                rawB2 = 1.0 - alpha * a
                rawA0 = 1.0 + alpha / a
                rawA1 = -2.0 * cosW0
                rawA2 = 1.0 - alpha / a
            case .lsq:
                let a = pow(10.0, gainDb / 40.0)
                let beta = 2.0 * sqrt(a) * alpha
                rawB0 = a * ((a + 1.0) - (a - 1.0) * cosW0 + beta)
                rawB1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cosW0)
                rawB2 = a * ((a + 1.0) - (a - 1.0) * cosW0 - beta)
                rawA0 = (a + 1.0) + (a - 1.0) * cosW0 + beta
                rawA1 = -2.0 * ((a - 1.0) + (a + 1.0) * cosW0)
                rawA2 = (a + 1.0) + (a - 1.0) * cosW0 - beta
            case .hsq:
                let a = pow(10.0, gainDb / 40.0)
                let beta = 2.0 * sqrt(a) * alpha
                rawB0 = a * ((a + 1.0) + (a - 1.0) * cosW0 + beta)
                rawB1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cosW0)
                rawB2 = a * ((a + 1.0) + (a - 1.0) * cosW0 - beta)
                rawA0 = (a + 1.0) - (a - 1.0) * cosW0 + beta
                rawA1 = 2.0 * ((a - 1.0) - (a + 1.0) * cosW0)
                rawA2 = (a + 1.0) - (a - 1.0) * cosW0 - beta
            case .lp:
                let half = (1.0 - cosW0) * 0.5
                rawB0 = half
                rawB1 = 1.0 - cosW0
                rawB2 = half
                rawA0 = 1.0 + alpha
                rawA1 = -2.0 * cosW0
                rawA2 = 1.0 - alpha
            case .hp:
                let half = (1.0 + cosW0) * 0.5
                rawB0 = half
                rawB1 = -(1.0 + cosW0)
                rawB2 = half
                rawA0 = 1.0 + alpha
                rawA1 = -2.0 * cosW0
                rawA2 = 1.0 - alpha
            }

            guard rawA0.isFinite && abs(rawA0) >= 1e-18 else { continue }
            let invA0 = 1.0 / rawA0
            built.append(Biquad(
                b0: rawB0 * invA0,
                b1: rawB1 * invA0,
                b2: rawB2 * invA0,
                a1: rawA1 * invA0,
                a2: rawA2 * invA0
            ))
        }

        let countChanged = built.count != filters.count
        filters = built
        let needed = built.count * channels
        if z1.count != needed {
            z1 = Array(repeating: 0.0, count: needed)
            z2 = Array(repeating: 0.0, count: needed)
        } else if rateChanged || chChanged || countChanged {
            resetState()
        }
    }
}

#if canImport(AVFoundation) && canImport(MediaToolbox)
/// Wraps `IosStreamPeqProcessor` inside an `MTAudioProcessingTap` so `AVPlayerItem` applies the
/// user's 32-band PEQ to YouTube Music streams in real time.
enum IosStreamPeqTap {
    private final class TapContext {
        let processor: IosStreamPeqProcessor
        var sampleRate: Double = 44_100
        var channels: Int = 2
        var isNonInterleaved: Bool = true
        var isFloat32: Bool = true

        init(processor: IosStreamPeqProcessor) {
            self.processor = processor
        }
    }

    static func config(from chain: PeqChainU?) -> IosStreamPeqConfig {
        guard let chain else { return .disabled }
        let mapped = chain.bands.map { band -> IosStreamPeqBand in
            let type: IosStreamPeqFilterType
            switch band.filterType {
            case .pk: type = .pk
            case .lsq: type = .lsq
            case .hsq: type = .hsq
            case .lp: type = .lp
            case .hp: type = .hp
            }
            return IosStreamPeqBand(
                enabled: band.enabled,
                filterType: type,
                freq: band.freq,
                gain: band.gain,
                q: band.q
            )
        }
        return IosStreamPeqConfig(enabled: true, preampDb: chain.preampDb, bands: mapped)
    }

    /// Creates an `AVMutableAudioMix` attaching `processor` to `track`.
    static func makeAudioMix(
        for track: AVAssetTrack,
        processor: IosStreamPeqProcessor
    ) -> AVMutableAudioMix? {
        let context = TapContext(processor: processor)
        let clientInfo = Unmanaged.passRetained(context).toOpaque()

        var callbacks = MTAudioProcessingTapCallbacks(
            version: kMTAudioProcessingTapCallbacksVersion_0,
            clientInfo: clientInfo,
            init: { _, clientInfo, tapStorageOut in
                tapStorageOut.pointee = clientInfo
            },
            finalize: { tap in
                let storage = MTAudioProcessingTapGetStorage(tap)
                Unmanaged<TapContext>.fromOpaque(storage).release()
            },
            prepare: { tap, _, processingFormat in
                let ctx = Unmanaged<TapContext>.fromOpaque(
                    MTAudioProcessingTapGetStorage(tap)
                ).takeUnretainedValue()
                let asbd = processingFormat.pointee
                ctx.sampleRate = asbd.mSampleRate > 0 ? asbd.mSampleRate : 44_100
                ctx.channels = max(1, Int(asbd.mChannelsPerFrame))
                ctx.isNonInterleaved = (asbd.mFormatFlags & kAudioFormatFlagIsNonInterleaved) != 0
                ctx.isFloat32 = (asbd.mFormatFlags & kAudioFormatFlagIsFloat) != 0
                    && asbd.mBitsPerChannel == 32
                ctx.processor.resetState()
            },
            unprepare: { tap in
                let ctx = Unmanaged<TapContext>.fromOpaque(
                    MTAudioProcessingTapGetStorage(tap)
                ).takeUnretainedValue()
                ctx.processor.resetState()
            },
            process: { tap, numberFrames, _, bufferListInOut, numberFramesOut, flagsOut in
                let status = MTAudioProcessingTapGetSourceAudio(
                    tap,
                    numberFrames,
                    bufferListInOut,
                    flagsOut,
                    nil,
                    numberFramesOut
                )
                guard status == noErr else { return }
                let frames = Int(numberFramesOut.pointee)
                guard frames > 0 else { return }

                let ctx = Unmanaged<TapContext>.fromOpaque(
                    MTAudioProcessingTapGetStorage(tap)
                ).takeUnretainedValue()
                guard ctx.isFloat32 else { return }

                let buffers = UnsafeMutableAudioBufferListPointer(bufferListInOut)
                if ctx.isNonInterleaved {
                    let totalChannels = max(ctx.channels, buffers.count)
                    // Sync once per render slice so Left/Right never observe skewed PEQ configs.
                    ctx.processor.syncIfNeeded(sampleRate: ctx.sampleRate, channels: totalChannels)
                    for (idx, buf) in buffers.enumerated() {
                        guard let raw = buf.mData else { continue }
                        let ptr = raw.assumingMemoryBound(to: Float.self)
                        ctx.processor.processChannel(
                            ptr,
                            frameCount: frames,
                            channel: idx,
                            totalChannels: totalChannels,
                            sampleRate: ctx.sampleRate,
                            sync: false
                        )
                    }
                } else if let first = buffers.first, let raw = first.mData {
                    let channels = max(1, Int(first.mNumberChannels))
                    let ptr = raw.assumingMemoryBound(to: Float.self)
                    ctx.processor.processInterleaved(
                        ptr,
                        frameCount: frames,
                        channels: channels,
                        sampleRate: ctx.sampleRate
                    )
                }
            }
        )

        var tapOut: MTAudioProcessingTap?
        let err = MTAudioProcessingTapCreate(
            kCFAllocatorDefault,
            &callbacks,
            kMTAudioProcessingTapCreationFlag_PostEffects,
            &tapOut
        )
        guard err == noErr, let tap = tapOut else {
            Unmanaged<TapContext>.fromOpaque(clientInfo).release()
            return nil
        }

        let params = AVMutableAudioMixInputParameters(track: track)
        params.audioTapProcessor = tap
        let mix = AVMutableAudioMix()
        mix.inputParameters = [params]
        return mix
    }
}
#endif
