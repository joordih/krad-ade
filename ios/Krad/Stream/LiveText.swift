import SwiftUI
import Synchronization

struct LiveText: View {
    var text: String
    var isLive: Bool

    @State private var reveal: Reveal
    @State private var live = LiveBlocks()
    @State private var tail = TailFade()
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    init(text: String, isLive: Bool) {
        self.text = text
        self.isLive = isLive
        _reveal = State(initialValue: Reveal(isLive ? "" : text, isLive: isLive))
    }

    var body: some View {
        MarkdownView(blocks: live.blocks(of: reveal.shown), tail: isLive && !reduceMotion ? tail : nil)
            .onChange(of: text, initial: true) { reveal.take(text, isLive: isLive) }
            .onChange(of: isLive) { reveal.take(text, isLive: isLive) }
            .onDisappear { reveal.stop() }
            .onAppear { reveal.take(text, isLive: isLive) }
    }
}

private final class LiveBlocks {
    private var parser = LiveMarkdown()
    private var last: (text: String, blocks: [MarkdownBlock])?

    func blocks(of text: String) -> [MarkdownBlock] {
        if let last, last.text == text { return last.blocks }
        let blocks = parser.blocks(of: text)
        last = (text, blocks)
        return blocks
    }
}

nonisolated final class TailFade: Sendable {
    private struct Birth {
        var end: Int
        var at: Double
    }

    private static let fade = 0.18

    private let births = Mutex<[Birth]>([])

    func opacities(length: Int, now: Double) -> [(from: Int, opacity: Double)] {
        births.withLock { births in
            if length < births.last?.end ?? 0 { births = [] }
            if length > births.last?.end ?? 0 { births.append(Birth(end: length, at: now)) }
            let latest = births.last?.end ?? 0
            births.removeAll { now - $0.at > Self.fade && $0.end < latest }
            var from = births.count > 1 ? births[0].end : 0
            var ramps: [(from: Int, opacity: Double)] = []
            for birth in births.dropFirst(births.count > 1 ? 1 : 0) {
                ramps.append((from, min((now - birth.at) / Self.fade, 1)))
                from = birth.end
            }
            return ramps
        }
    }
}

struct FadingText: View {
    var text: AttributedString
    var tail: TailFade?

    var body: some View {
        if let tail {
            TimelineView(.animation) { timeline in
                Text(text).textRenderer(
                    TailRenderer(tail: tail, now: timeline.date.timeIntervalSinceReferenceDate))
            }
            .fixedSize(horizontal: false, vertical: true)
        } else {
            Text(text).fixedSize(horizontal: false, vertical: true)
        }
    }
}

nonisolated private struct TailRenderer: TextRenderer {
    var tail: TailFade
    var now: Double

    func draw(layout: Text.Layout, in context: inout GraphicsContext) {
        let length = layout.reduce(0) { $0 + $1.reduce(0) { $0 + $1.count } }
        let ramps = tail.opacities(length: length, now: now)
        let settled = ramps.first?.from ?? length
        var at = 0
        for line in layout {
            for run in line {
                if at + run.count <= settled || ramps.allSatisfy({ $0.opacity >= 1 }) {
                    context.draw(run)
                } else {
                    for slice in run.indices {
                        let place = at + slice - run.startIndex
                        var layer = context
                        layer.opacity = ramps.last { $0.from <= place }?.opacity ?? 1
                        layer.draw(run[slice])
                    }
                }
                at += run.count
            }
        }
    }
}
