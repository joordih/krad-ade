import Testing

@testable import Krad

struct StreamTests {
    private static let frame = 1.0 / 60

    @Test func theRevealNeverPassesTheTextAndLands() {
        var pace = Pace(shown: 0, length: 40, now: 0)
        var now = 0.0
        var last = 0
        for batch in 1...10 {
            pace.arrive(batch * 40, now: now)
            for _ in 0..<6 {
                now += Self.frame
                pace.tick(now)
                #expect(pace.shown >= last && pace.shown <= pace.length)
                last = pace.shown
            }
        }
        pace.finish(now)
        for _ in 0..<60 {
            now += Self.frame
            pace.tick(now)
        }
        #expect(pace.hasLanded)
        #expect(pace.shown == 400)
    }

    @Test func aCutNeverSplitsAWordOrACharacter() {
        #expect(Snap.visible("one two three", upTo: 6, holdsRows: false) == "one")
        #expect(Snap.visible("¡Añadió ñandúes 👩‍👩‍👧!", upTo: 3, holdsRows: false).isEmpty)
    }

    @Test func anOpenTableRowWaits() {
        #expect(Snap.visible("Text\n| a | b", upTo: 100, holdsRows: true) == "Text")
        #expect(Snap.visible("Text\n| a | b", upTo: 100, holdsRows: false) == "Text\n| a | b")
    }

    @Test func aLoneMarkWaitsForItsText() {
        #expect(Snap.visible("Text\n\n##", upTo: 100, holdsRows: false) == "Text")
    }

    @Test func theFadeSettlesOldText() {
        let tail = TailFade()
        _ = tail.opacities(length: 10, now: 0)
        let fresh = tail.opacities(length: 20, now: 0.05)
        #expect(fresh.last?.opacity == 0)
        let settled = tail.opacities(length: 20, now: 1)
        #expect(settled.allSatisfy { $0.opacity >= 1 })
    }
}
