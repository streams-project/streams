import CoreGraphics
import Foundation

/// The colour a billboard's picture throws on the page: the strongest family of hues in it,
/// quietened, and brought to one level of light. `pixels` is four bytes each. One rule in three
/// places, held to the same examples: `apps/web/src/surfaces/glow.rs`, the desktop window's painter
/// and the Mac app.
public func artGlow(_ pixels: [UInt8]) -> (red: Int, green: Int, blue: Int)? {
    var hues = [[Double]](repeating: [0, 0, 0, 0], count: 12)
    var sum = [0.0, 0.0, 0.0]
    let count = pixels.count / 4
    guard count > 0 else { return nil }
    for i in 0..<count {
        let c = (0..<3).map { Double(pixels[i * 4 + $0]) / 255 }
        for k in 0..<3 { sum[k] += c[k] }
        let most = c.max()!, colour = most - c.min()!
        guard colour > 0 else { continue }
        var sixth: Double
        if most == c[0] {
            sixth = (c[1] - c[2]) / colour
            if sixth < 0 { sixth += 6 }
        } else if most == c[1] {
            sixth = (c[2] - c[0]) / colour + 2
        } else {
            sixth = (c[0] - c[1]) / colour + 4
        }
        let hue = Int(sixth * 2) % 12
        hues[hue][0] += colour
        for k in 0..<3 { hues[hue][k + 1] += c[k] * colour }
    }
    let best = hues.dropFirst().reduce(hues[0]) { $1[0] > $0[0] ? $1 : $0 }
    // Under a hundredth of colour a picture is grey, and its plain average is used.
    return artGlowLit(best[0] / Double(count) < 0.01 ? sum.map { $0 / Double(count) } : best.dropFirst().map { $0 / best[0] })
}

/// This colour, held to a quiet strength and to the glow's own light.
public func artGlowLit(_ colour: [Double]) -> (red: Int, green: Int, blue: Int) {
    let most = colour.max()!, least = colour.min()!
    guard most > 0 else { return (0, 0, 0) }
    let strength = (most - least) / most
    let keep = strength > 0.35 ? 0.35 / strength : 1
    // Scaled as light and not as the numbers of a colour, so the hue holds.
    let light = colour.map { (v: Double) -> Double in
        let q = most - (most - v) * keep
        return q <= 0.04045 ? q / 12.92 : pow((q + 0.055) / 1.055, 2.4)
    }
    let by = min(0.045 / (0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2]), 3)
    let out = light.map { (v: Double) -> Int in
        let l = min(max(v * by, 0), 1)
        return Int(((l <= 0.0031308 ? l * 12.92 : 1.055 * pow(l, 1 / 2.4) - 0.055) * 255).rounded())
    }
    return (out[0], out[1], out[2])
}

/// The picture as 32 by 18 pixels, which is enough to tell its colours apart.
public func artGlowPixels(_ picture: CGImage) -> [UInt8]? {
    var pixels = [UInt8](repeating: 0, count: 32 * 18 * 4)
    let drawn = pixels.withUnsafeMutableBytes { room -> Bool in
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
              let ctx = CGContext(data: room.baseAddress, width: 32, height: 18, bitsPerComponent: 8, bytesPerRow: 32 * 4, space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
        else { return false }
        ctx.interpolationQuality = .medium
        ctx.draw(picture, in: CGRect(x: 0, y: 0, width: 32, height: 18))
        return true
    }
    return drawn ? pixels : nil
}

/// How strong the glow is down its own height, read off the reference's page on 2026-12-28.
public let artGlowStops: [(at: CGFloat, strength: CGFloat)] = [
    (0, 1), (0.13, 1), (0.23, 0.82), (0.30, 0.70), (0.44, 0.50), (0.58, 0.32), (0.72, 0.18), (0.86, 0.08), (1, 0),
]
