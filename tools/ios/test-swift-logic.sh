#!/usr/bin/env bash
# Runs pure Swift logic tests for the iOS plugin (IosDiagnostics, IosMusicImport,
# IosYtmSignInPolicy, IosGooglevideoLoader) without needing Xcode or a simulator.
# Runs natively on macOS (GitHub Actions `macos-latest`) and on Linux with Swift installed.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
CLASSES="$REPO_ROOT/packages/azurose_platform/ios/Classes"
WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/azurose-swift-logic.XXXXXX")"
trap 'rm -rf "$WORK_DIR"' EXIT

cat > "$WORK_DIR/Stubs.swift" <<'SWIFT'
import Foundation

enum IosPickerError: Error {
    case unsupportedFiles
    case importFailed
}

enum PeqFilterTypeU {
    case pk, lsq, hsq, lp, hp
}

struct PeqBandU {
    let enabled: Bool
    let filterType: PeqFilterTypeU
    let freq: Double
    let gain: Double
    let q: Double
}

struct PeqChainU {
    let preampDb: Double
    let bands: [PeqBandU]
    let sampleRateHz: UInt32?
}
SWIFT

EXTRA_SOURCES=()
if [[ "$(uname -s)" == "Darwin" ]]; then
    EXTRA_SOURCES+=("$CLASSES/IosGooglevideoLoader.swift" "$CLASSES/IosGooglevideoSessionDelegate.swift")
    HAS_GV=1
else
    # Linux Swift lacks Apple's `os` module and AVFoundation/UniformTypeIdentifiers;
    # provide a minimal `os` shim so IosDiagnostics compiles, and extract pure helpers.
    cat > "$WORK_DIR/OsShim.swift" <<'SWIFT'
import Foundation
struct Logger {
    init(subsystem: String, category: String) {}
    func info(_ message: String) {}
    func error(_ message: String) {}
    func warning(_ message: String) {}
}
extension URL {
    func startAccessingSecurityScopedResource() -> Bool { true }
    func stopAccessingSecurityScopedResource() {}
}
final class NSFileCoordinator {
    struct ReadingOptions: OptionSet {
        let rawValue: Int
        static let withoutChanges = ReadingOptions(rawValue: 1)
    }
    func coordinate(
        readingItemAt url: URL,
        options: ReadingOptions,
        error: UnsafeMutablePointer<NSError?>,
        byAccessor reader: (URL) -> Void
    ) {
        reader(url)
    }
}
SWIFT
    sed 's/^import os$//' "$CLASSES/IosDiagnostics.swift" \
        | sed 's/, privacy: \.public//g' > "$WORK_DIR/IosDiagnostics.swift"
    sed 's/^import Foundation$/import Foundation\n#if canImport(FoundationNetworking)\nimport FoundationNetworking\n#endif/' \
        "$CLASSES/IosYtmSignIn.swift" > "$WORK_DIR/IosYtmSignIn.swift"
    HAS_GV=0
fi

cat > "$WORK_DIR/main.swift" <<'SWIFT'
import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

var failures = 0
func check(_ cond: @autoclosure () -> Bool, _ message: String) {
    if !cond() {
        fputs("FAIL: \(message)\n", stderr)
        failures += 1
    }
}

// 1. IosDiagnostics.describeSigning
let matchProfile = Data(
    "junk<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>Entitlements</key><dict><key>application-identifier</key><string>ABCDE12345.dev.okarin.azurose</string></dict></dict></plist>tail".utf8
)
check(
    IosDiagnostics.describeSigning(profile: matchProfile, bundleId: "dev.okarin.azurose")
        == "profile made for this bundle ID",
    "exact provisioning profile match"
)
check(
    IosDiagnostics.describeSigning(profile: matchProfile, bundleId: "com.other.app")
        .contains("another app ID"),
    "mismatched provisioning profile warning"
)
let wildProfile = Data(
    "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>Entitlements</key><dict><key>application-identifier</key><string>ABCDE12345.dev.okarin.*</string></dict></dict></plist>".utf8
)
check(
    IosDiagnostics.describeSigning(profile: wildProfile, bundleId: "dev.okarin.azurose")
        == "wildcard profile",
    "wildcard provisioning profile"
)
check(
    IosDiagnostics.describeSigning(profile: nil, bundleId: "dev.okarin.azurose")
        == "no readable provisioning profile",
    "nil provisioning profile"
)

// 2. IosMusicImport
check(IosMusicImport.numbered("song.flac", 2) == "song 2.flac", "numbered with ext")
check(IosMusicImport.numbered("track", 3) == "track 3", "numbered without ext")
check(IosMusicImport.scannedExtensions.contains("flac"), "flac importable")
check(IosMusicImport.scannedExtensions.contains("dsf"), "dsf importable")
check(IosMusicImport.scannedExtensions.contains("dff"), "dff importable")
check(IosMusicImport.scannedExtensions.contains("ogg"), "ogg importable")
check(IosMusicImport.scannedExtensions.contains("opus"), "opus importable")
check(!IosMusicImport.scannedExtensions.contains("wma"), "wma rejected on iOS import")

// 3. IosYtmSignInPolicy
check(IosYtmSignInPolicy.isHttpsNavigable("https"), "https allowed")
check(IosYtmSignInPolicy.isHttpsNavigable("HTTPS"), "HTTPS allowed")
check(!IosYtmSignInPolicy.isHttpsNavigable("http"), "http blocked")
check(!IosYtmSignInPolicy.isHttpsNavigable("youtube"), "custom scheme blocked")
check(!IosYtmSignInPolicy.isHttpsNavigable(nil), "nil scheme blocked")
check(IosYtmSignInPolicy.isAllowedNavigation(URL(string: "https://music.youtube.com/")), "https URL allowed")
check(IosYtmSignInPolicy.isAllowedNavigation(URL(string: "about:blank")), "about:blank allowed")
check(!IosYtmSignInPolicy.isAllowedNavigation(URL(string: "youtubemusic://watch?v=123")), "youtubemusic scheme blocked")

check(IosYtmSignInPolicy.matchesYoutubeMusicDomain(".youtube.com"), ".youtube.com matches")
check(IosYtmSignInPolicy.matchesYoutubeMusicDomain("music.youtube.com"), "music.youtube.com matches")
check(!IosYtmSignInPolicy.matchesYoutubeMusicDomain("evil-youtube.com"), "evil-youtube.com rejected")
check(!IosYtmSignInPolicy.matchesYoutubeMusicDomain("google.com"), "google.com rejected")

let goodCookie = HTTPCookie(properties: [
    .domain: ".youtube.com",
    .path: "/",
    .name: "SAPISID",
    .value: "abc123",
])!
let otherCookie = HTTPCookie(properties: [
    .domain: "google.com",
    .path: "/",
    .name: "SID",
    .value: "ignored",
])!
let expiredCookie = HTTPCookie(properties: [
    .domain: ".youtube.com",
    .path: "/",
    .name: "OLD",
    .value: "stale",
    .expires: Date(timeIntervalSinceNow: -60),
])!
let header = IosYtmSignInPolicy.buildYoutubeCookieHeader(from: [goodCookie, otherCookie, expiredCookie])
check(header == "SAPISID=abc123", "cookie header filters domain and expiry (got: \(header))")

let specificCookie = HTTPCookie(properties: [
    .domain: "music.youtube.com",
    .path: "/",
    .name: "SAPISID",
    .value: "host_specific",
])!
let subPathCookie = HTTPCookie(properties: [
    .domain: ".youtube.com",
    .path: "/embed",
    .name: "EMBED_ONLY",
    .value: "skip_me",
])!
let prioritized = IosYtmSignInPolicy.buildYoutubeCookieHeader(from: [specificCookie, goodCookie, subPathCookie])
check(prioritized == "SAPISID=host_specific", "host-specific cookie wins and non-root path skipped (got: \(prioritized))")
check(IosYtmSignInPolicy.hasSignedInCookie(header), "SAPISID detected")
check(IosYtmSignInPolicy.hasSignedInCookie("foo=1; __Secure-3PAPISID=xyz"), "__Secure-3PAPISID detected")
check(IosYtmSignInPolicy.hasSignedInCookie("foo=1; __Secure-1PAPISID=xyz"), "__Secure-1PAPISID detected")
check(!IosYtmSignInPolicy.hasSignedInCookie("CONSENT=YES"), "unsigned header rejected")

#if HAS_GOOGLEVIDEO
// 4. IosGooglevideoLoader
let webHeaders = IosGooglevideoLoader.headersForGooglevideoUrl(
    "https://rr1---sn.googlevideo.com/videoplayback?itag=140&c=WEB_REMIX&expire=999"
)
check(webHeaders["User-Agent"] == IosGooglevideoLoader.webUserAgent, "WEB_REMIX UA")
check(webHeaders["Origin"] == IosGooglevideoLoader.musicOrigin, "WEB_REMIX Origin")
check(webHeaders["Referer"] == IosGooglevideoLoader.musicReferer, "WEB_REMIX Referer")

let visionHeaders = IosGooglevideoLoader.headersForGooglevideoUrl(
    "https://rr1---sn.googlevideo.com/videoplayback?c=VISIONOS&itag=140"
)
check(visionHeaders["User-Agent"] == IosGooglevideoLoader.visionOsUserAgent, "VISIONOS UA")
check(visionHeaders["Origin"] == nil, "VISIONOS no Origin")

let defaultHeaders = IosGooglevideoLoader.headersForGooglevideoUrl(
    "https://rr1---sn.googlevideo.com/videoplayback?itag=140"
)
check(defaultHeaders["User-Agent"] == IosGooglevideoLoader.defaultUserAgent, "default UA")

check(IosGooglevideoLoader.parseContentRangeTotal("bytes 0-1048575/5242880") == 5242880, "valid Content-Range")
check(IosGooglevideoLoader.parseContentRangeTotal("bytes 0-100/*") == nil, "unknown total Content-Range")
check(IosGooglevideoLoader.parseContentRangeTotal("invalid") == nil, "invalid Content-Range")
#endif

// 5. IosStreamPeqProcessor (32-band RBJ biquad math for YouTube Music streams)
let peq = IosStreamPeqProcessor()
var flatBuf: [Float] = [0.25, -0.5, 0.75, -0.25]
flatBuf.withUnsafeMutableBufferPointer { ptr in
    peq.processChannel(ptr.baseAddress!, frameCount: 4, channel: 0, totalChannels: 1, sampleRate: 48_000)
}
check(flatBuf == [0.25, -0.5, 0.75, -0.25], "disabled PEQ leaves samples untouched")

// +6 dB preamp roughly doubles amplitude (clamped to [-1, 1])
peq.update(config: IosStreamPeqConfig(enabled: true, preampDb: 6.0206, bands: []))
var gainBuf: [Float] = [0.2, -0.2, 0.8, -0.8]
gainBuf.withUnsafeMutableBufferPointer { ptr in
    peq.processChannel(ptr.baseAddress!, frameCount: 4, channel: 0, totalChannels: 1, sampleRate: 48_000)
}
check(abs(gainBuf[0] - 0.4) < 0.01, "preamp +6 dB doubles small positive sample (got \(gainBuf[0]))")
check(abs(gainBuf[1] + 0.4) < 0.01, "preamp +6 dB doubles small negative sample (got \(gainBuf[1]))")
check(gainBuf[2] == 1.0 && gainBuf[3] == -1.0, "preamp clamps output to [-1, 1]")

// Peaking +6 dB at 1 kHz boosts a 1 kHz sine wave; a band above Nyquist is skipped cleanly
peq.update(config: IosStreamPeqConfig(
    enabled: true,
    preampDb: 0.0,
    bands: [
        IosStreamPeqBand(enabled: true, filterType: .pk, freq: 1_000, gain: 6.0, q: 1.0),
        IosStreamPeqBand(enabled: true, filterType: .pk, freq: 24_000, gain: 12.0, q: 1.0),
    ]
))
let fs = 48_000.0
var sine = (0..<480).map { i -> Float in
    Float(0.25 * sin(2.0 * Double.pi * 1_000.0 * Double(i) / fs))
}
let rmsIn = sqrt(sine.suffix(240).reduce(0.0) { $0 + Double($1 * $1) } / 240.0)
sine.withUnsafeMutableBufferPointer { ptr in
    peq.processChannel(ptr.baseAddress!, frameCount: 480, channel: 0, totalChannels: 1, sampleRate: fs)
}
let rmsOut = sqrt(sine.suffix(240).reduce(0.0) { $0 + Double($1 * $1) } / 240.0)
let ratioDb = 20.0 * log10(rmsOut / rmsIn)
check(ratioDb > 5.0 && ratioDb < 7.0, "1 kHz +6 dB peaking band boosts ~6 dB (got \(ratioDb) dB)")

// Interleaved stereo keeps left and right channels independent
let stereoPeq = IosStreamPeqProcessor()
stereoPeq.update(config: IosStreamPeqConfig(enabled: true, preampDb: -6.0206, bands: []))
var stereoBuf: [Float] = [0.8, 0.0, 0.4, -0.4]
stereoBuf.withUnsafeMutableBufferPointer { ptr in
    stereoPeq.processInterleaved(ptr.baseAddress!, frameCount: 2, channels: 2, sampleRate: 48_000)
}
check(abs(stereoBuf[0] - 0.4) < 0.01 && abs(stereoBuf[1]) < 1e-6, "interleaved stereo preserves channel separation")
check(abs(stereoBuf[2] - 0.2) < 0.01 && abs(stereoBuf[3] + 0.2) < 0.01, "interleaved stereo scales both channels")

// 6. IosStreamTempBuffer (full-track audio buffering & next-track preloading)
check(
    IosStreamTempBuffer.cachedReadEnd(offset: 0, requestedEnd: 65536, contiguousBytes: 1_048_576, maxChunkBytes: 1_048_576) == 65536,
    "cachedReadEnd clamps to requestedEnd"
)
check(
    IosStreamTempBuffer.cachedReadEnd(offset: 500_000, requestedEnd: nil, contiguousBytes: 1_048_576, maxChunkBytes: 1_048_576) == 1_048_576,
    "cachedReadEnd clamps to contiguous frontier"
)
check(
    IosStreamTempBuffer.contiguousAppendSliceStart(chunkOffset: 0, chunkLength: 1024, contiguousBytes: 0) == 0,
    "contiguousAppendSliceStart cold start"
)
check(
    IosStreamTempBuffer.contiguousAppendSliceStart(chunkOffset: 512, chunkLength: 1024, contiguousBytes: 1024) == 512,
    "contiguousAppendSliceStart overlapping advance"
)
check(
    IosStreamTempBuffer.contiguousAppendSliceStart(chunkOffset: 2048, chunkLength: 1024, contiguousBytes: 1024) == nil,
    "contiguousAppendSliceStart ignores non-contiguous gap"
)
check(
    IosStreamTempBuffer.contiguousAppendSliceStart(chunkOffset: 0, chunkLength: 512, contiguousBytes: 1024) == nil,
    "contiguousAppendSliceStart ignores already-cached chunk"
)

let tmpBufDir = FileManager.default.temporaryDirectory
    .appendingPathComponent("azurose-test-buf-\(UUID().uuidString)", isDirectory: true)
let streamBuf = IosStreamTempBuffer(baseDirectory: tmpBufDir, maxBytes: 1024)
check(!streamBuf.append(offset: 0, data: Data("hello ".utf8), totalLength: 11), "partial write not complete yet")
check(streamBuf.contiguousBytes == 6, "contiguousBytes updated after first chunk")
// Overlapping chunk advances smoothly to completion
check(streamBuf.append(offset: 4, data: Data("o world".utf8), totalLength: 11), "overlapping chunk reaches completion")
check(streamBuf.contiguousBytes == 11, "contiguousBytes equals totalLength")
let readBack = streamBuf.readPrefix(offset: 0, requestedEnd: 11, maxChunkBytes: 64)
check(readBack == Data("hello world".utf8), "readPrefix returns intact cached bytes")
let sliced = streamBuf.readPrefix(offset: 6, requestedEnd: 11, maxChunkBytes: 64)
check(sliced == Data("world".utf8), "readPrefix supports random-access seek reads")
streamBuf.closeAndRemove()
check(streamBuf.readPrefix(offset: 0, requestedEnd: 5, maxChunkBytes: 64) == nil, "closed buffer returns nil")

// RAM-to-disk spill boundary (>256 KiB) with non-zero Data slice startIndex
let spillLen = Int(IosStreamTempBuffer.ramHeadBytes) + 4096
let spillBuf = IosStreamTempBuffer(baseDirectory: tmpBufDir, maxBytes: Int64(spillLen + 1024))
let padded = Data([0xAA, 0xBB]) + Data(repeating: 0x33, count: Int(IosStreamTempBuffer.ramHeadBytes) - 10)
let nonZeroSlice = padded.dropFirst(2)
check(!spillBuf.append(offset: 0, data: nonZeroSlice, totalLength: Int64(spillLen)), "RAM head partial slice")
let bridgeChunk = Data([0xFF]) + Data(repeating: 0x44, count: 4106)
check(
    spillBuf.append(
        offset: Int64(nonZeroSlice.count),
        data: bridgeChunk.dropFirst(1),
        totalLength: Int64(spillLen)
    ),
    "chunk straddling 256 KiB RAM->disk boundary completes buffer"
)
check(spillBuf.contiguousBytes == Int64(spillLen), "contiguousBytes matches spilled totalLength")
let headTail = spillBuf.readPrefix(
    offset: IosStreamTempBuffer.ramHeadBytes - 4,
    requestedEnd: IosStreamTempBuffer.ramHeadBytes + 4,
    maxChunkBytes: 64
)
check(headTail == Data(repeating: 0x44, count: 4), "RAM read clamps cleanly at ramHeadBytes boundary")
let diskHead = spillBuf.readPrefix(
    offset: IosStreamTempBuffer.ramHeadBytes,
    requestedEnd: Int64(spillLen),
    maxChunkBytes: 4096
)
check(diskHead == Data(repeating: 0x44, count: 4096), "disk spill bytes read back intact")
spillBuf.closeAndRemove()
try? FileManager.default.removeItem(at: tmpBufDir)

// 7. IosStreamRangeCursor (handing on body bytes while they download)
var partial = IosStreamRangeCursor(start: 100, statusCode: 206)
check(!partial.deliveredAny, "206 cursor starts without progress")
let firstPart = partial.take(Data([1, 2, 3]))
check(firstPart?.offset == 100 && firstPart?.bytes == Data([1, 2, 3]), "206 body starts at the requested offset")
let secondPart = partial.take(Data([4]))
check(secondPart?.offset == 103 && partial.next == 104 && partial.deliveredAny, "206 cursor advances")
var whole = IosStreamRangeCursor(start: 5, statusCode: 200)
check(whole.take(Data([0, 1, 2])) == nil, "200 body before the requested offset is dropped")
let trimmed = whole.take(Data([9, 9, 3, 4, 5, 6, 7]).dropFirst(2))
check(trimmed?.offset == 5 && trimmed?.bytes == Data([5, 6, 7]) && whole.next == 8, "200 body is trimmed to the requested offset")

if failures > 0 {
    fputs("Swift logic tests failed: \(failures) failure(s)\n", stderr)
    exit(1)
}
print("Swift logic tests passed.")
SWIFT

if [[ "$HAS_GV" == "1" ]]; then
    swiftc -DHAS_GOOGLEVIDEO \
        "$WORK_DIR/Stubs.swift" \
        "$CLASSES/IosDiagnostics.swift" \
        "$CLASSES/IosMusicImport.swift" \
        "$CLASSES/IosYtmSignIn.swift" \
        "$CLASSES/IosStreamPeqTap.swift" \
        "$CLASSES/IosStreamTempBuffer.swift" \
        "$CLASSES/IosStreamRangeCursor.swift" \
        "${EXTRA_SOURCES[@]}" \
        "$WORK_DIR/main.swift" \
        -o "$WORK_DIR/swift-logic-tests"
else
    swiftc \
        "$WORK_DIR/OsShim.swift" \
        "$WORK_DIR/Stubs.swift" \
        "$WORK_DIR/IosDiagnostics.swift" \
        "$CLASSES/IosMusicImport.swift" \
        "$WORK_DIR/IosYtmSignIn.swift" \
        "$CLASSES/IosStreamPeqTap.swift" \
        "$CLASSES/IosStreamTempBuffer.swift" \
        "$CLASSES/IosStreamRangeCursor.swift" \
        "$WORK_DIR/main.swift" \
        -o "$WORK_DIR/swift-logic-tests"
fi

"$WORK_DIR/swift-logic-tests"
