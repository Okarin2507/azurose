import AVFoundation
import CoreMedia
import CoreVideo
import Dispatch
import Flutter
import Foundation
import QuartzCore

/// WP10.4 (iOS): feeds `AVPlayerItemVideoOutput` frames into Flutter's `Texture` widget on the
/// `dev.okarin.azurose/video` channel, matching `AndroidVideoTextureChannel.kt`.
///
/// Zero idle overhead: no `FlutterTexture`, no `AVPlayerItemVideoOutput` and no `CADisplayLink`
/// exist until Dart calls `attach` (only while the full player shows a music video), and all of
/// them are released immediately on `detach`.
final class IosVideoTextureChannel: NSObject, FlutterTexture, @unchecked Sendable {
    static let channelName = "dev.okarin.azurose/video"

    private weak var textureRegistry: FlutterTextureRegistry?
    private weak var backend: AzuroseIosBackend?
    private var channel: FlutterMethodChannel?

    private let bufferLock = NSLock()
    private var latestPixelBuffer: CVPixelBuffer?
    private var textureId: Int64?
    private var videoOutput: AVPlayerItemVideoOutput?
    private weak var attachedItem: AVPlayerItem?
    private var displayLink: CADisplayLink?
    private var lastReportedWidth: Int = 0
    private var lastReportedHeight: Int = 0

    init(
        messenger: FlutterBinaryMessenger,
        textureRegistry: FlutterTextureRegistry,
        backend: AzuroseIosBackend
    ) {
        self.textureRegistry = textureRegistry
        self.backend = backend
        super.init()
        let ch = FlutterMethodChannel(name: Self.channelName, binaryMessenger: messenger)
        ch.setMethodCallHandler { [weak self] call, result in
            self?.handle(call, result: result)
        }
        self.channel = ch
    }

    func dispose() {
        DispatchQueue.main.async { [weak self] in
            self?.detachTextureOnMain()
            self?.channel?.setMethodCallHandler(nil)
            self?.channel = nil
        }
    }

    /// Called by `AzuroseIosBackend` / `IosStreamPlayer` whenever the active video `AVPlayerItem`
    /// changes (or becomes nil when video stops).
    func bindPlayerItem(_ item: AVPlayerItem?) {
        DispatchQueue.main.async { [weak self] in
            self?.bindPlayerItemOnMain(item)
        }
    }

    // MARK: - MethodChannel

    private func handle(_ call: FlutterMethodCall, result: @escaping FlutterResult) {
        switch call.method {
        case "attach":
            DispatchQueue.main.async { [weak self] in
                guard let self = self else {
                    result(FlutterError(code: "disposed", message: "Video channel disposed", details: nil))
                    return
                }
                if let existing = self.textureId {
                    result(existing)
                    return
                }
                guard let registry = self.textureRegistry else {
                    result(FlutterError(code: "no_registry", message: "No Flutter texture registry", details: nil))
                    return
                }
                let id = registry.register(self)
                self.textureId = id
                self.backend?.setVideoTextureAttached(true)
                self.startDisplayLinkOnMain()
                result(id)
            }
        case "setSize":
            // AVPlayerItemVideoOutput delivers the stream's native pixel buffer dimensions; Flutter
            // scales the Texture widget on the GPU, so setSize is a no-op here.
            result(nil)
        case "detach":
            DispatchQueue.main.async { [weak self] in
                self?.detachTextureOnMain()
                result(nil)
            }
        default:
            result(FlutterMethodNotImplemented)
        }
    }

    // MARK: - Main-thread texture lifecycle

    private func bindPlayerItemOnMain(_ item: AVPlayerItem?) {
        if let previousItem = attachedItem, let previousOutput = videoOutput {
            previousItem.remove(previousOutput)
        }
        attachedItem = nil
        videoOutput = nil
        lastReportedWidth = 0
        lastReportedHeight = 0
        clearPixelBuffer()

        guard let item else { return }
        let attrs: [String: Any] = [
            kCVPixelBufferPixelFormatTypeKey as String: Int(kCVPixelFormatType_32BGRA),
        ]
        let output = AVPlayerItemVideoOutput(pixelBufferAttributes: attrs)
        item.add(output)
        attachedItem = item
        videoOutput = output
        if textureId != nil {
            startDisplayLinkOnMain()
        }
    }

    private func startDisplayLinkOnMain() {
        guard displayLink == nil, textureId != nil else { return }
        let link = CADisplayLink(target: self, selector: #selector(onDisplayLink(_:)))
        link.add(to: .main, forMode: .common)
        displayLink = link
    }

    private func stopDisplayLinkOnMain() {
        displayLink?.invalidate()
        displayLink = nil
    }

    private func detachTextureOnMain() {
        stopDisplayLinkOnMain()
        backend?.setVideoTextureAttached(false)
        if let item = attachedItem, let output = videoOutput {
            item.remove(output)
        }
        attachedItem = nil
        videoOutput = nil
        lastReportedWidth = 0
        lastReportedHeight = 0
        clearPixelBuffer()
        if let id = textureId {
            textureId = nil
            textureRegistry?.unregisterTexture(id)
        }
    }

    @objc private func onDisplayLink(_ link: CADisplayLink) {
        guard let id = textureId,
              let output = videoOutput
        else { return }
        let nextVSync = link.timestamp + link.duration
        let itemTime = output.itemTime(forHostTime: nextVSync)
        guard itemTime.isValid && output.hasNewPixelBuffer(forItemTime: itemTime) else {
            return
        }
        var presentationTime = CMTime.zero
        guard let buffer = output.copyPixelBuffer(
            forItemTime: itemTime,
            itemTimeForDisplay: &presentationTime
        ) else {
            return
        }
        bufferLock.lock()
        latestPixelBuffer = buffer
        bufferLock.unlock()
        let width = CVPixelBufferGetWidth(buffer)
        let height = CVPixelBufferGetHeight(buffer)
        if width > 0 && height > 0 && (width != lastReportedWidth || height != lastReportedHeight) {
            lastReportedWidth = width
            lastReportedHeight = height
            channel?.invokeMethod("frameMetrics", arguments: ["width": width, "height": height])
        }
        textureRegistry?.textureFrameAvailable(id)
    }

    private func clearPixelBuffer() {
        bufferLock.lock()
        latestPixelBuffer = nil
        bufferLock.unlock()
    }

    // MARK: - FlutterTexture

    func copyPixelBuffer() -> Unmanaged<CVPixelBuffer>? {
        bufferLock.lock()
        defer { bufferLock.unlock() }
        guard let buffer = latestPixelBuffer else { return nil }
        return Unmanaged.passRetained(buffer)
    }
}
