import AppKit
import ScreenCaptureKit
import CoreMedia
import CoreGraphics

final class Frames: NSObject, SCStreamOutput {
    func stream(_ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer,
                of type: SCStreamOutputType) {
        guard let attachments = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false)
                as? [[SCStreamFrameInfo: Any]],
              let status = attachments.first?[.status] as? Int,
              status == SCFrameStatus.complete.rawValue,
              let image = sample.imageBuffer,
              CVPixelBufferGetWidth(image) == 1440, CVPixelBufferGetHeight(image) == 865,
              CVPixelBufferGetPixelFormatType(image) == kCVPixelFormatType_32BGRA else { return }
        guard CVPixelBufferLockBaseAddress(image, .readOnly) == kCVReturnSuccess else { return }
        defer { CVPixelBufferUnlockBaseAddress(image, .readOnly) }
        guard let base = CVPixelBufferGetBaseAddress(image) else { return }
        let stride = CVPixelBufferGetBytesPerRow(image)
        var hash: UInt64 = 0
        for y in Swift.stride(from: 150, to: 750, by: 3) {
            for x in Swift.stride(from: 1040, to: 1210, by: 3) {
                let color = base.load(fromByteOffset: y * stride + x * 4, as: UInt32.self)
                hash = (hash &* 31) &+ UInt64(color)
            }
        }
        print(sample.presentationTimeStamp.seconds, hash)
    }
}

@main
struct Capture {
    static func main() async throws {
        _ = NSApplication.shared
        guard CGPreflightScreenCaptureAccess(), CommandLine.arguments.count == 2,
              let pid = Int32(CommandLine.arguments[1]) else {
            throw CocoaError(.fileReadNoPermission)
        }
        let content = try await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true)
        guard let window = content.windows.first(where: {
            $0.owningApplication?.processID == pid && $0.windowLayer == 0 && $0.frame.width == 1440
        }) else { throw CocoaError(.fileNoSuchFile) }
        let filter = SCContentFilter(desktopIndependentWindow: window)
        let config = SCStreamConfiguration()
        config.width = 1440
        config.height = 865
        config.showsCursor = false
        config.pixelFormat = kCVPixelFormatType_32BGRA
        config.minimumFrameInterval = CMTime(value: 1, timescale: 120)
        config.queueDepth = 5
        let stream = SCStream(filter: filter, configuration: config, delegate: nil)
        let frames = Frames()
        try stream.addStreamOutput(frames, type: .screen, sampleHandlerQueue: DispatchQueue(label: "changes"))
        try await stream.startCapture()
        try await Task.sleep(nanoseconds: 5_000_000_000)
        try await stream.stopCapture()
        withExtendedLifetime(frames) {}
    }
}
