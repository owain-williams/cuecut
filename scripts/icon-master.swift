// Renders a square icon master from a square source image.
//
//   swift icon-master.swift <src.png> <out.png> <size> <inset-fraction> <corner-fraction> [shadow]
//
// * inset-fraction:  empty margin on each side, as a fraction of <size>
//                    (macOS Big Sur+ grid: 100/1024 ≈ 0.0977).
// * corner-fraction: corner radius as a fraction of the visible tile
//                    (macOS grid: 185.4/824 ≈ 0.225).
// * shadow:          pass "shadow" to add the soft drop shadow macOS icons use.
//
// Uses only CoreGraphics/ImageIO, so it runs on any Mac with the Xcode CLT.
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

let args = CommandLine.arguments
guard args.count >= 6,
      let size = Int(args[3]),
      let inset = Double(args[4]),
      let cornerFraction = Double(args[5])
else {
    FileHandle.standardError.write("usage: icon-master.swift <src> <out> <size> <inset> <corner> [shadow]\n".data(using: .utf8)!)
    exit(2)
}
let withShadow = args.count > 6 && args[6] == "shadow"

guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: args[1]) as CFURL, nil),
      let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
else {
    FileHandle.standardError.write("cannot read \(args[1])\n".data(using: .utf8)!)
    exit(1)
}

let space = CGColorSpace(name: CGColorSpace.sRGB)!
guard let ctx = CGContext(
    data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
    space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
) else { exit(1) }
ctx.interpolationQuality = .high

let s = Double(size)
let tile = CGRect(x: s * inset, y: s * inset, width: s * (1 - 2 * inset), height: s * (1 - 2 * inset))
let radius = tile.width * cornerFraction
let path = CGPath(roundedRect: tile, cornerWidth: radius, cornerHeight: radius, transform: nil)

if withShadow {
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -s * 0.01), blur: s * 0.03,
                  color: CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 0.35))
    ctx.addPath(path)
    ctx.setFillColor(CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1))
    ctx.fillPath()
    ctx.restoreGState()
}

ctx.addPath(path)
ctx.clip()
ctx.draw(image, in: tile)

guard let out = ctx.makeImage(),
      let dest = CGImageDestinationCreateWithURL(
          URL(fileURLWithPath: args[2]) as CFURL, UTType.png.identifier as CFString, 1, nil)
else { exit(1) }
CGImageDestinationAddImage(dest, out, nil)
guard CGImageDestinationFinalize(dest) else { exit(1) }
