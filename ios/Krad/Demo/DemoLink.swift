import Foundation

final class DemoLink: RuntimeLink {
    var onStatus: (LinkStatus) -> Void = { _ in }
    var onFeed: (Feed) -> Void = { _ in }

    private static let step = Duration.milliseconds(90)
    private static let pause = Duration.milliseconds(700)
    private static let firstAsk = 100

    private var turns: [AgentRef: Task<Void, Never>] = [:]
    private var lengths: [AgentRef: Int] = [DemoScript.main: 2, DemoScript.asking: 2]
    private var nextAsk = firstAsk
    private var nextId = DemoScript.nextId
    private var active = 1
    private var sessions: [Int: JSON] = [:]
    private var waiting: [Int: CheckedContinuation<Bool, Never>] = [:]
    private var terminals: [AgentRef: (Data) -> Void] = [:]

    func connect() {
        onStatus(.open(.all))
        onFeed(.snapshot(RuntimeSnapshot(json: DemoScript.snapshot)))
    }

    func close() {
        turns.values.forEach { $0.cancel() }
        turns = [:]
        waiting.values.forEach { $0.resume(returning: false) }
        waiting = [:]
        onStatus(.closed)
    }

    func watch(_ terminal: AgentRef, _ hear: @escaping (Data) -> Void) async throws {
        terminals[terminal] = hear
        hear(Data(DemoScript.shell.utf8))
    }

    func unwatch(_ terminal: AgentRef) { terminals[terminal] = nil }

    func ask(_ command: Command) async throws -> JSON {
        try? await Task.sleep(for: Self.step)
        return DemoScript.answer(command.json)
    }

    func send(_ command: Command) async throws {
        let json = command.json
        switch json["area"].text {
        case "chat": chat(json)
        case "session": session(json["edit"])
        case "node": node(json["edit"])
        case "terminal": terminal(json)
        case "attention":
            if json["verb"].text == "clear_history" {
                emit(["type": "attention_history_cleared"])
            } else {
                emit(["type": "attention_left", "target": json["target"]])
            }
        default: break
        }
    }

    private func emit(_ event: JSON) { onFeed(.event(event)) }

    private func change(_ changes: JSON...) {
        emit(["type": "environment_changed", "environment": .string(DemoScript.environment), "changes": .array(changes)])
    }

    private func session(_ edit: JSON) {
        let id = edit["session"].int ?? 0
        switch edit["verb"].text {
        case "open":
            active = id
            sessions[id] = DemoScript.session(id, group: edit["group"].int ?? 1, name: "", tiles: [])
            change(["change": "session", "index": 0, "session": sessions[id] ?? .null])
        case "select": active = id
        case "rename":
            guard var known = sessions[id] ?? DemoScript.sessions[id] else { return }
            known["name"] = edit["name"]
            sessions[id] = known
            change(["change": "session", "index": 0, "session": known])
        case "close": change(["change": "session_removed", "id": .integer(id)])
        default: break
        }
    }

    private func node(_ edit: JSON) {
        guard edit["verb"].text == "open" else {
            if edit["verb"].text == "close" { change(["change": "node_removed", "id": edit["terminal"]]) }
            return
        }
        nextId += 1
        var known = sessions[active] ?? DemoScript.sessions[active] ?? .null
        let tiles = known["tabs"]["tabs"].items + [DemoScript.tab(edit["node"]["id"].int ?? 0)]
        known["tabs"]["tabs"] = .array(tiles)
        known["last_chat"] = edit["node"]["id"]
        sessions[active] = known
        change(
            ["change": "node", "index": 99, "node": edit["node"]], ["change": "next_id", "next": .integer(nextId)],
            ["change": "session", "index": 0, "session": known])
    }

    private func terminal(_ json: JSON) {
        guard json["verb"].text == "write", let ref = AgentRef(json: json["terminal"]) else { return }
        let bytes = json["bytes"].items.compactMap { $0.int.flatMap(UInt8.init(exactly:)) }
        let shown = bytes == [0x0d] ? Data("\r\n\u{1b}[32m➜\u{1b}[0m ".utf8) : Data(bytes)
        terminals[ref]?(shown)
    }

    private func chat(_ json: JSON) {
        guard let ref = AgentRef(json: json["chat"]) else { return }
        switch json["verb"].text {
        case "open":
            lengths[ref] = lengths[ref] ?? 0
            emit(["type": "chat_opened", "chat": ref.json, "state": state(json["start"])])
        case "send": begin(ref, json["prompt"])
        case "rewind":
            let index = json["index"].int ?? 0
            lengths[ref] = index
            emit(["type": "chat_messages_cut", "chat": ref.json, "len": .integer(index)])
            begin(ref, json["prompt"])
        case "interrupt":
            turns.removeValue(forKey: ref)?.cancel()
            waiting.values.forEach { $0.resume(returning: false) }
            waiting = [:]
            emit(["type": "chat_state", "chat": ref.json, "state": state()])
        case "answer_ask", "answer_question", "approve_plan":
            let ask = json["ask"].int ?? 0
            emit(["type": "chat_ask_settled", "chat": ref.json, "ask": .integer(ask)])
            emit(["type": "attention_left", "target": ref.json])
            guard let turn = waiting.removeValue(forKey: ask) else {
                emit(["type": "chat_state", "chat": ref.json, "state": state()])
                return
            }
            turn.resume(returning: json["answer"]["deny"].isNull)
        default: break
        }
    }

    private func state(_ start: JSON = .null, working: Bool = false) -> JSON {
        var state = DemoScript.state(working: working)
        if let harness = start["harness"].text { state["harness"] = .string(harness) }
        if let model = start["model"].text { state["chosen_model"] = .string(model) }
        if let mode = start["permission_mode"].text { state["permission_mode"] = .string(mode) }
        return state
    }

    private func begin(_ ref: AgentRef, _ prompt: JSON) {
        turns[ref]?.cancel()
        turns[ref] = Task { await play(ref, prompt) }
    }

    private func play(_ ref: AgentRef, _ prompt: JSON) async {
        let from = lengths[ref] ?? 0
        lengths[ref] = from + 2
        emit(["type": "chat_state", "chat": ref.json, "state": state(working: true)])
        emit([
            "type": "chat_message_added", "chat": ref.json, "index": .integer(from),
            "message": DemoScript.user(prompt["text"].text ?? ""),
        ])
        var parts: [JSON] = []
        func show(_ running: Bool = true) {
            emit([
                "type": "chat_message_changed", "chat": ref.json, "index": .integer(from + 1),
                "message": DemoScript.assistant(parts, running: running),
            ])
        }
        for part in DemoScript.steps {
            guard await wait(Self.pause) else { return }
            parts.append(part)
            show()
        }
        nextAsk += 1
        let ask = nextAsk
        emit(DemoScript.ask(ask, ref))
        emit(DemoScript.attention(ref))
        let isAllowed = await withCheckedContinuation { waiting[ask] = $0 }
        guard !Task.isCancelled else { return }
        parts.append(["ask": ["subject": "cargo test", "verdict": isAllowed ? "Allowed" : "Denied"]])
        parts.append(["text": ""])
        show()
        for piece in DemoScript.pieces {
            guard await wait(Self.step) else { return }
            emit(["type": "chat_message_appended", "chat": ref.json, "index": .integer(from + 1), "text": .string(piece)])
        }
        parts[parts.count - 1] = ["text": .string(DemoScript.reply)]
        show(false)
        emit(["type": "chat_state", "chat": ref.json, "state": state()])
    }

    private func wait(_ time: Duration) async -> Bool {
        try? await Task.sleep(for: time)
        return !Task.isCancelled
    }
}
