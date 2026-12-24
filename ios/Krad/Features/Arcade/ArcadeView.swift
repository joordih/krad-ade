import Observation
import SwiftUI

@Observable
final class Cabinet {
    private static let bestKey = "arcade-best"
    private static let frame = Duration.milliseconds(33)

    private(set) var trail = TokenTrail()
    private(set) var best = UserDefaults.standard.integer(forKey: bestKey)

    func run() async {
        let clock = ContinuousClock()
        var last = clock.now
        while !Task.isCancelled {
            try? await Task.sleep(for: Self.frame)
            let now = clock.now
            let passed = last.duration(to: now)
            last = now
            trail.tick(Double(passed.components.attoseconds) / 1e18 + Double(passed.components.seconds))
            if trail.play == .crashed, trail.points > best {
                best = trail.points
                UserDefaults.standard.set(best, forKey: Self.bestKey)
            }
        }
    }

    func press() {
        if trail.play != .playing { trail = TokenTrail(play: .playing) }
    }

    func steer(_ heading: Heading) { trail.steer(heading) }
}

struct ArcadeView: View {
    var isRunning: Bool

    private nonisolated static let dotsPerCell = 2
    private nonisolated static let fill = 0.72
    private nonisolated static let rounding = 0.25
    private nonisolated static let gridAlpha = 0.05
    private nonisolated static let litAlpha = 0.32
    private nonisolated static let playerAlpha = 0.78
    private static let swipe = 14.0
    private nonisolated static let diagonal: [(Int, Int)] = [(0, 0), (1, 1)]
    private nonisolated static let solid: [(Int, Int)] = [(0, 0), (1, 0), (0, 1), (1, 1)]

    @State private var cabinet = Cabinet()
    @State private var turned = CGSize.zero
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        VStack(spacing: 10) {
            board
                .aspectRatio(Double(Cell.columns) / Double(Cell.rows), contentMode: .fit)
                .contentShape(.rect)
                .onTapGesture { cabinet.press() }
                .gesture(steering, isEnabled: cabinet.trail.play == .playing)
            HStack {
                Text(caption).contentTransition(.opacity).animation(.fold, value: caption)
                Spacer()
                Text("\(padded(cabinet.trail.points)) · best \(padded(cabinet.best))").monospacedDigit()
            }
            .font(.mono(TextSize.badge))
            .foregroundStyle(Color.muted)
            .lineLimit(1)
        }
        .task(id: isRunning) {
            if isRunning && !(reduceMotion && cabinet.trail.play == .demo) { await cabinet.run() }
        }
        .sensoryFeedback(.impact(weight: .light), trigger: cabinet.trail.points) { cabinet.trail.play == .playing && $1 > $0 }
        .sensoryFeedback(.error, trigger: cabinet.trail.play) { $1 == .crashed }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Token trail, a small game")
        .accessibilityAddTraits(.isButton)
    }

    private var caption: String {
        switch cabinet.trail.play {
        case .demo: "[ take control · token trail ]"
        case .playing: "token trail · swipe to turn"
        case .crashed: "[ game over · tap to play again ]"
        }
    }

    private var steering: some Gesture {
        DragGesture(minimumDistance: 4)
            .onChanged { drag in
                let moved = CGSize(
                    width: drag.translation.width - turned.width, height: drag.translation.height - turned.height)
                guard max(abs(moved.width), abs(moved.height)) > Self.swipe else { return }
                turned = drag.translation
                if abs(moved.width) > abs(moved.height) {
                    cabinet.steer(moved.width > 0 ? .right : .left)
                } else {
                    cabinet.steer(moved.height > 0 ? .down : .up)
                }
            }
            .onEnded { _ in turned = .zero }
    }

    private var board: some View {
        let trail = cabinet.trail
        let ink = Color.strong
        return Canvas { context, size in
            let step = size.width / Double(Cell.columns * Self.dotsPerCell)
            func dot(_ x: Int, _ y: Int) -> Path {
                let side = step * Self.fill
                let inset = (step - side) / 2
                return Path(
                    roundedRect: CGRect(x: Double(x) * step + inset, y: Double(y) * step + inset, width: side, height: side),
                    cornerRadius: side * Self.rounding)
            }
            func paint(_ cells: [Cell], _ dots: [(Int, Int)], _ alpha: Double) {
                var path = Path()
                for cell in cells {
                    for (dx, dy) in dots { path.addPath(dot(cell.x * Self.dotsPerCell + dx, cell.y * Self.dotsPerCell + dy)) }
                }
                context.fill(path, with: .color(ink.opacity(alpha)))
            }
            var grid = Path()
            for y in 0..<Cell.rows * Self.dotsPerCell {
                for x in 0..<Cell.columns * Self.dotsPerCell { grid.addPath(dot(x, y)) }
            }
            context.fill(grid, with: .color(ink.opacity(Self.gridAlpha)))
            paint(trail.body, Self.solid, trail.play == .playing ? Self.playerAlpha : Self.litAlpha)
            if let token = trail.token { paint([token], Self.diagonal, Self.playerAlpha) }
        }
    }

    private func padded(_ points: Int) -> String { String(format: "%05d", points) }
}
