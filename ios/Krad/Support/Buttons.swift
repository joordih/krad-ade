import SwiftUI

extension Button where Label == SwiftUI.Label<Text, Image> {
    init(_ title: String, icon: String, role: ButtonRole? = nil, action: @escaping @MainActor () -> Void) {
        self.init(role: role, action: action) { SwiftUI.Label(title, image: icon) }
    }
}

struct FilledButton: ButtonStyle {
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.ui(TextSize.small, .semibold))
            .foregroundStyle(Color.surface)
            .padding(.horizontal, 14)
            .frame(minHeight: 36)
            .background(Color.strong, in: .capsule)
            .opacity(isEnabled ? 1 : 0.4)
            .modifier(PressScale(isPressed: configuration.isPressed))
    }
}

struct BorderedButton: ButtonStyle {
    var color: Color

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.ui(TextSize.small, .medium))
            .foregroundStyle(color)
            .padding(.horizontal, 14)
            .frame(minHeight: 36)
            .overlay { Capsule().strokeBorder(Color.wash) }
            .contentShape(.capsule)
            .modifier(PressScale(isPressed: configuration.isPressed))
    }
}

struct QuietButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.ui(TextSize.small, .medium))
            .foregroundStyle(Color.subtle)
            .padding(.horizontal, 10)
            .frame(minHeight: 36)
            .contentShape(.rect)
            .modifier(PressScale(isPressed: configuration.isPressed))
    }
}

private struct PressScale: ViewModifier {
    var isPressed: Bool

    private static let scale = 0.92

    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content
            .scaleEffect(isPressed && !reduceMotion ? Self.scale : 1)
            .animation(isPressed ? .instant : .pop, value: isPressed)
    }
}

extension ButtonStyle where Self == FilledButton {
    static var filled: FilledButton { FilledButton() }
}

extension ButtonStyle where Self == BorderedButton {
    static func bordered(_ color: Color) -> BorderedButton { BorderedButton(color: color) }
}

extension ButtonStyle where Self == QuietButton {
    static var quiet: QuietButton { QuietButton() }
}
