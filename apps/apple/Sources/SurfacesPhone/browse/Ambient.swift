import Foundation
import SurfacesShared
import SwiftUI

/// An sRGB colour carried as 0...255 channels, shared identically with Android (`Ambient.kt`) and
/// Harmony (`Ambient.ets`) so the same hero picture yields the exact same two ambient colours.
public struct AmbientRgb: Equatable, Sendable {
    public let r: Int
    public let g: Int
    public let b: Int

    public init(r: Int, g: Int, b: Int) {
        self.r = r
        self.g = g
        self.b = b
    }

    /// Before the billboard's colours are read, the page wears our blue, darkened (`#1A2A55`).
    public static let firstTint = AmbientRgb(r: 0x1A, g: 0x2A, b: 0x55)
    public static let black = AmbientRgb(r: 0, g: 0, b: 0)

    public var color: Color {
        Color(red: Double(r) / 255.0, green: Double(g) / 255.0, blue: Double(b) / 255.0)
    }

    public var hex: String {
        String(format: "#%02x%02x%02x", r, g, b)
    }
}

private let startLight: Double = 0.011
private let endLight: Double = 0.040
private let mostColour: Double = 0.45
private let mostLift: Double = 3.0

private let headerClear: CGFloat = 52
private let headerBlackAt: CGFloat = 200
private let colourWhole: CGFloat = 120
private let colourGoneAt: CGFloat = 520

private func roundByte(_ unit: Double) -> Int {
    min(max(Int(floor(unit * 255.0 + 0.5)), 0), 255)
}

private func srgbToLinear(_ v: Double) -> Double {
    v <= 0.04045 ? v / 12.92 : pow((v + 0.055) / 1.055, 2.4)
}

private func linearToSrgb(_ v: Double) -> Double {
    let l = min(max(v, 0.0), 1.0)
    return l <= 0.0031308 ? l * 12.92 : 1.055 * pow(l, 1.0 / 2.4) - 0.055
}

/// Deterministic 12-bin chroma-weighted dominant hue extraction over RGBA bytes.
/// Matches `pickHeroColor` in Android `Ambient.kt` and `pickHeroRgb` in Harmony `Ambient.ets`.
public func pickHeroRgb(_ pixels: [UInt8]) -> AmbientRgb {
    let count = pixels.count / 4
    guard count > 0 else { return .black }
    var hues = [[Double]](repeating: [0.0, 0.0, 0.0, 0.0], count: 12)
    var sumR = 0.0
    var sumG = 0.0
    var sumB = 0.0
    for i in 0..<count {
        let r = Double(pixels[i * 4]) / 255.0
        let g = Double(pixels[i * 4 + 1]) / 255.0
        let b = Double(pixels[i * 4 + 2]) / 255.0
        sumR += r
        sumG += g
        sumB += b
        let most = max(r, max(g, b))
        let least = min(r, min(g, b))
        let colour = most - least
        guard colour > 0.0 else { continue }
        let sixth: Double
        if most == r {
            let s = (g - b) / colour
            sixth = s < 0.0 ? s + 6.0 : s
        } else if most == g {
            sixth = (b - r) / colour + 2.0
        } else {
            sixth = (r - g) / colour + 4.0
        }
        let hue = min(max(Int(floor(sixth * 2.0)) % 12, 0), 11)
        hues[hue][0] += colour
        hues[hue][1] += r * colour
        hues[hue][2] += g * colour
        hues[hue][3] += b * colour
    }
    var best = hues[0]
    for h in 1..<12 {
        if hues[h][0] > best[0] { best = hues[h] }
    }
    let avgR: Double
    let avgG: Double
    let avgB: Double
    if best[0] / Double(count) < 0.01 {
        avgR = sumR / Double(count)
        avgG = sumG / Double(count)
        avgB = sumB / Double(count)
    } else {
        avgR = best[1] / best[0]
        avgG = best[2] / best[0]
        avgB = best[3] / best[0]
    }
    return AmbientRgb(r: roundByte(avgR), g: roundByte(avgG), b: roundByte(avgB))
}

/// Holds [rgb] to [light] relative luminance and quiet chroma (`<= 0.45`), so no artwork lights up the page.
public func ambientRgb(_ rgb: AmbientRgb, light: Double) -> AmbientRgb {
    let r = Double(rgb.r) / 255.0
    let g = Double(rgb.g) / 255.0
    let b = Double(rgb.b) / 255.0
    let most = max(r, max(g, b))
    let least = min(r, min(g, b))
    guard most > 0.0 else { return .black }
    let strength = (most - least) / most
    let keep = strength > mostColour ? mostColour / strength : 1.0
    let lr = srgbToLinear(most - (most - r) * keep)
    let lg = srgbToLinear(most - (most - g) * keep)
    let lb = srgbToLinear(most - (most - b) * keep)
    let lum = 0.2126 * lr + 0.7152 * lg + 0.0722 * lb
    guard lum > 0.0 else { return .black }
    let by = min(light / lum, mostLift)
    return AmbientRgb(
        r: roundByte(linearToSrgb(lr * by)),
        g: roundByte(linearToSrgb(lg * by)),
        b: roundByte(linearToSrgb(lb * by))
    )
}

/// The colour at the page's start edge (`0.011`) and end edge (`0.040`).
public func ambientSides(_ rgb: AmbientRgb) -> (start: AmbientRgb, end: AmbientRgb) {
    (ambientRgb(rgb, light: startLight), ambientRgb(rgb, light: endLight))
}

/// How much of the page's ambient colour has faded away (0 up to 120 pt scroll, 1 at 520 pt).
func ambientColourGone(_ scrollDown: CGFloat) -> CGFloat {
    min(max((scrollDown - colourWhole) / (colourGoneAt - colourWhole), 0), 1)
}

/// How opaque the pinned header's black backdrop is (0 up to 52 pt scroll, 1 at 200 pt).
func ambientHeaderBlack(_ scrollDown: CGFloat) -> CGFloat {
    min(max((scrollDown - headerClear) / (headerBlackAt - headerClear), 0), 1)
}

/// The billboard's colour behind the top of a main page: horizontal `(start, end)` wash with a
/// vertical fade into pure black and a scroll fade to black matching Android `Ambient.kt` and Harmony `Ambient.ets`.
struct AmbientWash: View {
    let rgb: AmbientRgb
    let topInset: CGFloat
    let gone: CGFloat

    var body: some View {
        if gone < 1 {
            let sides = ambientSides(rgb)
            ZStack {
                LinearGradient(
                    colors: [sides.start.color, sides.end.color],
                    startPoint: .leading,
                    endPoint: .trailing
                )
                LinearGradient(
                    stops: [
                        .init(color: .clear, location: 0),
                        .init(color: .clear, location: 0.20),
                        .init(color: Back.opacity(0.26), location: 0.45),
                        .init(color: Back.opacity(0.60), location: 0.72),
                        .init(color: Back, location: 1),
                    ],
                    startPoint: .top,
                    endPoint: .bottom
                )
                if gone > 0 {
                    Back.opacity(Double(gone))
                }
            }
            .frame(maxWidth: .infinity)
            .frame(height: topInset + 640)
            .allowsHitTesting(false)
            .decoration()
        }
    }
}
