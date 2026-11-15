// The cuecut mark, drawn from geometry so every export matches.
//
//   swift brand-mark.swift svg  <out.svg>          monochrome mark for the app UI
//   swift brand-mark.swift icon <out.png> [size]   app icon artwork (full-bleed square)
//
// The mark is a solid circle with a band rising to the right cut out of it. The
// band runs off the disc at the lower left and upper right, and two slanted bars
// split it into three slices ("///"). The band's top-left and bottom-right
// corners are rounded.
//
// * svg:  geometry in a 100x100 box, no fill colour. The slices are a mask, so
//         they show whatever sits behind the mark. GPUI's `svg()` tints the disc
//         with the current text colour.
// * icon: near-black tile, cream disc, near-black slices, as on the brand sheet.
//         `icon-master.swift` adds the rounded tile and margins.
//
// Uses only CoreGraphics/ImageIO, so it runs on any Mac with the Xcode CLT.
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

// MARK: geometry (100x100 box, y down)

let lean = 0.31           // slice edges: x moves right by this much per unit up
let slope = -0.33         // band edges rise to the right
let bandBottom = (y: 79.0, x: 12.7)  // a point on the band's bottom edge
let bandTop = (y: 36.5, x: 29.0)     // a point on the band's top edge
/// Slice columns, as x where each slice edge crosses y = 50. The gaps are the bars.
let columns: [(Double, Double)] = [(19.5, 40), (47, 63), (70, 90)]
let bigCorner = 7.0       // band's top-left and bottom-right corners
let smallCorner = 0.9     // every other corner, just enough to soften it

/// Where a slice edge (x = c at y = 50) meets a band edge.
func meet(_ c: Double, _ edge: (y: Double, x: Double)) -> CGPoint {
    let x = (c + lean * (50 - edge.y + slope * edge.x)) / (1 + lean * slope)
    return CGPoint(x: x, y: edge.y + slope * (x - edge.x))
}

/// A closed polygon with each corner rounded by its own radius.
func rounded(_ pts: [CGPoint], _ radii: [Double]) -> CGPath {
    let path = CGMutablePath()
    let n = pts.count
    let mid = CGPoint(x: (pts[n - 1].x + pts[0].x) / 2, y: (pts[n - 1].y + pts[0].y) / 2)
    path.move(to: mid)
    for i in 0..<n {
        path.addArc(tangent1End: pts[i], tangent2End: pts[(i + 1) % n], radius: radii[i])
    }
    path.closeSubpath()
    return path
}

func slices() -> [CGPath] {
    columns.enumerated().map { i, col in
        let (a, b) = col
        // bottom-left, bottom-right, top-right, top-left
        let pts = [meet(a, bandBottom), meet(b, bandBottom), meet(b, bandTop), meet(a, bandTop)]
        var radii = [smallCorner, smallCorner, smallCorner, smallCorner]
        if i == 0 { radii[3] = bigCorner }
        if i == columns.count - 1 { radii[1] = bigCorner }
        return rounded(pts, radii)
    }
}

// MARK: SVG

func svgPathData(_ path: CGPath) -> String {
    var d = ""
    func f(_ v: CGFloat) -> String { String(format: "%.2f", Double(v)) }
    path.applyWithBlock { el in
        let p = el.pointee.points
        switch el.pointee.type {
        case .moveToPoint: d += "M\(f(p[0].x)) \(f(p[0].y))"
        case .addLineToPoint: d += "L\(f(p[0].x)) \(f(p[0].y))"
        case .addQuadCurveToPoint: d += "Q\(f(p[0].x)) \(f(p[0].y)) \(f(p[1].x)) \(f(p[1].y))"
        case .addCurveToPoint:
            d += "C\(f(p[0].x)) \(f(p[0].y)) \(f(p[1].x)) \(f(p[1].y)) \(f(p[2].x)) \(f(p[2].y))"
        case .closeSubpath: d += "Z"
        @unknown default: break
        }
    }
    return d
}

func writeSVG(to out: String) throws {
    let d = slices().map(svgPathData).joined()
    let svg = """
    <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">\
    <defs><mask id="cut"><rect width="100" height="100" fill="#fff"/>\
    <path fill="#000" d="\(d)"/></mask></defs>\
    <circle cx="50" cy="50" r="50" mask="url(#cut)"/></svg>

    """
    try svg.write(toFile: out, atomically: true, encoding: .utf8)
}

// MARK: icon

func rgb(_ hex: UInt32) -> CGColor {
    CGColor(srgbRed: Double((hex >> 16) & 0xFF) / 255, green: Double((hex >> 8) & 0xFF) / 255,
            blue: Double(hex & 0xFF) / 255, alpha: 1)
}

func writeIcon(to out: String, size: Int) -> Bool {
    let space = CGColorSpace(name: CGColorSpace.sRGB)!
    guard let ctx = CGContext(
        data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
        space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
    ) else { return false }
    let s = Double(size)
    let ink: UInt32 = 0x120F0E   // theme.rs INK
    let cream: UInt32 = 0xF8EAD3 // brand sheet cream

    ctx.setFillColor(rgb(ink))
    ctx.fill(CGRect(x: 0, y: 0, width: s, height: s))

    // The disc fills 72% of the artwork, as on the brand sheet's app icon.
    let scale = s * 0.72 / 100
    ctx.translateBy(x: s * 0.14, y: s * 0.86)
    ctx.scaleBy(x: scale, y: -scale) // geometry is y-down
    ctx.setFillColor(rgb(cream))
    ctx.fillEllipse(in: CGRect(x: 0, y: 0, width: 100, height: 100))
    // Slices outside the disc land on the same-coloured tile, so no clip needed.
    ctx.setFillColor(rgb(ink))
    for p in slices() { ctx.addPath(p) }
    ctx.fillPath()

    guard let image = ctx.makeImage(),
          let dest = CGImageDestinationCreateWithURL(
              URL(fileURLWithPath: out) as CFURL, UTType.png.identifier as CFString, 1, nil)
    else { return false }
    CGImageDestinationAddImage(dest, image, nil)
    return CGImageDestinationFinalize(dest)
}

// MARK: main

let args = CommandLine.arguments
switch (args.count > 2 ? args[1] : "", args.count > 2 ? args[2] : "") {
case ("svg", let out):
    do { try writeSVG(to: out) } catch {
        FileHandle.standardError.write("cannot write \(out): \(error)\n".data(using: .utf8)!)
        exit(1)
    }
case ("icon", let out):
    let size = args.count > 3 ? Int(args[3]) ?? 1500 : 1500
    if !writeIcon(to: out, size: size) { exit(1) }
default:
    FileHandle.standardError.write("usage: brand-mark.swift svg <out.svg> | icon <out.png> [size]\n".data(using: .utf8)!)
    exit(2)
}
