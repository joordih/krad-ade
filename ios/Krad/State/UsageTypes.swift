import Foundation

nonisolated struct UsageWindow: Sendable, Equatable, Identifiable {
    var span: String
    var scope: String?
    var used: Int
    var resetsAt: Date?
    var limited: Bool

    private static let full = 100

    var id: String { name }

    var left: Int { limited ? 0 : max(Self.full - used, 0) }

    var name: String { scope.map { "\(span) · \($0)" } ?? span }
}

nonisolated struct PlanUsage: Sendable, Equatable {
    var plan: String?
    var windows: [UsageWindow]
    var alert: String?
}

nonisolated struct UsageShown: Sendable, Equatable, Identifiable {
    var host: JSON
    var harness: Harness
    var usage: PlanUsage?
    var failure: String?
    var note: String?

    var id: String { "\(host)/\(harness.id)" }

    var isStale: Bool { failure != nil || note != nil }

    var status: String {
        if let note { return note }
        if let failure { return failure }
        return usage == nil ? "Waiting for a reading" : ""
    }
}

nonisolated extension UsageWindow {
    init(json: JSON) {
        self.init(
            span: Self.label(json["span"]),
            scope: json["scope"].text,
            used: json["used"].int ?? 0,
            resetsAt: json["resets_at"].double.map(Date.init(timeIntervalSince1970:)),
            limited: json["limited"].isTrue
        )
    }

    private static func label(_ span: JSON) -> String {
        guard let (name, value) = span.variant else { return "Limit" }
        switch name {
        case "five_hours": return "5 hours"
        case "weekly": return "Weekly"
        case "monthly": return "Monthly"
        case "rolling": return "Rolling"
        case "named": return value.text ?? "Limit"
        case "lasting":
            let length = Duration.seconds(value["secs"].double ?? 0)
            return length.formatted(.units(allowed: [.days, .hours, .minutes], width: .wide, maximumUnitCount: 1))
        default: return "Limit"
        }
    }

    func resetText(at now: Date = .now) -> String? {
        guard let resetsAt else { return nil }
        let left = resetsAt.timeIntervalSince(now)
        guard left > 0 else { return "Resets now" }
        let text = Duration.seconds(left).formatted(
            .units(allowed: [.days, .hours, .minutes], width: .narrow, maximumUnitCount: 2))
        return "Resets in \(text)"
    }
}

nonisolated extension PlanUsage {
    init?(json: JSON) {
        guard case .object = json else { return nil }
        self.init(
            plan: json["plan"].text,
            windows: json["windows"].items.map(UsageWindow.init),
            alert: json["alert"]["status"].text.map { $0 == "reached" ? "Limit reached" : "Near limit" }
        )
    }
}

nonisolated extension UsageShown {
    init?(json: JSON) {
        guard let harness = json["harness"].text else { return nil }
        let reading = json["reading"]
        let failed = reading["failed"]
        self.init(
            host: json["host"],
            harness: Harness(id: harness),
            usage: PlanUsage(json: reading["fresh"]) ?? PlanUsage(json: failed["last"]),
            failure: failed.isNull ? nil : Self.reason(failed["reason"]),
            note: Self.note(json["note"])
        )
    }

    private static func reason(_ json: JSON) -> String {
        switch json.variant?.name {
        case "signed_out": "Signed out"
        case "no_subscription": "No subscription"
        case "rate_limited": "Asked too often"
        case "unreachable": "Could not reach the provider"
        default: "Could not read the limits"
        }
    }

    private static func note(_ json: JSON) -> String? {
        guard let (name, value) = json.variant else { return nil }
        switch name {
        case "starting": return "Starting"
        case "host_not_ready": return "The machine is not ready"
        case "broken": return value.text ?? "The reader stopped"
        default: return nil
        }
    }
}
