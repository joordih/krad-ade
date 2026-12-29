import Foundation

nonisolated enum AttentionKind: String, Sendable, CaseIterable, Comparable {
    case permission, ask, error, finished

    static func < (left: Self, right: Self) -> Bool { left.rank < right.rank }

    private var rank: Int { Self.allCases.firstIndex(of: self) ?? 0 }
}

nonisolated struct AttentionEntry: Sendable, Equatable, Identifiable {
    var target: AgentRef
    var kind: AttentionKind
    var title: String
    var at: Date
    var id: String { "\(target.environment)/\(target.terminal)/\(kind.rawValue)/\(at.timeIntervalSince1970)" }
}

nonisolated extension AttentionEntry {
    init?(json: JSON, time: String) {
        guard let target = AgentRef(json: json["target"]), let kind = json["kind"].text.flatMap(AttentionKind.init)
        else { return nil }
        self.init(target: target, kind: kind, title: json["title"].text ?? "", at: json[time].text?.timestamp ?? .now)
    }
}

nonisolated struct Attention: Sendable, Equatable {
    var waiting: [AttentionEntry] = []
    var history: [AttentionEntry] = []

    private static let historyLimit = 100

    init() {}

    init(json: JSON) {
        waiting = json["waiting"].items.compactMap { AttentionEntry(json: $0, time: "since") }
        history = json["history"].items.compactMap { AttentionEntry(json: $0, time: "at") }.reversed()
        sort()
    }

    mutating func raise(_ entry: AttentionEntry) {
        waiting.removeAll { $0.target == entry.target }
        waiting.append(entry)
        history = Array(([entry] + history).prefix(Self.historyLimit))
        sort()
    }

    mutating func leave(_ target: AgentRef) {
        waiting.removeAll { $0.target == target }
    }

    func kind(of target: AgentRef) -> AttentionKind? { waiting.first { $0.target == target }?.kind }

    private mutating func sort() {
        waiting.sort { ($0.kind, $0.at) < ($1.kind, $1.at) }
    }
}

nonisolated extension String {
    var timestamp: Date? {
        (try? Date(self, strategy: Date.ISO8601FormatStyle(includingFractionalSeconds: true)))
            ?? (try? Date(self, strategy: .iso8601))
    }
}

nonisolated extension Date {
    private static let minute = 60.0
    private static let hour = 3_600.0
    private static let day = 86_400.0

    func age(at now: Date = .now) -> String {
        let seconds = max(now.timeIntervalSince(self), 0)
        if seconds < Self.minute { return "now" }
        if seconds < Self.hour { return "\(Int(seconds / Self.minute))m" }
        if seconds < Self.day { return "\(Int(seconds / Self.hour))h" }
        return "\(Int(seconds / Self.day))d"
    }
}
