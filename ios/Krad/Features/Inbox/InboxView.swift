import SwiftUI

struct InboxView: View {
    @Environment(RuntimeStore.self) private var store
    @State private var filter: AttentionKind?
    @Namespace private var pill

    private var waiting: [AttentionEntry] { store.attention.waiting.filter { filter == nil || $0.kind == filter } }

    private var history: [AttentionEntry] { store.attention.history.filter { filter == nil || $0.kind == filter } }

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 10) {
                if waiting.isEmpty { empty }
                ForEach(waiting) { InboxCard(entry: $0).transition(.scale(scale: 0.96).combined(with: .opacity)) }
                if !history.isEmpty {
                    HStack {
                        Text("Earlier").font(.ui(TextSize.caption, .medium)).foregroundStyle(Color.muted)
                        Spacer()
                        Button("Clear") { store.run(.clearHistory) }.buttonStyle(.quiet)
                    }
                    .padding(.top, 14)
                    ForEach(history) { HistoryRow(entry: $0) }
                }
            }
            .frame(maxWidth: 720)
            .frame(maxWidth: .infinity)
            .padding(16)
            .animation(.reflow, value: waiting)
        }
        .background { Backdrop() }
        .navigationTitle("Inbox")
        .toolbarTitleDisplayMode(.inlineLarge)
        .safeAreaBar(edge: .top) { filters }
    }

    private var empty: some View {
        VStack(spacing: 12) {
            Icon("notification-01", size: 28).foregroundStyle(Color.disabled)
            Text(filter == nil ? "Nothing is waiting for you." : "No matches for this filter.")
                .font(.ui(TextSize.row)).foregroundStyle(Color.muted)
            if filter != nil { Button("Show all") { withAnimation(.snap) { filter = nil } }.buttonStyle(.quiet) }
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 48)
    }

    private var filters: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 2) {
                chip("All", nil)
                ForEach(AttentionKind.allCases, id: \.self) { chip($0.filter, $0) }
            }
            .padding(4)
            .glassEffect(.regular, in: .capsule)
            .padding(.horizontal, 16)
            .padding(.bottom, 6)
        }
        .scrollIndicators(.hidden)
        .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
        .sensoryFeedback(.selection, trigger: filter)
    }

    private func chip(_ title: String, _ kind: AttentionKind?) -> some View {
        Button { withAnimation(.snap) { filter = kind } } label: {
            Text(title)
                .font(.ui(TextSize.small, .medium))
                .foregroundStyle(filter == kind ? Color.strong : .subtle)
                .padding(.horizontal, 13)
                .frame(height: 34)
                .background {
                    if filter == kind { Capsule().fill(Color.mark).matchedGeometryEffect(id: "pill", in: pill) }
                }
        }
        .buttonStyle(.press(0.96))
        .accessibilityAddTraits(filter == kind ? .isSelected : [])
    }
}

private struct InboxCard: View {
    var entry: AttentionEntry

    @Environment(RuntimeStore.self) private var store
    @Environment(Router.self) private var router

    private var chat: ChatModel? { store.chats[entry.target] }

    private var title: String {
        if let ask = chat?.asks.first, entry.kind == .permission || entry.kind == .ask { return ask.title }
        if !entry.title.isEmpty { return entry.title }
        return store.environment(entry.target.environment)?.node(entry.target.terminal)?.title ?? entry.kind.label
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 8) {
                AttentionDot(color: entry.kind.color, size: 7)
                Text(entry.kind.label).font(.ui(TextSize.caption, .medium)).foregroundStyle(entry.kind.color)
                Text(place).font(.ui(TextSize.caption)).foregroundStyle(Color.muted).lineLimit(1)
                Spacer(minLength: 0)
                Text(entry.at.age()).font(.ui(TextSize.caption)).foregroundStyle(Color.muted)
            }
            Text(title).font(.ui(TextSize.row, .medium)).foregroundStyle(Color.strong)
            if case .permission(_, let kind, let summary, _, _)? = chat?.asks.first?.kind, !summary.isEmpty {
                Text(kind == .shell ? Highlighter.render(summary, language: "sh") : AttributedString(summary))
                    .font(.mono(TextSize.caption)).foregroundStyle(Color.content).lineLimit(4)
                    .padding(10)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Color.panel, in: .rect(cornerRadius: 8))
            }
            actions
        }
        .padding(16)
        .background(Color.raised, in: .rect(cornerRadius: 18))
    }

    private var place: String {
        guard let environment = store.environment(entry.target.environment),
            let session = environment.session(holding: entry.target.terminal)
        else { return entry.target.environment }
        return [environment.group(session.group)?.name, session.title(in: environment)].compactMap { $0 }
            .joined(separator: " · ")
    }

    @ViewBuilder private var actions: some View {
        HStack(spacing: 8) {
            if case .permission? = chat?.asks.first?.kind, let ask = chat?.asks.first, store.permissions.answer {
                Button("Allow once") { store.run(.answer(ask.chat, ask: ask.id, "allow")) }.buttonStyle(.filled)
                if ask.canAllowAlways {
                    Button("Always") { store.run(.answer(ask.chat, ask: ask.id, "allow_always")) }
                        .buttonStyle(.bordered(.strong))
                }
                Button("Deny") {
                    store.run(.answer(ask.chat, ask: ask.id, ["deny": ["message": "The user declined this"]]))
                }
                .buttonStyle(.quiet)
                Spacer(minLength: 0)
                Button("Open") { router.open(entry.target, in: store) }.buttonStyle(.quiet)
            } else {
                Button(entry.kind == .finished ? "Review" : "Open") { router.open(entry.target, in: store) }
                    .buttonStyle(.filled)
                Button("Mark seen") { store.run(.dismiss(entry.target)) }.buttonStyle(.bordered(.strong))
            }
        }
    }
}

private struct HistoryRow: View {
    var entry: AttentionEntry

    @Environment(RuntimeStore.self) private var store
    @Environment(Router.self) private var router

    var body: some View {
        Button { router.open(entry.target, in: store) } label: {
            HStack(spacing: 10) {
                Circle().fill(entry.kind.color.opacity(0.6)).frame(width: 6, height: 6)
                Text(entry.title.isEmpty ? entry.kind.label : entry.title)
                    .font(.ui(TextSize.row)).foregroundStyle(Color.subtle).lineLimit(1)
                Spacer(minLength: 0)
                Text(entry.at.age()).font(.ui(TextSize.caption)).foregroundStyle(Color.muted)
            }
            .frame(minHeight: 40)
        }
        .buttonStyle(.press(0.98))
    }
}
