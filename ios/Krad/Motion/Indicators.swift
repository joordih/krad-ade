import SwiftUI

struct Spinner: View {
    var size = 14.0
    var color = Color.muted

    private static let turn = 0.8
    private static let share = 0.72
    private static let thickness = 1.5
    private static let full = 360.0

    @State private var isTurning = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        Circle()
            .trim(from: 0, to: Self.share)
            .stroke(color, style: StrokeStyle(lineWidth: Self.thickness, lineCap: .round))
            .frame(width: size, height: size)
            .rotationEffect(.degrees(isTurning ? Self.full : 0))
            .animation(reduceMotion ? nil : .linear(duration: Self.turn).repeatForever(autoreverses: false), value: isTurning)
            .onAppear { isTurning = true }
            .accessibilityLabel("Working")
    }
}

struct AttentionDot: View {
    var color = Color.attention
    var size = 8.0

    var body: some View {
        Circle()
            .fill(color)
            .frame(width: size, height: size)
            .transition(.scale(scale: 0.5).combined(with: .opacity).animation(.pop))
            .accessibilityLabel("Needs attention")
    }
}

struct SweepingLight: ViewModifier {
    var isActive: Bool

    private static let band = 140.0
    private static let speed = 145.0
    private static let dim = 0.55

    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        if isActive && !reduceMotion {
            content
                .foregroundStyle(Color.muted)
                .overlay {
                    TimelineView(.animation) { timeline in
                        GeometryReader { space in
                            let travel = space.size.width + Self.band
                            let time = timeline.date.timeIntervalSinceReferenceDate
                            let offset = (time * Self.speed).truncatingRemainder(dividingBy: travel) - Self.band
                            LinearGradient(
                                colors: [.clear, .strong, .clear], startPoint: .leading, endPoint: .trailing
                            )
                            .frame(width: Self.band)
                            .offset(x: offset)
                        }
                    }
                    .mask { content }
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
                }
        } else {
            content.foregroundStyle(Color.subtle)
        }
    }
}

extension View {
    func sweepingLight(_ isActive: Bool = true) -> some View { modifier(SweepingLight(isActive: isActive)) }
}

struct RollingWord: View {
    var word: String
    var font = Font.ui(TextSize.small)

    private static let step = 28.0

    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack(alignment: .leading) {
            Text(word)
                .font(font)
                .lineLimit(1)
                .id(word)
                .transition(
                    reduceMotion
                        ? .opacity
                        : .asymmetric(
                            insertion: .offset(y: Self.step).combined(with: .opacity),
                            removal: .offset(y: -Self.step).combined(with: .opacity)))
        }
        .clipped()
        .animation(reduceMotion ? .reduced : .roll, value: word)
    }
}

struct RollingNumber: View {
    var text: String
    var value: Double
    var font = Font.mono(TextSize.caption)

    var body: some View {
        Text(text)
            .font(font)
            .monospacedDigit()
            .contentTransition(.numericText(value: value))
            .animation(.roll, value: value)
    }
}

struct Bobbing: ViewModifier {
    private static let height = -4.0
    private static let half = 1.2

    @State private var isUp = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content
            .offset(y: isUp && !reduceMotion ? Self.height : 0)
            .animation(.easeInOut(duration: Self.half).repeatForever(autoreverses: true), value: isUp)
            .onAppear { isUp = true }
    }
}

struct LandingGlow: ViewModifier {
    var isLanding: Bool
    var radius: Double

    private static let ring = 0.6
    private static let blur = 24.0
    private static let hold = 1.2

    @State private var strength = 0.0
    @State private var hasLanded = false

    func body(content: Content) -> some View {
        content
            .overlay {
                RoundedRectangle(cornerRadius: radius).strokeBorder(Color.tint.opacity(Self.ring * strength))
            }
            .shadow(color: .tint.opacity(Self.ring * strength), radius: Self.blur * strength / 2)
            .onAppear {
                guard isLanding, !hasLanded else { return }
                hasLanded = true
                strength = 1
                withAnimation(.easeOut(duration: Self.hold)) { strength = 0 }
            }
    }
}

struct CopyButton: View {
    var text: String

    private static let hold = Duration.seconds(2)
    private static let grown = 0.7
    private static let growth = 0.15

    @State private var hasCopied = false

    var body: some View {
        Button {
            UIPasteboard.general.string = text
            hasCopied = true
        } label: {
            ZStack {
                if hasCopied {
                    Icon("tick-02", size: 16)
                        .foregroundStyle(Color.success)
                        .transition(.scale(scale: Self.grown).combined(with: .opacity).animation(.easeOut(duration: Self.growth)))
                } else {
                    Icon("copy-01", size: 16).transition(.opacity.animation(.easeOut(duration: Self.growth)))
                }
            }
            .frame(width: 32, height: 32)
        }
        .buttonStyle(.press)
        .foregroundStyle(Color.muted)
        .sensoryFeedback(.success, trigger: hasCopied) { $1 }
        .accessibilityLabel(hasCopied ? "Copied" : "Copy")
        .task(id: hasCopied) {
            guard hasCopied else { return }
            try? await Task.sleep(for: Self.hold)
            hasCopied = false
        }
    }
}
