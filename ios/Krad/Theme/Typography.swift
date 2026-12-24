import SwiftUI

enum TextWeight {
    case regular, medium, semibold, bold

    fileprivate var face: String {
        switch self {
        case .regular: "Inter-Regular"
        case .medium: "Inter-Medium"
        case .semibold: "Inter-SemiBold"
        case .bold: "Inter-Bold"
        }
    }
}

enum TextSize {
    static let badge = 11.0
    static let caption = 12.0
    static let small = 13.0
    static let row = 15.0
    static let body = 16.0
    static let title = 17.0
    static let heading = 22.0
    static let display = 28.0
    static let mono = 13.0
}

extension Font {
    static func ui(_ size: Double = TextSize.body, _ weight: TextWeight = .regular) -> Font {
        .custom(weight.face, size: size, relativeTo: .body)
    }

    static func uiItalic(_ size: Double = TextSize.body, bold: Bool = false) -> Font {
        .custom(bold ? "Inter-BoldItalic" : "Inter-Italic", size: size, relativeTo: .body)
    }

    static func mono(_ size: Double = TextSize.mono, medium: Bool = false) -> Font {
        .custom(medium ? "IBMPlexMono-Medm" : "IBMPlexMono", size: size, relativeTo: .body)
    }
}

struct Icon: View {
    var name: String
    var size: Double = 18

    @ScaledMetric(relativeTo: .body) private var scale = 1.0

    init(_ name: String, size: Double = 18) {
        self.name = name
        self.size = size
    }

    var body: some View {
        Image(name)
            .resizable()
            .scaledToFit()
            .frame(width: size * scale, height: size * scale)
            .accessibilityHidden(true)
    }
}

struct HarnessMark: View {
    var harness: Harness
    var size: Double = 18

    var body: some View {
        Icon(harness.icon, size: size).foregroundStyle(Color.harness(harness.tone))
    }
}

nonisolated struct KradMark: Shape {
    private static let canvas = 500.0
    private static let shift = 12.0
    private static let center = CGPoint(x: 240, y: 261)
    private static let blades = 3

    private static let blade = Path { path in
        path.move(to: CGPoint(x: 240, y: 16))
        path.addCurve(to: CGPoint(x: 402, y: 155), control1: CGPoint(x: 328, y: 16), control2: CGPoint(x: 402, y: 78))
        path.addCurve(to: CGPoint(x: 340, y: 270), control1: CGPoint(x: 402, y: 206), control2: CGPoint(x: 373, y: 252))
        path.addCurve(to: CGPoint(x: 311, y: 255), control1: CGPoint(x: 326, y: 278), control2: CGPoint(x: 314, y: 273))
        path.addCurve(to: CGPoint(x: 171, y: 132), control1: CGPoint(x: 300, y: 179), control2: CGPoint(x: 249, y: 140))
        path.addCurve(to: CGPoint(x: 130, y: 91), control1: CGPoint(x: 144, y: 129), control2: CGPoint(x: 130, y: 115))
        path.addCurve(to: CGPoint(x: 240, y: 16), control1: CGPoint(x: 130, y: 49), control2: CGPoint(x: 181, y: 16))
        path.closeSubpath()
    }

    func path(in rect: CGRect) -> Path {
        let scale = min(rect.width, rect.height) / Self.canvas
        var path = Path()
        for blade in 0..<Self.blades {
            let turn = CGAffineTransform(translationX: Self.center.x, y: Self.center.y)
                .rotated(by: 2 * .pi * Double(blade) / Double(Self.blades))
                .translatedBy(x: -Self.center.x, y: -Self.center.y)
            path.addPath(Self.blade, transform: turn)
        }
        return path.applying(
            CGAffineTransform(translationX: rect.minX, y: rect.minY).scaledBy(x: scale, y: scale)
                .translatedBy(x: Self.shift, y: 0))
    }
}
