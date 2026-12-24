import Foundation

struct ChatDraft {
    var text: String
    var mentions: [Mention] = []
    var pictures: [Picture] = []

    var isEmpty: Bool { text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && pictures.isEmpty }
}

extension RuntimeStore {
    private static let earlierPage = 40
    private static let mentionLimit = 60
    private static let chatTitle = "New chat"
    private static let shellTitle = "Shell"
    private static let titleLimit = 48
    private static let attachPolls = 100
    private static let attachPause = Duration.milliseconds(50)

    @discardableResult
    func perform(_ commands: Command...) async -> Bool {
        do {
            for command in commands { try await link.send(command) }
            return true
        } catch {
            notice = Notice(error.localizedDescription)
            return false
        }
    }

    func run(_ commands: Command...) {
        Task {
            for command in commands { guard await perform(command) else { return } }
        }
    }

    func send(_ draft: ChatDraft, to ref: AgentRef) async -> Bool {
        let chat = chat(ref)
        let images = await attach(draft.pictures, to: chat)
        guard images.count == draft.pictures.count else { return false }
        let prompt = Prompt(
            text: draft.text.trimmingCharacters(in: .whitespacesAndNewlines),
            mentions: draft.mentions + images.map(Mention.image))
        guard !prompt.isEmpty else { return false }
        if chat.state.working {
            return await perform(.send(ref, prompt, queued: true))
        }
        chat.expectLanding()
        return await perform(.send(ref, prompt, queued: false))
    }

    private func attach(_ pictures: [Picture], to chat: ChatModel) async -> [ChatImage] {
        guard !pictures.isEmpty else { return [] }
        chat.attached = []
        for picture in pictures {
            guard await perform(.attachImage(chat.ref, format: picture.format, bytes: picture.data)) else { return [] }
        }
        for _ in 0..<Self.attachPolls where chat.attached.count < pictures.count {
            try? await Task.sleep(for: Self.attachPause)
        }
        guard chat.attached.count == pictures.count else {
            notice = Notice("The images did not reach your computer.")
            return []
        }
        defer { chat.attached = [] }
        return chat.attached
    }

    func startSession(in environment: String, group: Int?, _ start: ChatStart, draft: ChatDraft?) async -> SessionRef? {
        guard let known = self.environment(environment) else { return nil }
        let session = known.nextSession
        guard
            await perform(
                .openSession(environment, session, group: group), .captureChanges(environment, session)),
            await openChat(in: environment, group: group, start, draft: draft) != nil
        else { return nil }
        if let title = draft.flatMap({ Self.title(for: $0.text) }) {
            await perform(.renameSession(environment, session, title))
        }
        return SessionRef(environment: environment, session: session)
    }

    private static func title(for text: String) -> String? {
        let line = text.split(whereSeparator: \.isNewline).first.map(String.init)?.trimmingCharacters(in: .whitespaces)
        guard let line, !line.isEmpty else { return nil }
        guard line.count > titleLimit else { return line }
        let cut = line.prefix(titleLimit)
        return String(cut[..<(cut.lastIndex(of: " ") ?? cut.endIndex)]) + "…"
    }

    func openChat(in environment: String, group: Int?, _ start: ChatStart, draft: ChatDraft? = nil) async -> AgentRef? {
        guard let id = self.environment(environment)?.nextId else { return nil }
        let node = TerminalNode(
            id: id, title: "\(Self.chatTitle) · \(id)", state: .idle, harness: start.harness, group: group, kind: .chat)
        let ref = AgentRef(environment: environment, terminal: id)
        guard await perform(.openNode(environment, node), .openChat(ref, start)) else { return nil }
        if let draft, !draft.isEmpty { _ = await send(draft, to: ref) }
        return ref
    }

    func openShell(in environment: String, group: Int?) async -> AgentRef? {
        guard let known = self.environment(environment) else { return nil }
        let id = known.nextId
        let node = TerminalNode(
            id: id, title: "\(Self.shellTitle) · \(id)", state: .idle, harness: nil, group: group, kind: .terminal)
        let ref = AgentRef(environment: environment, terminal: id)
        let opened = await perform(
            .openNode(environment, node), .openShell(ref, directory: known.group(group)?.root))
        return opened ? ref : nil
    }

    func revive(_ ref: AgentRef) async {
        guard chats[ref]?.state.alive != true, let node = environment(ref.environment)?.node(ref.terminal) else { return }
        let origin = node.resume.map(ChatStart.Origin.resume) ?? .fresh()
        await perform(.openChat(ref, ChatStart(harness: (node.harness ?? .claudeCode).forChat, origin: origin)))
    }

    func close(_ session: Session, in environment: String) {
        Task {
            for terminal in session.terminals { await close(AgentRef(environment: environment, terminal: terminal)) }
            await perform(.closeSession(environment, session.id))
        }
    }

    func close(_ ref: AgentRef) async {
        try? await link.send(.closeTerminal(ref))
        await perform(.closeNode(ref))
    }

    func loadEarlier(_ chat: ChatModel) async {
        guard !chat.isLoadingEarlier, chat.hasEarlier else { return }
        chat.isLoadingEarlier = true
        defer { chat.isLoadingEarlier = false }
        guard chat.from > 0 else {
            await perform(.showEarlier(chat.ref))
            return
        }
        let answer = try? await link.ask(.page(chat.ref, before: chat.from, count: Self.earlierPage))
        if let page = answer.flatMap(ChatPage.init) { chat.prepend(page) }
    }

    func fork(_ chat: ChatModel, at index: Int) async -> AgentRef? {
        guard let environment = environment(chat.ref.environment),
            let session = environment.session(holding: chat.ref.terminal),
            let fork = Fork(
                messages: chat.messages, state: chat.state, at: index - chat.from,
                agent: chat.state.harness.label(settings: settings))
        else { return nil }
        let mode = chat.state.permissionMode.flatMap(PermissionMode.init)
        var start = ChatStart(
            harness: chat.state.harness, model: chat.state.chosenModel, effort: chat.state.effort, mode: mode)
        await perform(.selectSession(environment.name, session.id))
        switch fork {
        case .whole(let resume):
            start.origin = .fork(resume)
            return await openChat(in: environment.name, group: session.group, start)
        case .quoted(let text):
            return await openChat(in: environment.name, group: session.group, start, draft: ChatDraft(text: text))
        }
    }

    func switchHarness(of chat: ChatModel, to harness: Harness, model: String?) async {
        let start = ChatStart(harness: harness, model: model)
        await perform(.closeChat(chat.ref), .setHarness(chat.ref, harness), .openChat(chat.ref, start))
    }

    func mentions(in environment: String, root: String, matching query: String) async -> [String] {
        let command = Command.mentions(environment, root: root, query: query, limit: Self.mentionLimit)
        guard let answer = try? await link.ask(command) else { return [] }
        return answer["entries"].items.compactMap { $0["path"].text }
    }

    func skills(in environment: String, root: String?) async -> [CommandOffer] {
        guard let answer = try? await link.ask(.skills(environment, root: root)) else { return [] }
        return answer["skills"].items.compactMap { skill in
            skill["name"].text.map { CommandOffer(name: $0, description: skill["description"].text ?? "") }
        }
    }

    func picture(_ image: ChatImage) async -> Data? {
        guard let answer = try? await link.ask(.readImage(image)) else { return nil }
        let bytes = answer["bytes"].items.compactMap { $0.int.flatMap(UInt8.init(exactly:)) }
        return bytes.isEmpty ? nil : Data(bytes)
    }
}

extension RuntimeStore {
    func detected(in environment: EnvironmentData?) -> [Harness] {
        guard let environment else { return [] }
        let isLocal = environment.host["kind"].text == "local"
        let agents = isLocal
            ? hosts["local"].items.first { $0["place"]["place"].text == "native" }?["agents"]
            : hosts["hosts"].items.first { $0["environment"].text == environment.name }?["agents"]
        return (agents?.texts ?? []).map(Harness.init)
    }

    func harnesses(in environment: EnvironmentData?) -> [Harness] {
        Harness.available(
            settings: settings, detected: detected(in: environment), gatewayReady: gateway["state"].text == "ready")
    }

    func offers(for harness: Harness, host: JSON?) -> [ModelOffer] {
        let own = models.filter { $0.harness == harness }
        let here = own.filter { $0.host == host }
        var seen = Set<String>()
        let offers = (here.isEmpty ? own : here).flatMap(\.offers).filter { seen.insert($0.value).inserted }
        guard offers.isEmpty else { return offers }
        return settings["harness_models"][harness.id].texts.compactMap { ModelOffer(json: ["value": .string($0)]) }
    }

    func facts(for state: ChatState, host: JSON?) -> ModelFacts {
        ModelFacts(
            harness: state.harness, chosen: state.chosenModel, running: state.model, effort: state.effort,
            offers: offers(for: state.harness, host: host))
    }

    func defaults(for harness: Harness) -> ChatStart {
        let known = settings["chat_defaults"][harness.id]
        let preferred = settings["model_preferences"]["defaults"][harness.id].text
        return ChatStart(
            harness: harness, model: preferred ?? known["model"].text, effort: known["effort"].text,
            mode: known["mode"].text.flatMap(PermissionMode.init))
    }

    func favorites(of harness: Harness) -> Set<String> {
        Set(settings["model_preferences"]["favorites"][harness.id].texts)
    }

    func toggleFavorite(_ model: String, of harness: Harness) {
        guard !settings.isNull else { return }
        var kept = settings["model_preferences"]["favorites"][harness.id].texts
        if let at = kept.firstIndex(of: model) { kept.remove(at: at) } else { kept.append(model) }
        var changed = settings
        changed["model_preferences"]["favorites"][harness.id] = .array(kept.map(JSON.string))
        settings = changed
        run(.save(settings: changed))
    }
}
