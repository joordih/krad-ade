import SwiftUI

struct SessionScreen: View {
    var destination: Destination

    @Environment(RuntimeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @State private var selected: Int?
    @State private var sheet: Sheet?
    @State private var renaming: SessionsView.Renaming?

    private enum Sheet: String, Identifiable {
        case changes, files
        var id: String { rawValue }
    }

    private var environment: EnvironmentData? { store.environment(destination.session.environment) }

    private var session: Session? { environment?.session(destination.session.session) }

    var body: some View {
        ZStack {
            Backdrop()
            if let environment, let session {
                content(environment, session)
            } else {
                ContentUnavailableView("This session is closed", image: "layers-01")
            }
        }
        .navigationBarTitleDisplayMode(.inline)
    }

    @ViewBuilder private func content(_ environment: EnvironmentData, _ session: Session) -> some View {
        let nodes = environment.nodes(in: session)
        let shown = nodes.first { $0.id == selected } ?? nodes.first { $0.id == (destination.terminal ?? session.lastChat) }
            ?? nodes.first
        let group = environment.group(session.group)
        ZStack {
            if let shown {
                page(shown, environment, group).id(shown.id).transition(.opacity.animation(.snap))
            } else {
                ContentUnavailableView {
                    Label("Nothing is open", image: "layers-01")
                } actions: {
                    Button("New chat") { openChat(environment, session) }.buttonStyle(.filled)
                }
            }
        }
        .safeAreaBar(edge: .top, spacing: 0) {
            if nodes.count > 1, let shown {
                SessionTabs(nodes: nodes, environment: environment.name, selected: shown.id) { selected = $0 }
            }
        }
        .toolbar { toolbar(environment, session, group) }
        .modifier(RenameAlert(renaming: $renaming))
        .sheet(item: $sheet) { sheet in
            if let group {
                switch sheet {
                case .changes: ChangesView(environment: environment, group: group)
                case .files: FilesView(environment: environment, group: group)
                }
            }
        }
        .onChange(of: shown?.id, initial: true) {
            router.visible = shown.map { AgentRef(environment: environment.name, terminal: $0.id) }
        }
        .onDisappear { router.visible = nil }
        .task(id: session.id) { await store.perform(.selectSession(environment.name, session.id)) }
        .task(id: attentionTarget(shown, environment)) {
            if let target = attentionTarget(shown, environment) { await store.perform(.seen(target)) }
        }
    }

    private func attentionTarget(_ node: TerminalNode?, _ environment: EnvironmentData) -> AgentRef? {
        guard let node else { return nil }
        let ref = AgentRef(environment: environment.name, terminal: node.id)
        return store.attention.kind(of: ref) == .finished ? ref : nil
    }

    @ViewBuilder private func page(_ node: TerminalNode, _ environment: EnvironmentData, _ group: TerminalGroup?) -> some View {
        let ref = AgentRef(environment: environment.name, terminal: node.id)
        switch node.kind {
        case .chat:
            ChatView(chat: store.chat(ref), environment: environment, group: group) { index in
                Task {
                    if let fork = await store.fork(store.chat(ref), at: index) { selected = fork.terminal }
                }
            }
        case .terminal:
            TerminalPage(terminal: ref)
        case .file, .other:
            ContentUnavailableView(
                node.title, image: "file-01", description: Text("This tab opens in Krad on your computer."))
        }
    }

    @ToolbarContentBuilder
    private func toolbar(_ environment: EnvironmentData, _ session: Session, _ group: TerminalGroup?) -> some ToolbarContent {
        ToolbarItem(placement: .principal) {
            VStack(spacing: 1) {
                Text(session.title(in: environment)).font(.ui(TextSize.row, .semibold)).foregroundStyle(Color.strong)
                if let group { Text(group.name).font(.ui(TextSize.badge)).foregroundStyle(Color.muted) }
            }
            .lineLimit(1)
        }
        if let group {
            ToolbarItem(placement: .topBarTrailing) {
                Button { sheet = .changes } label: {
                    let lines = store.gitStatus(host: environment.host, root: group.root)?.total ?? LineCount()
                    if lines.isEmpty { Image("git-branch") } else { LineCounts(lines: lines) }
                }
                .tint(Color.strong)
                .accessibilityLabel("Changes")
            }
        }
        ToolbarItem(placement: .topBarTrailing) {
            Menu {
                Section {
                    Button("New chat", icon: "bubble-chat") { openChat(environment, session) }
                    Button("New terminal", icon: "computer-terminal-01") { openShell(environment, session) }
                }
                .disabled(!store.permissions.drive)
                if group != nil { Button("Files", icon: "folder-01") { sheet = .files } }
                Button("Rename", icon: "pencil-edit-01") {
                    renaming = .init(session: destination.session, name: session.title(in: environment))
                }
                if let selected = selected ?? session.lastChat, session.terminals.count > 1 {
                    Button("Close tab", icon: "minus-sign") {
                        self.selected = nil
                        Task { await store.close(AgentRef(environment: environment.name, terminal: selected)) }
                    }
                }
                Button("Close session", icon: "cancel-01", role: .destructive) {
                    dismiss()
                    store.close(session, in: environment.name)
                }
            } label: {
                Image("more-horizontal")
            }
            .tint(Color.strong)
            .accessibilityLabel("Session actions")
        }
    }

    private func openChat(_ environment: EnvironmentData, _ session: Session) {
        let node = environment.nodes(in: session).first { $0.kind == .chat }
        let harness = (node?.harness ?? Harness.preferred(settings: store.settings)).forChat
        Task {
            await store.perform(.selectSession(environment.name, session.id))
            let ref = await store.openChat(in: environment.name, group: session.group, store.defaults(for: harness))
            if let ref { selected = ref.terminal }
        }
    }

    private func openShell(_ environment: EnvironmentData, _ session: Session) {
        Task {
            await store.perform(.selectSession(environment.name, session.id))
            if let ref = await store.openShell(in: environment.name, group: session.group) { selected = ref.terminal }
        }
    }
}

private struct SessionTabs: View {
    var nodes: [TerminalNode]
    var environment: String
    var selected: Int
    var onSelect: (Int) -> Void

    @Environment(RuntimeStore.self) private var store
    @Namespace private var pill

    var body: some View {
        ScrollViewReader { reader in
            ScrollView(.horizontal) {
                HStack(spacing: 2) { ForEach(nodes) { tab($0).id($0.id) } }
                    .padding(4)
                    .glassEffect(.regular, in: .capsule)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
            }
            .scrollIndicators(.hidden)
            .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
            .onChange(of: selected, initial: true) { withAnimation(.snap) { reader.scrollTo(selected, anchor: .center) } }
        }
        .animation(.reflow, value: nodes.map(\.id))
        .sensoryFeedback(.selection, trigger: selected)
    }

    private func tab(_ node: TerminalNode) -> some View {
        let ref = AgentRef(environment: environment, terminal: node.id)
        return Button { withAnimation(.snap) { onSelect(node.id) } } label: {
            HStack(spacing: 6) {
                if let harness = node.harness, node.kind == .chat {
                    HarnessMark(harness: harness, size: 14)
                } else {
                    Icon(node.kind == .terminal ? "computer-terminal-01" : "file-01", size: 14).foregroundStyle(Color.subtle)
                }
                Text(node.title).font(.ui(TextSize.small, .medium)).lineLimit(1)
                    .foregroundStyle(node.id == selected ? Color.strong : .subtle)
                    .frame(maxWidth: 160)
                    .fixedSize()
                if let kind = store.attention.kind(of: ref) {
                    AttentionDot(color: kind.color, size: 6)
                } else if store.chats[ref]?.state.working == true {
                    Spinner(size: 10)
                }
            }
            .padding(.horizontal, 12)
            .frame(height: 34)
            .background {
                if node.id == selected { Capsule().fill(Color.mark).matchedGeometryEffect(id: "pill", in: pill) }
            }
        }
        .buttonStyle(.press(0.96))
        .accessibilityAddTraits(node.id == selected ? .isSelected : [])
    }
}
