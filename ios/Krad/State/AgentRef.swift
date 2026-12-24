import Foundation

nonisolated struct AgentRef: Hashable, Sendable, Codable {
    var environment: String
    var terminal: Int
}

nonisolated extension AgentRef {
    init?(json: JSON) {
        guard let environment = json["environment"].text, let terminal = json["terminal"].int else { return nil }
        self.init(environment: environment, terminal: terminal)
    }

    var json: JSON { ["environment": .string(environment), "terminal": .integer(terminal)] }
}

nonisolated struct SessionRef: Hashable, Sendable, Codable {
    var environment: String
    var session: Int
}
