import Foundation

nonisolated struct Pace: Sendable {
    private static let drainTime = 0.09
    private static let stall = 0.25
    private static let rowHold = 0.18
    private static let longestTick = 0.14
    private static let firstText = 0.08
    private static let firstRate = 90.0...420.0
    private static let firstBatch = 0.065
    private static let gap = 0.016...0.35
    private static let arrivalRate = 24.0...2_400.0
    private static let arrivalMemory = 0.28
    private static let batchMemory = 0.65
    private static let quietBatches = 1.25
    private static let quietDecay = 0.45
    private static let cushionBatches = 0.65
    private static let cushion = 0.025...0.140
    private static let leastCushion = 8.0
    private static let catchUpBatches = 1.45
    private static let catchUp = 0.075...0.260
    private static let leastRate = 18.0
    private static let speedUp = 0.065
    private static let slowDown = 0.140

    private var cursor: Double
    private var rate: Double
    private var arrivals: Double
    private var batch = firstBatch
    private var total: Double
    private var arrived: Double
    private var ticked: Double
    private var drain: (at: Double, from: Double)?

    var shown: Int { Int(max(cursor, 0)) }

    var length: Int { Int(total) }

    var hasLanded: Bool { cursor >= total }

    init(shown: Int, length: Int, now: Double) {
        rate = (Double(length - shown) / Self.firstText).clamped(to: Self.firstRate)
        arrivals = rate
        cursor = Double(shown)
        total = Double(length)
        arrived = now
        ticked = now
    }

    func holdsRows(_ now: Double) -> Bool { drain == nil && now - arrived < Self.rowHold }

    mutating func arrive(_ length: Int, now: Double) {
        let gap = (now - arrived).clamped(to: Self.gap)
        let rate = ((Double(length) - total) / gap).clamped(to: Self.arrivalRate)
        arrivals += (rate - arrivals) * Self.eased(gap, Self.arrivalMemory)
        batch = batch * Self.batchMemory + gap * (1 - Self.batchMemory)
        if hasLanded {
            ticked = now
            drain = nil
        }
        arrived = now
        total = Double(length)
        cursor = min(cursor, total)
    }

    mutating func finish(_ now: Double) {
        if drain == nil { drain = (now, cursor) }
    }

    mutating func tick(_ now: Double) {
        guard !hasLanded else { return }
        let passed = max(now - ticked, 0)
        if passed > Self.stall { finish(now) }
        ticked = now
        if let drain {
            let done = min((now - drain.at) / Self.drainTime, 1)
            cursor = max(cursor, drain.from + (total - drain.from) * done)
            return
        }
        flow(now, min(passed, Self.longestTick))
    }

    private mutating func flow(_ now: Double, _ seconds: Double) {
        let quiet = (now - arrived - batch * Self.quietBatches).clamped(to: 0...seconds)
        if quiet > 0 { arrivals = max(arrivals * exp(-quiet / Self.quietDecay), Self.arrivalRate.lowerBound) }
        let backlog = total - cursor
        let catchUp = (batch * Self.catchUpBatches).clamped(to: Self.catchUp)
        let cushion = arrivals * (batch * Self.cushionBatches).clamped(to: Self.cushion)
        let wanted = backlog >= cushion
            ? arrivals + (backlog - cushion) / catchUp
            : max(arrivals * backlog / max(cushion, Self.leastCushion), backlog / catchUp, Self.leastRate)
        rate += (wanted - rate) * Self.eased(seconds, wanted > rate ? Self.speedUp : Self.slowDown)
        cursor = min(cursor + rate * seconds, total)
    }

    private static func eased(_ seconds: Double, _ over: Double) -> Double { 1 - exp(-seconds / over) }
}

nonisolated extension Comparable {
    func clamped(to range: ClosedRange<Self>) -> Self { min(max(self, range.lowerBound), range.upperBound) }
}
