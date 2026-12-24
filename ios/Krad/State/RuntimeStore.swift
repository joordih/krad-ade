import Foundation
import Observation

@Observable
final class RuntimeStore {
    private(set) var status = LinkStatus.connecting
    private(set) var permissions = Permissions.all
    private(set) var hasSnapshot = false
    private(set) var environments: [EnvironmentData] = []
    private(set) var chats: [AgentRef: ChatModel] = [:]
    private(set) var attention = Attention()
    private(set) var usage: [UsageShown] = []
    private(set) var models: [ListedModels] = []
    private(set) var git: [GitRead] = []
    private(set) var hosts = JSON.null
    private(set) var gateway = JSON.null
    private(set) var gitFinished = 0
    var settings = JSON.null
    var notice: Notice?

    @ObservationIgnored let link: any RuntimeLink
    @ObservationIgnored var onSettings: () -> Void = {}
    @ObservationIgnored var onAttention: (AttentionEntry) -> Void = { _ in }

    init(link: any RuntimeLink) {
        self.link = link
        link.onStatus = { [weak self] in self?.follow($0) }
        link.onFeed = { [weak self] in self?.take($0) }
    }

    func environment(_ name: String) -> EnvironmentData? { environments.first { $0.name == name } }

    func gitStatus(host: JSON, root: String) -> GroupGit? {
        git.first { $0.root == root && $0.host == host }?.git
    }

    private func follow(_ status: LinkStatus) {
        self.status = status
        if case .open(let permissions) = status { self.permissions = permissions }
    }

    private func take(_ feed: Feed) {
        switch feed {
        case .snapshot(let snapshot): take(snapshot)
        case .event(let event): apply(event)
        }
    }

    private func take(_ snapshot: RuntimeSnapshot) {
        environments = snapshot.environments
        attention = snapshot.attention
        usage = snapshot.usage
        models = snapshot.models
        git = snapshot.git
        hosts = snapshot.hosts
        settings = snapshot.settings
        gateway = snapshot.gateway
        var kept: [AgentRef: ChatModel] = [:]
        for summary in snapshot.chats {
            let chat = chats[summary.page.chat] ?? ChatModel(ref: summary.page.chat)
            chat.take(summary)
            kept[chat.ref] = chat
        }
        chats = kept
        hasSnapshot = true
        onSettings()
    }

    func chat(_ ref: AgentRef) -> ChatModel {
        if let known = chats[ref] { return known }
        let made = ChatModel(ref: ref)
        chats[ref] = made
        return made
    }

    func apply(_ event: JSON) {
        guard let type = event["type"].text else { return }
        if type.hasPrefix("chat_") { return applyChat(type, event) }
        switch type {
        case "environment_opened":
            guard let opened = EnvironmentData(json: event["environment"]) else { return }
            environments.removeAll { $0.name == opened.name }
            environments.append(opened)
        case "environment_closed":
            environments.removeAll { $0.name == event["environment"].text }
        case "environments_ordered":
            let order = event["order"].texts
            environments = order.compactMap { name in environments.first { $0.name == name } }
        case "environment_changed":
            guard let at = environments.firstIndex(where: { $0.name == event["environment"].text }) else { return }
            var changed = environments[at]
            event["changes"].items.forEach { changed.apply($0) }
            if environments[at] != changed { environments[at] = changed }
        case "settings_changed":
            settings = event["settings"]
            onSettings()
        case "models_listed":
            guard let listed = ListedModels(json: event["listed"]) else { return }
            models.removeAll { $0.host == listed.host && $0.harness == listed.harness }
            models.append(listed)
        case "local_agents_found": localAgentsFound(event)
        case "host_agents_found": hostAgentsFound(event)
        case "gateway_changed": gateway = event["state"]
        case "attention_raised":
            guard let entry = AttentionEntry(json: event, time: "at") else { return }
            attention.raise(entry)
            onAttention(entry)
        case "attention_left":
            guard let target = AgentRef(json: event["target"]) else { return }
            attention.leave(target)
        case "attention_history_cleared": attention.history = []
        case "usage_shown":
            guard let shown = UsageShown(json: event) else { return }
            if let at = usage.firstIndex(where: { $0.id == shown.id }) { usage[at] = shown } else { usage.append(shown) }
        case "git_read":
            guard let read = GitRead(json: event) else { return }
            git.removeAll { $0.host == read.host && $0.root == read.root }
            git.append(read)
        case "git_finished": gitFinished += 1
        case "problem":
            if let message = event["message"].text ?? event["text"].text { notice = Notice(message) }
        default: break
        }
    }

    private func localAgentsFound(_ event: JSON) {
        var local = hosts["local"].items.filter { $0["place"] != event["place"] }
        local.append(["place": event["place"], "agents": event["agents"]])
        hosts["local"] = .array(local)
    }

    private func hostAgentsFound(_ event: JSON) {
        var known = hosts["hosts"].items
        if let at = known.firstIndex(where: { $0["environment"] == event["environment"] }) {
            known[at]["agents"] = event["agents"]
        } else {
            known.append(["environment": event["environment"], "agents": event["agents"]])
        }
        hosts["hosts"] = .array(known)
    }

    private func applyChat(_ type: String, _ event: JSON) {
        guard let ref = AgentRef(json: event["chat"]) else { return }
        if type == "chat_closed" {
            chats[ref] = nil
            return
        }
        let chat = chat(ref)
        let index = event["index"].int ?? 0
        switch type {
        case "chat_opened", "chat_state": chat.state = ChatState(json: event["state"])
        case "chat_message_added", "chat_message_changed": chat.set(ChatMessage(json: event["message"]), at: index)
        case "chat_message_appended": chat.append(event["text"].text ?? "", at: index)
        case "chat_messages_cut": chat.cut(to: event["len"].int ?? 0)
        case "chat_messages_prepended": chat.from += event["count"].int ?? 0
        case "chat_ask":
            guard let ask = ChatAsk(json: event) else { return }
            chat.asks.removeAll { $0.id == ask.id }
            chat.asks.append(ask)
        case "chat_ask_settled": chat.asks.removeAll { $0.id == event["ask"].int }
        case "chat_image_attached":
            guard let image = ChatImage(json: event["image"]), !chat.attached.contains(image) else { return }
            chat.attached.append(image)
        default: break
        }
    }
}

struct Notice: Equatable, Identifiable {
    let id = UUID()
    var text: String

    init(_ text: String) { self.text = text }
}
