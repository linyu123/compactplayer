// macOS AVFoundation reference. The output is an sRGB image, not a QuickTime screenshot.
import AVFoundation
import AppKit

let args = CommandLine.arguments
if args.count != 4 {
    fputs("Usage: swift export-system-frame.swift video seconds output.png\n", stderr)
    exit(1)
}
let seconds = Double(args[2])!
let asset = AVURLAsset(url: URL(fileURLWithPath: args[1]))
let generator = AVAssetImageGenerator(asset: asset)
generator.requestedTimeToleranceBefore = .zero
generator.requestedTimeToleranceAfter = .zero
generator.appliesPreferredTrackTransform = true
// Ask inside the frame interval to avoid choosing the preceding frame at a boundary.
var actual = CMTime.zero
let image = try generator.copyCGImage(at: CMTime(seconds: seconds, preferredTimescale: 30000), actualTime: &actual)
let space = CGColorSpace(name: CGColorSpace.sRGB)!
let context = CGContext(data: nil, width: 960, height: 540, bitsPerComponent: 8,
    bytesPerRow: 960 * 4, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
context.interpolationQuality = .high
context.draw(image, in: CGRect(x: 0, y: 0, width: 960, height: 540))
let bitmap = NSBitmapImageRep(cgImage: context.makeImage()!)
try bitmap.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: args[3]))
print("actual_time=\(CMTimeGetSeconds(actual)); source_space=\(String(describing: image.colorSpace)); output=sRGB")
