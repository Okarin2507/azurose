import Dispatch
import Foundation
import os

private let log = Logger(subsystem: "dev.okarin.azurose", category: "ios-diagnostics")

/// A small event log in the Files-visible `Documents/` folder.
///
/// Sideloaded builds are debugged without a Mac and `Application Support` is out of the user's
/// reach, so import problems are written where the Files app can open them. The file also makes
/// the folder show up in Files at all: iOS hides an app's folder while it is empty.
///
/// Entries never contain file names, folder names or paths.
enum IosDiagnostics {
    static let fileName = "azurose-ios-log.txt"

    /// A log that grew past this size is started over at the next launch.
    private static let maxBytes = 64 * 1024
    private static let queue = DispatchQueue(
        label: "dev.okarin.azurose.ios-diagnostics",
        qos: .utility
    )

    /// Writes the launch header.
    static func start() {
        let info = Bundle.main.infoDictionary
        let version = info?["CFBundleShortVersionString"] as? String ?? "?"
        let build = info?["CFBundleVersion"] as? String ?? "?"
        let renamed = Bundle.main.bundleIdentifier != "dev.okarin.azurose"
        queue.async {
            if let url = fileURL(),
               let size = (try? FileManager.default.attributesOfItem(atPath: url.path))?[.size] as? Int,
               size > maxBytes
            {
                try? FileManager.default.removeItem(at: url)
            }
        }
        note(
            "--- Azurose \(version) (\(build)), iOS \(ProcessInfo.processInfo.operatingSystemVersionString), "
                + "\(deviceModel()), bundle ID \(renamed ? "changed by the signing tool" : "unchanged")"
        )
        let profile = Bundle.main.url(forResource: "embedded", withExtension: "mobileprovision")
            .flatMap { try? Data(contentsOf: $0) }
        note("signing: \(describeSigning(profile: profile, bundleId: Bundle.main.bundleIdentifier))")
    }

    /// Whether the provisioning profile was made for this app. A sideloaded app signed with another
    /// app's profile looks fine, but the iOS file picker hands it nothing. No ID is written.
    static func describeSigning(profile: Data?, bundleId: String?) -> String {
        guard let profile,
              let start = profile.range(of: Data("<?xml".utf8)),
              let end = profile.range(of: Data("</plist>".utf8), in: start.upperBound..<profile.endIndex),
              let plist = try? PropertyListSerialization.propertyList(
                  from: profile.subdata(in: start.lowerBound..<end.upperBound),
                  format: nil
              ) as? [String: Any],
              let entitlements = plist["Entitlements"] as? [String: Any],
              let appId = entitlements["application-identifier"] as? String,
              let dot = appId.firstIndex(of: "."),
              let bundleId
        else { return "no readable provisioning profile" }
        let signed = appId[appId.index(after: dot)...]
        if signed == bundleId { return "profile made for this bundle ID" }
        if signed.hasSuffix("*"), bundleId.hasPrefix(signed.dropLast()) { return "wildcard profile" }
        return "profile made for another app ID, the file picker may return nothing"
    }

    static func note(_ message: String) {
        log.info("\(message, privacy: .public)")
        let now = Date()
        queue.async {
            append("\(ISO8601DateFormatter().string(from: now)) \(message)\n")
        }
    }

    /// Reads the current diagnostics log after waiting for any pending writes. Never contains file
    /// names, folder names or paths.
    static func readLog() -> String {
        queue.sync {
            guard let url = fileURL(),
                  let data = try? Data(contentsOf: url),
                  let text = String(data: data, encoding: .utf8)
            else { return "" }
            return text
        }
    }

    /// The part of `error` that names no file.
    static func describe(_ error: Error) -> String {
        let nsError = error as NSError
        return "\(nsError.domain) \(nsError.code)"
    }

    private static func fileURL() -> URL? {
        FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first?
            .appendingPathComponent(fileName)
    }

    private static func append(_ line: String) {
        guard let url = fileURL() else { return }
        let data = Data(line.utf8)
        guard let handle = try? FileHandle(forWritingTo: url) else {
            try? data.write(to: url)
            return
        }
        defer { try? handle.close() }
        _ = try? handle.seekToEnd()
        try? handle.write(contentsOf: data)
    }

    private static func deviceModel() -> String {
        var system = utsname()
        uname(&system)
        return withUnsafeBytes(of: system.machine) { bytes in
            String(decoding: bytes.prefix { $0 != 0 }, as: UTF8.self)
        }
    }
}
