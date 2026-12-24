import Foundation

nonisolated struct ModelOffer: Sendable, Equatable, Identifiable {
    var value: String
    var name: String
    var detail: String?
    var efforts: [String]
    var defaultEffort: String?
    var section: String?
    var rank: Int
    var isMillion: Bool
    var isRecommended: Bool
    var aliases: [String]

    var id: String { value }

    func answers(to model: String) -> Bool { value == model || aliases.contains(model) }
}

nonisolated struct ListedModels: Sendable, Equatable {
    var host: JSON
    var harness: Harness
    var offers: [ModelOffer]
}

nonisolated extension ModelOffer {
    private static let freeRank = Int.max
    private static let providerRank = Int.max - 1
    private static let looseRank = -1

    init?(json: JSON) {
        guard let value = json["value"].text else { return nil }
        let source = json["source"].variant
        let section: String?
        let rank: Int
        switch source?.name {
        case "free": (section, rank) = ("Free", Self.freeRank)
        case "plan": (section, rank) = (source?.value["name"].text, source?.value["order"].int ?? 0)
        case "provider": (section, rank) = (source?.value.text, Self.providerRank)
        default: (section, rank) = (nil, Self.looseRank)
        }
        self.init(
            value: value,
            name: json["name"].text ?? value,
            detail: json["description"].text,
            efforts: json["efforts"].texts,
            defaultEffort: json["default_effort"].text,
            section: section,
            rank: rank,
            isMillion: json["context"].text == "one_million",
            isRecommended: json["recommended"].isTrue,
            aliases: json["aliases"].texts
        )
    }
}

nonisolated extension ListedModels {
    init?(json: JSON) {
        guard let harness = json["harness"].text else { return nil }
        self.init(
            host: json["host"],
            harness: Harness(id: harness),
            offers: json["models"].items.compactMap(ModelOffer.init)
        )
    }
}

nonisolated enum Effort {
    static let claude = ["low", "medium", "high", "xhigh", "max"]

    private static let labels = [
        "minimal": "Minimal", "low": "Low", "medium": "Medium", "high": "High",
        "xhigh": "Extra high", "max": "Max", "ultra": "Ultra",
    ]

    private static let meanings = [
        "minimal": "Answers almost at once, with barely any reasoning",
        "low": "Quick answers with light reasoning",
        "medium": "Balances speed and depth",
        "high": "Reasons longer before answering",
        "xhigh": "Deep reasoning for hard problems",
        "max": "The most reasoning the model allows per turn",
        "ultra": "The longest reasoning, for the hardest tasks",
    ]

    static func label(_ effort: String?) -> String { effort.map { labels[$0] ?? $0.capitalized } ?? "Default" }

    static func meaning(_ effort: String) -> String { meanings[effort] ?? "" }
}

nonisolated enum PermissionMode: String, CaseIterable, Identifiable, Sendable {
    case manual, acceptEdits, plan, auto

    var id: String { rawValue }

    var label: String {
        switch self {
        case .manual: "Manual"
        case .acceptEdits: "Accept edits"
        case .plan: "Plan"
        case .auto: "Auto"
        }
    }

    var meaning: String {
        switch self {
        case .manual: "Asks before edits and commands"
        case .acceptEdits: "Edits files without asking"
        case .plan: "Plans first and changes nothing"
        case .auto: "Works on its own and asks when unsure"
        }
    }

    var icon: String {
        switch self {
        case .manual: "square-lock-02"
        case .acceptEdits: "pencil-edit-01"
        case .plan: "task-done-01"
        case .auto: "flash"
        }
    }
}

nonisolated struct ModelFacts: Sendable, Equatable {
    var label: String
    var chosen: ModelOffer?
    var offers: [ModelOffer]
    var efforts: [String]
    var effort: String?

    private static let fallback = "Model"

    init(harness: Harness, chosen: String?, running: String?, effort: String?, offers: [ModelOffer]) {
        let shown = chosen.map { id in offers.first { $0.answers(to: id) } }
            ?? offers.first(where: \.isRecommended) ?? offers.first
        self.offers = offers
        self.chosen = shown
        label = shown?.name ?? chosen ?? running ?? Self.fallback
        efforts = shown?.efforts ?? (harness == .claudeCode ? Effort.claude : [])
        self.effort = effort ?? shown?.defaultEffort
    }
}
