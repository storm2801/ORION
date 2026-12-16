// Renders a macOS-style rounded app icon from a square source image.
// Usage: swift scripts/make-icon.swift <input.png> <output.png>
import AppKit
import CoreGraphics
import Foundation

let args = CommandLine.arguments
guard args.count == 3 else {
    fputs("usage: make-icon.swift <input.png> <output.png>\n", stderr)
    exit(2)
}

let input = URL(fileURLWithPath: args[1])
let output = URL(fileURLWithPath: args[2])

guard let src = NSImage(contentsOf: input) else {
    fputs("cannot read \(input.path)\n", stderr)
    exit(1)
}
guard let cg = src.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
    fputs("cannot decode image\n", stderr)
    exit(1)
}

let size = 1024
let colorSpace = CGColorSpaceCreateDeviceRGB()
guard let ctx = CGContext(
    data: nil,
    width: size,
    height: size,
    bitsPerComponent: 8,
    bytesPerRow: 0,
    space: colorSpace,
    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
) else {
    fputs("cannot create bitmap context\n", stderr)
    exit(1)
}

let rect = CGRect(x: 0, y: 0, width: size, height: size)
let radius = CGFloat(size) * 0.2237 // macOS Big Sur icon corner ratio
let rounded = CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil)
ctx.addPath(rounded)
ctx.clip()
ctx.interpolationQuality = .high
ctx.draw(cg, in: rect)

guard let out = ctx.makeImage() else {
    fputs("cannot render icon\n", stderr)
    exit(1)
}
let rep = NSBitmapImageRep(cgImage: out)
guard let png = rep.representation(using: .png, properties: [:]) else {
    fputs("cannot encode png\n", stderr)
    exit(1)
}
do {
    try png.write(to: output)
} catch {
    fputs("cannot write \(output.path): \(error)\n", stderr)
    exit(1)
}
