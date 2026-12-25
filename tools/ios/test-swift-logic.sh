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
SWIFT

EXTRA_SOURCES=()
if [[ "$(uname -s)" == "Darwin" ]]; then
    EXTRA_SOURCES+=("$CLASSES/IosGooglevideoLoader.swift")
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

cat > "$WORK_DIR/main.swift" <<SWIFT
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

// 2. IosMusicImport.numbered
check(IosMusicImport.numbered("song.flac", 2) == "song 2.flac", "numbered with ext")
check(IosMusicImport.numbered("track", 3) == "track 3", "numbered without ext")

// 3. IosYtmSignInPolicy
check(IosYtmSignInPolicy.isHttpsNavigable("https"), "https allowed")
check(IosYtmSignInPolicy.isHttpsNavigable("HTTPS"), "HTTPS allowed")
check(!IosYtmSignInPolicy.isHttpsNavigable("http"), "http blocked")
check(!IosYtmSignInPolicy.isHttpsNavigable("youtube"), "custom scheme blocked")
check(!IosYtmSignInPolicy.isHttpsNavigable(nil), "nil scheme blocked")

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
check(IosYtmSignInPolicy.hasSignedInCookie(header), "SAPISID detected")
check(IosYtmSignInPolicy.hasSignedInCookie("foo=1; __Secure-3PAPISID=xyz"), "__Secure-3PAPISID detected")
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
        "$WORK_DIR/main.swift" \
        -o "$WORK_DIR/swift-logic-tests"
fi

"$WORK_DIR/swift-logic-tests"
