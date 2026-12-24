import SwiftUI

struct SessionRow: View {
    var environment: EnvironmentData
    var session: Session
    var showsProject = false

    @Environment(RuntimeStore.self) private var store

    private static let icons = [
        "folder": "folder-01", "terminal": "computer-terminal-01", "book": "book-open-01", "note": "note-01",
        "flag": "flag-02", "branch": "git-branch", "layers": "layers-01", "home": "home-01", "spark": "ai-magic",
        "chat": "bubble-chat", "tasks": "task-done-01", "diamond": "diamond-01", "plug": "plug-socket",
        "people": "user-group", "flow": "flow-connection", "target": "target-02",
    ]

    private var chats: [ChatModel] {
        session.terminals.compactMap { store.chats[AgentRef(environment: environment.name, terminal: $0)] }
    }

    private var attention: AttentionKind? {
        session.terminals
            .compactMap { store.attention.kind(of: AgentRef(environment: environment.name, terminal: $0)) }.min()
    }

    private var isWorking: Bool {
        chats.contains(where: \.state.working) || environment.nodes(in: session).contains { $0.state == .working }
    }

    var body: some View {
        HStack(spacing: 12) {
            mark.frame(width: 22)
            Text(session.title(in: environment)).font(.ui(TextSize.row)).foregroundStyle(Color.strong).lineLimit(1)
            Spacer(minLength: 0)
            if showsProject, let group = environment.group(session.group) {
                Text(group.name).font(.ui(TextSize.small)).foregroundStyle(Color.muted).lineLimit(1)
            }
            if session.isMuted { Icon("notification-off-01", size: 14).foregroundStyle(Color.disabled) }
            if let attention {
                AttentionDot(color: attention.color, size: 8)
            } else if isWorking {
                Spinner(size: 12)
            }
        }
        .frame(minHeight: 44)
        .contentShape(.rect)
        .animation(.pop, value: attention)
        .accessibilityElement(children: .combine)
        .accessibilityValue(status)
    }

    @ViewBuilder private var mark: some View {
        let hue = Color.hue(session.hue)
        if let icon = session.icon.flatMap({ Self.icons[$0] }) {
            Icon(icon, size: 18).foregroundStyle(hue ?? .subtle)
        } else if let harness = environment.nodes(in: session).first(where: { $0.kind == .chat })?.harness {
            Icon(harness.icon, size: 17).foregroundStyle(hue ?? .harness(harness.tone))
        } else {
            Icon("computer-terminal-01", size: 18).foregroundStyle(hue ?? .subtle)
        }
    }

    private var status: String {
        switch attention {
        case .permission, .ask: "Waiting for input"
        case .error: "Failed"
        case .finished: "Finished"
        case nil: isWorking ? "Working" : ""
        }
    }
}

extension Session {
    func title(in environment: EnvironmentData) -> String {
        if !name.isEmpty { return name }
        let node = lastChat.flatMap(environment.node) ?? environment.nodes(in: self).first
        return node.map(\.title).flatMap { $0.isEmpty ? nil : $0 } ?? "Session \(id)"
    }
}
