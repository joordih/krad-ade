import Testing

@testable import Krad

struct ArcadeTests {
    @Test func theAutopilotCollectsTokens() {
        var trail = TokenTrail()
        var best = 0
        for _ in 0..<3_000 {
            trail.tick(0.05)
            best = max(best, trail.points)
        }
        #expect(best > 5)
        #expect(Set(trail.body).count == trail.body.count)
    }

    @Test func aReverseTurnIsIgnored() {
        var trail = TokenTrail(play: .playing)
        trail.steer(.left)
        for _ in 0..<4 { trail.tick(0.05) }
        #expect(trail.play == .playing)
        #expect(trail.body[0].x > 4)
    }
}
