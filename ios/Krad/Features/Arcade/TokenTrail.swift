import Foundation

nonisolated enum Heading: CaseIterable, Sendable {
    case up, right, down, left

    var reverse: Heading {
        switch self {
        case .up: .down
        case .down: .up
        case .left: .right
        case .right: .left
        }
    }
}

nonisolated struct Cell: Hashable, Sendable {
    static let columns = 48
    static let rows = 12

    var x: Int
    var y: Int

    func toward(_ heading: Heading) -> Cell {
        let (dx, dy) = switch heading {
        case .up: (0, -1)
        case .down: (0, 1)
        case .left: (-1, 0)
        case .right: (1, 0)
        }
        return Cell(x: (x + dx + Self.columns) % Self.columns, y: (y + dy + Self.rows) % Self.rows)
    }
}

nonisolated struct TokenTrail: Sendable {
    enum Play: Sendable { case demo, playing, crashed }

    private static let startLength = 4
    private static let startRow = Cell.rows / 2
    private static let startPeriod = 0.12
    private static let leastPeriod = 0.055
    private static let speedup = 0.985
    private static let growth = 2
    private static let queuedTurns = 2
    private static let longestStep = 0.1

    private(set) var play: Play
    private(set) var body: [Cell]
    private(set) var token: Cell?
    private(set) var points = 0
    private var heading = Heading.right
    private var turns: [Heading] = []
    private var growing = 0
    private var clock = 0.0

    init(play: Play = .demo) {
        self.play = play
        body = (1...Self.startLength).reversed().map { Cell(x: $0, y: Self.startRow) }
        placeToken()
    }

    private var head: Cell { body[0] }

    private var period: Double { max(Self.startPeriod * pow(Self.speedup, Double(points)), Self.leastPeriod) }

    private var occupied: Set<Cell> { Set(growing > 0 ? body[...] : body.dropLast()) }

    mutating func steer(_ turn: Heading) {
        guard play == .playing, turns.count < Self.queuedTurns else { return }
        let last = turns.last ?? heading
        guard turn != last, turn != last.reverse else { return }
        turns.append(turn)
    }

    mutating func tick(_ seconds: Double) {
        guard play != .crashed else { return }
        clock += min(seconds, Self.longestStep)
        while clock >= period, play != .crashed {
            clock -= period
            advance()
        }
    }

    private mutating func placeToken() {
        let taken = Set(body)
        token = (0..<Cell.rows)
            .flatMap { y in (0..<Cell.columns).map { Cell(x: $0, y: y) } }
            .filter { !taken.contains($0) }
            .randomElement()
    }

    private mutating func advance() {
        if play == .demo {
            heading = autopilot()
        } else if !turns.isEmpty {
            heading = turns.removeFirst()
        }
        let next = head.toward(heading)
        guard !occupied.contains(next) else {
            if play == .demo { self = TokenTrail() } else { play = .crashed }
            return
        }
        body.insert(next, at: 0)
        if next == token {
            points += 1
            growing += Self.growth
            placeToken()
        }
        if growing > 0 { growing -= 1 } else { body.removeLast() }
    }

    private func autopilot() -> Heading {
        let occupied = occupied
        if let heading = pathToToken(occupied), room(after: heading, occupied) > body.count { return heading }
        return Heading.allCases
            .filter { $0 != heading.reverse }
            .max { room(after: $0, occupied) < room(after: $1, occupied) } ?? heading
    }

    private func pathToToken(_ occupied: Set<Cell>) -> Heading? {
        guard let token else { return nil }
        var first: [Cell: Heading] = [:]
        var queue = [head]
        var seen: Set = [head]
        var at = 0
        while at < queue.count {
            let cell = queue[at]
            at += 1
            if cell == token { return first[cell] }
            for heading in Heading.allCases {
                let next = cell.toward(heading)
                guard !occupied.contains(next), seen.insert(next).inserted else { continue }
                first[next] = first[cell] ?? heading
                queue.append(next)
            }
        }
        return nil
    }

    private func room(after heading: Heading, _ occupied: Set<Cell>) -> Int {
        let start = head.toward(heading)
        guard !occupied.contains(start) else { return 0 }
        var queue = [start]
        var seen: Set = [start]
        var at = 0
        while at < queue.count {
            let cell = queue[at]
            at += 1
            for next in Heading.allCases.map(cell.toward) where !occupied.contains(next) && seen.insert(next).inserted {
                queue.append(next)
            }
        }
        return queue.count
    }
}
