import SwiftUI

struct ChatView: View {
    var chat: ChatModel
    var environment: EnvironmentData
    var group: TerminalGroup?
    var onFork: (Int) -> Void

    @Environment(RuntimeStore.self) private var store
    @State private var editing: MessageEdit?
    @State private var isAtEnd = true
    @State private var position = ScrollPosition(edge: .bottom)

    private static let width = 720.0
    private static let gap = 18.0
    private static let endSlack = 80.0

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: Self.gap) {
                if chat.hasEarlier { earlier }
                ForEach(Array(chat.messages.enumerated()), id: \.offset) { local, message in
                    row(message, at: chat.from + local).id(chat.from + local)
                }
                ForEach(chat.state.notices, id: \.self) { notice in
                    Text(notice).font(.ui(TextSize.small)).foregroundStyle(Color.muted)
                }
                if let problem = chat.state.problem { ErrorCard(text: problem) }
                if chat.state.working { WorkingRow(chat: chat).transition(.opacity.animation(.fold)) }
            }
            .frame(maxWidth: Self.width)
            .frame(maxWidth: .infinity)
            .padding(.horizontal, 18)
            .padding(.vertical, 16)
        }
        .defaultScrollAnchor(.bottom)
        .scrollPosition($position)
        .scrollDismissesKeyboard(.interactively)
        .simultaneousGesture(TapGesture().onEnded(dismissKeyboard), isEnabled: editing == nil)
        .onScrollGeometryChange(for: Bool.self) { geometry in
            geometry.contentSize.height + geometry.contentInsets.bottom - geometry.visibleRect.maxY < Self.endSlack
                + geometry.contentInsets.bottom
        } action: { _, atEnd in
            isAtEnd = atEnd
        }
        .overlay { if chat.isEmpty && !chat.state.working { EmptyChat(harness: chat.state.harness) } }
        .safeAreaBar(edge: .bottom, spacing: 0) { bottom }
        .animation(.settle, value: chat.messages.count)
        .task(id: chat.ref) { await store.revive(chat.ref) }
        .onChange(of: editing?.isDone(in: chat) ?? false) { if $1 { editing = nil } }
        .onChange(of: chat.landing) { withAnimation(.reflow) { position.scrollTo(edge: .bottom) } }
    }

    private func dismissKeyboard() {
        UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
    }

    private var bottom: some View {
        VStack(spacing: 10) {
            if !isAtEnd {
                Button { withAnimation(.glide) { position.scrollTo(edge: .bottom) } } label: {
                    Icon("arrow-down-01", size: 18).frame(width: 40, height: 40)
                }
                .buttonStyle(.plain)
                .glassEffect(.regular.interactive(), in: .circle)
                .transition(.scale(scale: 0.8).combined(with: .opacity).animation(.pop))
                .accessibilityLabel("Scroll to the end")
            }
            ChatDock(chat: chat, environment: environment, group: group)
        }
        .animation(.pop, value: isAtEnd)
        .padding(.horizontal, 12)
        .padding(.bottom, 8)
        .frame(maxWidth: Self.width + 24)
    }

    private var earlier: some View {
        Button { Task { await store.loadEarlier(chat) } } label: {
            HStack(spacing: 8) {
                if chat.isLoadingEarlier { Spinner(size: 12) }
                Text(chat.isLoadingEarlier ? "Loading earlier messages…" : "Show earlier messages")
            }
            .font(.ui(TextSize.small))
            .foregroundStyle(Color.subtle)
            .frame(maxWidth: .infinity, minHeight: 36)
        }
        .buttonStyle(.press(0.98))
    }

    @ViewBuilder private func row(_ message: ChatMessage, at index: Int) -> some View {
        if let editing, editing.index == index {
            MessageEditor(edit: editing, chat: chat) { self.editing = nil }
        } else if message.isUser {
            UserMessage(
                message: message, isLanding: chat.landing == index,
                canEdit: message.canRewind && chat.allowsEdits && store.permissions.drive
            ) {
                withAnimation(.settle) { editing = MessageEdit(index: index, message: message, length: chat.length) }
            }
        } else {
            AssistantMessage(
                message: message, isLast: index == chat.length - 1,
                canFork: store.permissions.drive
            ) { onFork(index) }
            .equatable()
        }
    }
}

private struct EmptyChat: View {
    var harness: Harness

    var body: some View {
        VStack(spacing: 14) {
            HarnessMark(harness: harness, size: 34).modifier(Bobbing())
            Text("What should we build?").font(.ui(TextSize.title, .medium)).foregroundStyle(Color.subtle)
        }
        .allowsHitTesting(false)
    }
}

struct WorkingRow: View {
    var chat: ChatModel

    private static let second = 1.0
    private static let thousand = 1_000

    var body: some View {
        HStack(spacing: 10) {
            Spinner(size: 12)
            RollingWord(word: chat.activity).sweepingLight()
            if let since = chat.state.workingSince {
                TimelineView(.periodic(from: since, by: Self.second)) { timeline in
                    let seconds = max(timeline.date.timeIntervalSince(since), 0)
                    RollingNumber(
                        text: Duration.seconds(seconds).formatted(
                            .units(allowed: [.hours, .minutes, .seconds], width: .narrow)),
                        value: seconds.rounded(.down)
                    )
                    .foregroundStyle(Color.muted)
                }
                .fixedSize()
            }
        }
        .frame(minHeight: 24)
        .accessibilityElement(children: .combine)
    }
}

struct ErrorCard: View {
    var text: String

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Icon("alert-circle", size: 17)
            Text(text).font(.ui(TextSize.small)).textSelection(.enabled)
        }
        .foregroundStyle(Color.failure)
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.removedFill, in: .rect(cornerRadius: 10))
    }
}
