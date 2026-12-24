import Foundation

nonisolated struct Command: Sendable, Equatable {
    var json: JSON

    private init(_ area: String, _ fields: JSON) {
        var json = fields
        json["area"] = .string(area)
        self.json = json
    }

    private static func chat(_ verb: String, _ chat: AgentRef, _ fields: JSON = [:]) -> Command {
        var json = fields
        json["verb"] = .string(verb)
        json["chat"] = chat.json
        return Command("chat", json)
    }
}

nonisolated extension Command {
    static func send(_ chat: AgentRef, _ prompt: Prompt, queued: Bool) -> Command {
        .chat(queued ? "queue" : "send", chat, ["prompt": prompt.json])
    }

    static func unqueue(_ chat: AgentRef, _ index: Int) -> Command {
        .chat("unqueue", chat, ["index": .integer(index)])
    }

    static func sendNow(_ chat: AgentRef, _ index: Int) -> Command {
        .chat("send_now", chat, ["index": .integer(index)])
    }

    static func interrupt(_ chat: AgentRef) -> Command { .chat("interrupt", chat) }

    static func setModel(_ chat: AgentRef, _ model: String) -> Command {
        .chat("set_model", chat, ["model": .string(model)])
    }

    static func setEffort(_ chat: AgentRef, _ effort: String) -> Command {
        .chat("set_effort", chat, ["effort": .string(effort)])
    }

    static func setPermissionMode(_ chat: AgentRef, _ mode: PermissionMode) -> Command {
        .chat("set_permission_mode", chat, ["mode": .string(mode.rawValue)])
    }

    static func setAcpMode(_ chat: AgentRef, _ mode: String) -> Command {
        .chat("set_acp_mode", chat, ["mode": .string(mode)])
    }

    static func answer(_ chat: AgentRef, ask: Int, _ answer: JSON) -> Command {
        .chat("answer_ask", chat, ["ask": .integer(ask), "answer": answer])
    }

    static func answerQuestions(_ chat: AgentRef, ask: Int, _ answers: [(question: String, labels: [String])]) -> Command {
        .chat("answer_question", chat, [
            "ask": .integer(ask),
            "answers": .array(answers.map { ["question": .string($0.question), "labels": .array($0.labels.map(JSON.string))] }),
        ])
    }

    static func approvePlan(_ chat: AgentRef, ask: Int, _ mode: PermissionMode) -> Command {
        .chat("approve_plan", chat, ["ask": .integer(ask), "mode": .string(mode.rawValue)])
    }

    static func page(_ chat: AgentRef, before: Int, count: Int) -> Command {
        .chat("page", chat, ["before": .integer(before), "count": .integer(count)])
    }

    static func showEarlier(_ chat: AgentRef) -> Command { .chat("show_earlier", chat) }

    static func rewind(_ chat: AgentRef, _ index: Int, _ prompt: Prompt, restoringFiles: Bool) -> Command {
        .chat("rewind", chat, [
            "index": .integer(index),
            "prompt": prompt.json,
            "scope": .string(restoringFiles ? "conversation_and_files" : "conversation"),
        ])
    }

    static func attachImage(_ chat: AgentRef, format: String, bytes: Data) -> Command {
        .chat("attach_image", chat, [
            "image": ["format": .string(format), "bytes": .array(bytes.map { .integer(Int($0)) })]
        ])
    }

    static func forgetImages(_ chat: AgentRef) -> Command { .chat("forget_images", chat) }

    static func readImage(_ image: ChatImage) -> Command {
        Command("chat", ["verb": "read_image", "image": image.json])
    }

    static func mentions(_ environment: String, root: String, query: String, limit: Int) -> Command {
        Command("chat", [
            "verb": "mentions", "environment": .string(environment), "root": .string(root),
            "query": .string(query), "limit": .integer(limit),
        ])
    }

    static func closeChat(_ chat: AgentRef) -> Command { .chat("close", chat) }

    static func openChat(_ chat: AgentRef, _ start: ChatStart) -> Command {
        .chat("open", chat, [
            "start": [
                "harness": .string(start.harness.id), "model": JSON(start.model), "effort": JSON(start.effort),
                "permission_mode": JSON(start.mode?.rawValue), "mcp_servers": nil,
                "acp": ["mode": nil, "options": [], "effort": nil],
                "session": start.origin.json, "messages": [], "notices": [],
            ]
        ])
    }
}

nonisolated struct ChatStart: Sendable, Equatable {
    enum Origin: Sendable, Equatable {
        case new(String)
        case resume(String)
        case fork(String)

        static func fresh() -> Origin { .new(UUID().uuidString.lowercased()) }

        var json: JSON {
            switch self {
            case .new(let id): ["kind": "start", "from": .string(id)]
            case .resume(let id): ["kind": "resume", "from": .string(id)]
            case .fork(let id): ["kind": "fork", "from": .string(id)]
            }
        }
    }

    var harness: Harness
    var model: String?
    var effort: String?
    var mode: PermissionMode?
    var origin = Origin.fresh()
}

nonisolated extension Command {
    private static func session(_ environment: String, _ edit: JSON) -> Command {
        Command("session", ["environment": .string(environment), "edit": edit])
    }

    private static func node(_ environment: String, _ edit: JSON) -> Command {
        Command("node", ["environment": .string(environment), "edit": edit])
    }

    private static func terminal(_ verb: String, _ terminal: AgentRef, _ fields: JSON = [:]) -> Command {
        var json = fields
        json["verb"] = .string(verb)
        json["terminal"] = terminal.json
        return Command("terminal", json)
    }

    static func openSession(_ environment: String, _ session: Int, group: Int?) -> Command {
        .session(environment, [
            "verb": "open", "session": .integer(session), "group": JSON(group), "name": "", "shown": true,
        ])
    }

    static func selectSession(_ environment: String, _ session: Int) -> Command {
        .session(environment, ["verb": "select", "session": .integer(session)])
    }

    static func renameSession(_ environment: String, _ session: Int, _ name: String) -> Command {
        .session(environment, ["verb": "rename", "session": .integer(session), "name": .string(name)])
    }

    static func toggleAttention(_ environment: String, _ session: Int) -> Command {
        .session(environment, ["verb": "toggle_attention", "session": .integer(session)])
    }

    static func closeSession(_ environment: String, _ session: Int) -> Command {
        .session(environment, ["verb": "close", "session": .integer(session)])
    }

    static func captureChanges(_ environment: String, _ session: Int) -> Command {
        Command("changes", [
            "environment": .string(environment), "session": .integer(session), "act": ["verb": "capture"],
        ])
    }

    static func openNode(_ environment: String, _ node: TerminalNode) -> Command {
        .node(environment, [
            "verb": "open",
            "node": [
                "id": .integer(node.id), "title": .string(node.title), "state": .string(node.state.rawValue),
                "harness": JSON(node.harness?.id), "group": JSON(node.group), "text_scale": 1,
                "kind": .string(node.kind.rawValue),
            ],
            "place": ["at": "tab", "anchor": nil],
        ])
    }

    static func closeNode(_ terminal: AgentRef) -> Command {
        .node(terminal.environment, ["verb": "close", "terminal": .integer(terminal.terminal)])
    }

    static func renameNode(_ terminal: AgentRef, _ title: String) -> Command {
        .node(terminal.environment, [
            "verb": "set", "terminal": .integer(terminal.terminal),
            "field": ["field": "title", "value": .string(title)],
        ])
    }

    static func setHarness(_ terminal: AgentRef, _ harness: Harness) -> Command {
        .node(terminal.environment, [
            "verb": "set", "terminal": .integer(terminal.terminal),
            "field": ["field": "harness", "value": .string(harness.id)],
        ])
    }

    static func openShell(_ terminal: AgentRef, directory: String?) -> Command {
        .terminal("open", terminal, ["intent": ["intent": "preset", "preset": "Shell"], "cwd": JSON(directory)])
    }

    static func watch(_ terminal: AgentRef) -> Command { .terminal("watch", terminal) }

    static func unwatch(_ terminal: AgentRef) -> Command { .terminal("unwatch", terminal) }

    static func closeTerminal(_ terminal: AgentRef) -> Command { .terminal("close", terminal) }

    static func write(_ terminal: AgentRef, _ bytes: Data) -> Command {
        .terminal("write", terminal, ["bytes": .array(bytes.map { .integer(Int($0)) }), "by": "user"])
    }

    static func resize(_ terminal: AgentRef, columns: Int, rows: Int, cell: CGSize) -> Command {
        .terminal("resize", terminal, [
            "size": [
                "cols": .integer(columns), "rows": .integer(rows),
                "cell_width_px": .integer(Int(cell.width)), "cell_height_px": .integer(Int(cell.height)),
            ]
        ])
    }
}

nonisolated extension Command {
    static func git(_ environment: String, _ group: Int, _ act: GitAct) -> Command {
        Command("git", ["environment": .string(environment), "group": .integer(group), "act": act.json])
    }

    private static func repo(_ environment: String, _ ask: JSON) -> Command {
        Command("repo", ["environment": .string(environment), "ask": ask])
    }

    static func diff(_ environment: String, root: String, _ change: FileChange) -> Command {
        .repo(environment, ["verb": "diff", "repo": .string(root), "of": ["kind": "working", "change": change.json]])
    }

    static func replaceText(_ environment: String, path: String, expected: String, text: String) -> Command {
        .repo(environment, [
            "verb": "replace_text", "path": .string(path), "expected": .string(expected), "text": .string(text),
        ])
    }

    static func skills(_ environment: String, root: String?) -> Command {
        .repo(environment, ["verb": "chat_skills", "root": JSON(root)])
    }

    static func listFolder(_ environment: String, _ directory: String) -> Command {
        Command("file", ["environment": .string(environment), "ask": ["verb": "list", "dir": .string(directory)]])
    }

    static func readFile(_ environment: String, _ path: String, limit: Int) -> Command {
        Command("file", [
            "environment": .string(environment),
            "ask": ["verb": "read", "path": .string(path), "from": 0, "limit": .integer(limit), "over": "truncate"],
        ])
    }

    static func seen(_ target: AgentRef) -> Command {
        Command("attention", ["verb": "seen", "target": target.json])
    }

    static func dismiss(_ target: AgentRef) -> Command {
        Command("attention", ["verb": "dismiss", "target": target.json])
    }

    static let clearHistory = Command("attention", ["verb": "clear_history"])

    static let refreshUsage = Command("usage", ["verb": "refresh"])

    static func placeUsage(_ environment: String) -> Command {
        Command("usage", ["verb": "place", "spot": ["environment": .string(environment), "root": nil]])
    }

    static func save(settings: JSON) -> Command {
        Command("settings", ["verb": "save", "settings": settings])
    }
}

nonisolated enum GitAct: Sendable, Equatable {
    case refresh
    case stage([String])
    case unstage([String])
    case stageAll
    case unstageAll
    case commit(message: String, push: Bool)
    case push
    case pull
    case fetch
    case discard(FileChange)

    var json: JSON {
        switch self {
        case .refresh: ["verb": "refresh"]
        case .stage(let paths): ["verb": "stage", "paths": .array(paths.map(JSON.string))]
        case .unstage(let paths): ["verb": "unstage", "paths": .array(paths.map(JSON.string))]
        case .stageAll: ["verb": "stage_all"]
        case .unstageAll: ["verb": "unstage_all"]
        case .commit(let message, let push):
            ["verb": "commit", "message": .string(message), "mode": "new", "push": .bool(push)]
        case .push: ["verb": "push"]
        case .pull: ["verb": "pull"]
        case .fetch: ["verb": "fetch"]
        case .discard(let change): ["verb": "discard", "change": change.json]
        }
    }
}
