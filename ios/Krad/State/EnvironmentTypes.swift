import Foundation

nonisolated enum AgentState: String, Sendable {
    case idle = "Idle"
    case working = "Working"
    case waiting = "WaitingForInput"
    case done = "Done"
}

nonisolated struct TerminalNode: Sendable, Equatable, Identifiable {
    enum Kind: String, Sendable {
        case terminal = "Terminal"
        case chat = "Chat"
        case file = "File"
        case other = "Extension"
    }

    var id: Int
    var title: String
    var state: AgentState
    var harness: Harness?
    var resume: String?
    var group: Int?
    var kind: Kind
}

nonisolated struct TerminalGroup: Sendable, Equatable, Identifiable {
    var id: Int
    var name: String
    var root: String
}

nonisolated struct Session: Sendable, Equatable, Identifiable {
    var id: Int
    var group: Int?
    var name: String
    var terminals: [Int]
    var hue: String?
    var icon: String?
    var lastChat: Int?
    var isMuted: Bool
}

nonisolated struct EnvironmentData: Sendable, Equatable, Identifiable {
    var name: String
    var title: String?
    var host: JSON
    var nodes: [TerminalNode]
    var groups: [TerminalGroup]
    var sessions: [Session]
    var nextId: Int
    var directories: [Int: String]

    var id: String { name }

    var label: String { title.flatMap { $0.isEmpty ? nil : $0 } ?? name }

    func node(_ id: Int) -> TerminalNode? { nodes.first { $0.id == id } }

    func group(_ id: Int?) -> TerminalGroup? { id.flatMap { wanted in groups.first { $0.id == wanted } } }

    func session(_ id: Int) -> Session? { sessions.first { $0.id == id } }

    func session(holding terminal: Int) -> Session? { sessions.first { $0.terminals.contains(terminal) } }

    func nodes(in session: Session) -> [TerminalNode] { session.terminals.compactMap(node) }

    var nextSession: Int { (sessions.map(\.id).max() ?? 0) + 1 }
}

nonisolated extension TerminalNode {
    init?(json: JSON) {
        guard let id = json["id"].int else { return nil }
        self.init(
            id: id,
            title: json["title"].text ?? "",
            state: json["state"].text.flatMap(AgentState.init) ?? .idle,
            harness: json["harness"].text.map(Harness.init),
            resume: json["resume"].text,
            group: json["group"].int,
            kind: json["kind"].text.flatMap(Kind.init) ?? .terminal
        )
    }
}

nonisolated extension TerminalGroup {
    init?(json: JSON) {
        guard let id = json["id"].int else { return nil }
        self.init(id: id, name: json["name"].text ?? "", root: json["root"].text ?? "")
    }
}

nonisolated extension Session {
    init?(json: JSON) {
        guard let id = json["id"].int else { return nil }
        self.init(
            id: id,
            group: json["group"].int,
            name: json["name"].text ?? "",
            terminals: json["tabs"]["tabs"].items.flatMap { $0["tiles"].items.compactMap { $0["id"].int } },
            hue: json["look"]["color"].text,
            icon: json["look"]["icon"].text,
            lastChat: json["last_chat"].int,
            isMuted: json["attention"].text == "muted"
        )
    }
}

nonisolated extension EnvironmentData {
    init?(json: JSON) {
        guard let name = json["name"].text else { return nil }
        self.init(
            name: name,
            title: json["title"].text,
            host: json["host"].isNull ? ["kind": "local"] : json["host"],
            nodes: json["nodes"].items.compactMap(TerminalNode.init),
            groups: json["groups"].items.compactMap(TerminalGroup.init),
            sessions: json["sessions"].items.compactMap(Session.init),
            nextId: json["next_id"].int ?? 1,
            directories: Dictionary(
                json["meta"].fields.compactMap { key, meta in
                    guard let id = Int(key), let directory = meta["cwd"].text else { return nil }
                    return (id, directory)
                },
                uniquingKeysWith: { $1 }
            )
        )
    }

    mutating func apply(_ change: JSON) {
        let index = change["index"].int ?? .max
        switch change["change"].text {
        case "node":
            nodes.place(TerminalNode(json: change["node"]), at: index)
        case "node_removed":
            nodes.removeAll { $0.id == change["id"].int }
        case "group":
            groups.place(TerminalGroup(json: change["group"]), at: index)
        case "group_removed":
            groups.removeAll { $0.id == change["id"].int }
        case "session":
            sessions.place(Session(json: change["session"]), at: index)
        case "session_removed":
            sessions.removeAll { $0.id == change["id"].int }
        case "next_id":
            nextId = change["next"].int ?? nextId
        case "title":
            title = change["title"].text
        case "host":
            host = change["host"]
        case "meta":
            guard let terminal = change["terminal"].int else { return }
            directories[terminal] = change["meta"]["cwd"].text
        default:
            break
        }
    }
}

nonisolated extension Array where Element: Identifiable {
    mutating func place(_ item: Element?, at index: Int) {
        guard let item else { return }
        removeAll { $0.id == item.id }
        insert(item, at: Swift.min(Swift.max(index, 0), count))
    }
}
