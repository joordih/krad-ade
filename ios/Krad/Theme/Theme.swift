import Observation
import SwiftUI

enum Appearance: String, CaseIterable, Identifiable {
    case system, light, dark

    var id: String { rawValue }

    var label: String { rawValue.capitalized }

    var scheme: ColorScheme? {
        switch self {
        case .system: nil
        case .light: .light
        case .dark: .dark
        }
    }
}

@Observable
final class Theme {
    static let shared = Theme()

    private static let appearanceKey = "appearance"
    private static let followsKey = "follows-computer-theme"

    private(set) var light = Palette.light
    private(set) var dark = Palette.dark
    private(set) var version = 0
    @ObservationIgnored private var computer: (light: Palette, dark: Palette?)?

    var appearance: Appearance {
        didSet { UserDefaults.standard.set(appearance.rawValue, forKey: Self.appearanceKey) }
    }

    var followsComputer: Bool {
        didSet {
            UserDefaults.standard.set(followsComputer, forKey: Self.followsKey)
            refresh()
        }
    }

    private init() {
        let stored = UserDefaults.standard
        appearance = stored.string(forKey: Self.appearanceKey).flatMap(Appearance.init) ?? .dark
        followsComputer = stored.object(forKey: Self.followsKey) as? Bool ?? false
    }

    func take(css: String) {
        computer = Palette.pair(css: css)
        refresh()
    }

    private func refresh() {
        version += 1
        guard followsComputer, let computer else {
            light = .light
            dark = .dark
            return
        }
        light = computer.light
        dark = computer.dark ?? computer.light
    }

    func color(_ field: KeyPath<Palette, RGB> & Sendable) -> Color {
        let (light, dark) = (light[keyPath: field].uiColor, dark[keyPath: field].uiColor)
        return Color(uiColor: UIColor { @Sendable traits in traits.userInterfaceStyle == .dark ? dark : light })
    }
}

extension Color {
    static var backdropFrom: Color { Theme.shared.color(\.backdropFrom) }
    static var backdropTo: Color { Theme.shared.color(\.backdropTo) }
    static var surface: Color { Theme.shared.color(\.surface) }
    static var panel: Color { Theme.shared.color(\.panel) }
    static var raised: Color { Theme.shared.color(\.raised) }
    static var bubble: Color { Theme.shared.color(\.bubble) }
    static var mark: Color { Theme.shared.color(\.mark) }
    static var wash: Color { Theme.shared.color(\.wash) }
    static var strong: Color { Theme.shared.color(\.strong) }
    static var content: Color { Theme.shared.color(\.body) }
    static var subtle: Color { Theme.shared.color(\.subtle) }
    static var muted: Color { Theme.shared.color(\.muted) }
    static var disabled: Color { Theme.shared.color(\.disabled) }
    static var tint: Color { Theme.shared.color(\.accent) }
    static var onTint: Color { Theme.shared.color(\.onAccent) }
    static var attention: Color { Theme.shared.color(\.attention) }
    static var attentionText: Color { Theme.shared.color(\.attentionText) }
    static var success: Color { Theme.shared.color(\.success) }
    static var warning: Color { Theme.shared.color(\.warning) }
    static var failure: Color { Theme.shared.color(\.error) }
    static var addedFill: Color { Theme.shared.color(\.addedFill) }
    static var removedFill: Color { Theme.shared.color(\.removedFill) }

    private static let claude = Color(uiColor: RGB(0xde835f).uiColor)
    private static let antigravity = Color(uiColor: RGB(0x3186ff).uiColor)

    static func harness(_ tone: Harness.Tone) -> Color {
        switch tone {
        case .brand: claude
        case .antigravity: antigravity
        case .strong: strong
        case .accent: tint
        case .subtle: subtle
        }
    }

    private static let hues: [String: UInt32] = [
        "blue": 0x408cff, "purple": 0x9b6bf2, "pink": 0xe85d9c, "red": 0xe54d4d, "orange": 0xf08a3c,
        "yellow": 0xe6b829, "green": 0x3fb96b, "teal": 0x26b0b0,
    ]

    static func hue(_ name: String?) -> Color? {
        name.flatMap { hues[$0] }.map { Color(uiColor: RGB($0).uiColor) }
    }
}

struct Backdrop: View {
    var body: some View {
        LinearGradient(colors: [.backdropFrom, .backdropTo], startPoint: .top, endPoint: .bottom).ignoresSafeArea()
    }
}
