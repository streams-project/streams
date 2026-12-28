import CoreImage
import CoreImage.CIFilterBuiltins
import SwiftUI

/// The light behind every page of signing in: the brand's accent, falling from above onto the dark.
public struct Wash: View {
    public init() {}

    public var body: some View {
        GeometryReader { page in
            let size = page.size
            ZStack {
                Back
                EllipticalGradient(
                    stops: [
                        .init(color: Accent.opacity(0.42), location: 0),
                        .init(color: Accent.opacity(0.20), location: 0.38),
                        .init(color: Accent.opacity(0.05), location: 0.68),
                        .init(color: Accent.opacity(0), location: 0.88),
                    ],
                    center: .center,
                    startRadiusFraction: 0,
                    endRadiusFraction: 0.5
                )
                .frame(width: size.width * 2.4, height: size.height * 1.7)
                .position(x: size.width / 2, y: -size.height * 0.2)
            }
            .frame(width: size.width, height: size.height)
            .clipped()
        }
        .ignoresSafeArea()
        .accessibilityHidden(true)
    }
}

/// A code a phone can scan, on white.
public struct QrCode: View {
    let text: String
    let air: CGFloat
    let corner: CGFloat

    /// `air` is the white kept around the squares, without which a camera may not find them.
    public init(text: String, air: CGFloat, corner: CGFloat) {
        self.text = text
        self.air = air
        self.corner = corner
    }

    private var grid: CGImage? {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(text.utf8)
        filter.correctionLevel = "M"
        guard let image = filter.outputImage else { return nil }
        return CIContext().createCGImage(image, from: image.extent)
    }

    public var body: some View {
        ZStack {
            if let grid {
                SwiftUI.Image(decorative: grid, scale: 1)
                    .interpolation(.none)
                    .resizable()
                    .aspectRatio(1, contentMode: .fit)
            }
        }
        .padding(air)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color.white, in: RoundedRectangle(cornerRadius: corner, style: .continuous))
    }
}

/// A code in two halves, which is how it is read out and typed on another screen. The space does not
/// break, so the halves stay on one line.
public func inHalves(_ code: String) -> String {
    let plain = code.filter { $0.isLetter || $0.isNumber }
    guard plain.count >= 6 else { return plain }
    let middle = plain.index(plain.startIndex, offsetBy: (plain.count + 1) / 2)
    return "\(plain[..<middle])\u{00A0}\(plain[middle...])"
}
