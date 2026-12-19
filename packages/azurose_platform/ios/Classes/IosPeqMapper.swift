import AVFoundation
import Foundation

/// Maps the Rust engine's parametric EQ profile (`PeqChainU` / `PeqBandU`) onto an
/// `AVAudioUnitEQ`.
///
/// The engine owns every DSP decision (band list, preamp, ReplayGain mode); this file is a
/// pure translation layer:
///
/// - `PeqFilterTypeU.pk`  -> `.parametric` (peaking)
/// - `PeqFilterTypeU.lsq` -> `.lowShelf`
/// - `PeqFilterTypeU.hsq` -> `.highShelf`
/// - `PeqFilterTypeU.lp`  -> `.lowPass`
/// - `PeqFilterTypeU.hp`  -> `.highPass`
///
/// The Rust enum currently has no notch / band-pass variants; if one is added later it maps
/// to `.bandStop` / `.bandPass` here (never silently to a different shape).
///
/// `PeqBandU.q` (the RBJ quality factor) is converted to `AVAudioUnitEQFilterParameters`
/// bandwidth in octaves with the standard relation
/// `bw = 2 * asinh(1 / (2 * Q)) / ln(2)`, clamped to the AU's valid 0.05…5.0 octave range.
/// A `nil` chain disables the unit (`bypass = true`); a non-nil chain enables it so the
/// preamp (`globalGain`) still applies. Bands above Nyquist (`sampleRateHz / 2`) are
/// bypassed. Unused band slots are bypassed too.
enum IosPeqMapper {
    /// Core's PEQ profile is a 32-band EQ (`azurose-core::peq`); creating the AU with the
    /// maximum keeps every band addressable and makes the band count dynamic per chain
    /// (unused slots are simply bypassed).
    static let maxBands = 32

    static let minFrequencyHz: Double = 20
    static let maxFrequencyHz: Double = 20_000
    static let minGainDb: Double = -96
    static let maxGainDb: Double = 24
    static let minBandwidthOctaves: Double = 0.05
    static let maxBandwidthOctaves: Double = 5.0

    /// Converts an RBJ quality factor to the octave bandwidth `AVAudioUnitEQ` expects.
    static func bandwidthOctaves(forQ q: Double) -> Float {
        let safeQ = (q.isFinite && q > 0) ? q : 1.0
        let octaves = 2.0 * asinh(1.0 / (2.0 * safeQ)) / log(2.0)
        let clamped = min(max(octaves, minBandwidthOctaves), maxBandwidthOctaves)
        return Float(clamped)
    }

    /// Applies `chain` to `eq`. Pass `nil` for "PEQ disabled" (bypass the whole unit).
    ///
    /// Safe to call before the EQ node is attached to an `AVAudioEngine`, and from
    /// non-render threads (the engine calls `setDsp` from engine threads, so the backend
    /// serializes this on its audio queue).
    static func configure(eq: AVAudioUnitEQ, chain: PeqChainU?) {
        guard let chain = chain else {
            eq.bypass = true
            eq.globalGain = 0
            for index in 0..<eq.bands.count {
                let band = eq.bands[index]
                band.bypass = true
                band.gain = 0
            }
            return
        }

        eq.bypass = false
        eq.globalGain = Float(clamp(chain.preampDb, minGainDb, maxGainDb, fallback: 0))

        let nyquist: Double? = chain.sampleRateHz.flatMap { rate -> Double? in
            guard rate > 0 else { return nil }
            return Double(rate) / 2.0
        }

        for index in 0..<eq.bands.count {
            let params = eq.bands[index]
            guard index < chain.bands.count else {
                params.bypass = true
                params.gain = 0
                continue
            }
            let band = chain.bands[index]
            let frequency = band.freq
            let aboveNyquist = nyquist.map { frequency >= $0 } ?? false
            let validFrequency = band.enabled
                && frequency.isFinite
                && frequency >= minFrequencyHz
                && frequency <= maxFrequencyHz
                && !aboveNyquist
            guard validFrequency else {
                params.bypass = true
                continue
            }

            let frequencyClamped = clamp(frequency, minFrequencyHz, maxFrequencyHz, fallback: 1_000)
            let gainDb = clamp(band.gain, minGainDb, maxGainDb, fallback: 0)
            params.frequency = Float(frequencyClamped)
            params.bandwidth = bandwidthOctaves(forQ: band.q)
            params.bypass = false

            switch band.filterType {
            case .pk:
                params.filterType = .parametric
                params.gain = Float(gainDb)
            case .lsq:
                params.filterType = .lowShelf
                params.gain = Float(gainDb)
            case .hsq:
                params.filterType = .highShelf
                params.gain = Float(gainDb)
            case .lp:
                params.filterType = .lowPass
                params.gain = 0
            case .hp:
                params.filterType = .highPass
                params.gain = 0
            }
        }
    }

    private static func clamp(
        _ value: Double,
        _ lower: Double,
        _ upper: Double,
        fallback: Double
    ) -> Double {
        guard value.isFinite else { return fallback }
        return min(max(value, lower), upper)
    }
}
