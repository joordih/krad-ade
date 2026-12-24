import Observation
import QuartzCore

@Observable
final class Reveal {
    private(set) var shown: String
    private(set) var isRunning = false

    @ObservationIgnored private var text: String
    @ObservationIgnored private var pace: Pace
    @ObservationIgnored private var link: CADisplayLink?

    init(_ text: String, isLive: Bool) {
        self.text = text
        let length = text.utf8.count
        shown = text
        pace = Pace(shown: length, length: length, now: CACurrentMediaTime())
        isRunning = isLive
    }

    func take(_ next: String, isLive: Bool) {
        let now = CACurrentMediaTime()
        isRunning = isLive
        if next != text {
            let continues = next.hasPrefix(shown)
            text = next
            if continues {
                pace.arrive(next.utf8.count, now: now)
            } else {
                pace = Pace(shown: next.utf8.count, length: next.utf8.count, now: now)
            }
        }
        if !isLive { pace.finish(now) }
        if pace.hasLanded { land() } else { start() }
    }

    func stop() {
        link?.invalidate()
        link = nil
    }

    private func start() {
        guard link == nil else { return }
        let target = Ticker { [weak self] in self?.tick() }
        let link = CADisplayLink(target: target, selector: #selector(Ticker.fire))
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    private func tick() {
        let now = CACurrentMediaTime()
        pace.tick(now)
        if pace.hasLanded && !pace.holdsRows(now) { return land() }
        let visible = Snap.visible(text, upTo: pace.shown, holdsRows: pace.holdsRows(now))
        if visible.utf8.count > shown.utf8.count { shown = String(visible) }
    }

    private func land() {
        stop()
        if shown != text { shown = text }
    }
}

private final class Ticker: NSObject {
    private let run: () -> Void

    init(_ run: @escaping () -> Void) { self.run = run }

    @objc func fire() { run() }
}
