import SwiftUI

struct ChatDock: View {
    @Bindable var chat: ChatModel
    var environment: EnvironmentData
    var group: TerminalGroup?

    @Environment(RuntimeStore.self) private var store
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var draft = ComposerDraft()
    @State private var isPickingModel = false

    private static let radius = 26.0

    var body: some View {
        VStack(spacing: 8) {
            if !chat.state.queued.isEmpty { QueuedPrompts(chat: chat) }
            GlassEffectContainer {
                ZStack(alignment: .bottom) {
                    if let ask = chat.asks.first, store.permissions.answer {
                        AskCard(ask: ask, waiting: chat.asks.count).id(ask.id).transition(.face)
                    } else {
                        composer.transition(.face)
                    }
                }
                .clipShape(.rect(cornerRadius: Self.radius))
                .glassEffect(.regular, in: .rect(cornerRadius: Self.radius))
            }
        }
        .animation(reduceMotion ? .reduced : .morph, value: chat.asks.first?.id)
        .animation(.settle, value: chat.state.queued)
        .sheet(isPresented: $isPickingModel) {
            ModelSheet(
                harness: chat.state.harness, facts: facts, environment: environment, canSwitchHarness: chat.isEmpty,
                onModel: pick, onEffort: { store.run(.setEffort(chat.ref, $0)) })
        }
    }

    private var facts: ModelFacts { store.facts(for: chat.state, host: environment.host) }

    private var composer: some View {
        Composer(
            draft: draft, place: ComposerPlace(environment: environment.name, root: group?.root),
            commands: chat.state.commands, isWorking: chat.state.working, canSend: store.permissions.drive,
            onSend: send, onStop: { store.run(.interrupt(chat.ref)) }
        ) {
            ComposerChip(label: facts.label, detail: facts.efforts.isEmpty ? nil : Effort.label(facts.effort)) {
                isPickingModel = true
            } icon: {
                HarnessMark(harness: chat.state.harness, size: 14)
            }
            .layoutPriority(-1)
            modes
            if let share = contextShare { ContextRing(share: share, tokens: chat.state.contextTokens ?? 0) }
        }
    }

    @ViewBuilder private var modes: some View {
        if chat.state.harness.setsPermissionMode {
            ModeMenu(mode: chat.state.permissionMode.flatMap(PermissionMode.init) ?? .manual) {
                store.run(.setPermissionMode(chat.ref, $0))
            }
        } else if !chat.state.acpModes.isEmpty {
            Menu {
                ForEach(chat.state.acpModes) { mode in
                    Button(mode.name) { store.run(.setAcpMode(chat.ref, mode.id)) }
                }
            } label: {
                Icon("square-lock-02", size: 16).frame(width: 34, height: 34)
            }
            .foregroundStyle(Color.subtle)
            .accessibilityLabel("Permission mode")
        }
    }

    private var contextShare: Double? {
        guard let tokens = chat.state.contextTokens, let window = chat.state.contextWindow, window > 0 else { return nil }
        return min(Double(tokens) / Double(window), 1)
    }

    private func pick(_ harness: Harness, _ model: String) {
        guard harness != chat.state.harness else { return store.run(.setModel(chat.ref, model)) }
        Task { await store.switchHarness(of: chat, to: harness, model: model) }
    }

    private func send() {
        let taken = draft.take()
        Task {
            if await !store.send(taken, to: chat.ref) { draft.restore(taken) }
        }
    }
}

private struct QueuedPrompts: View {
    var chat: ChatModel

    @Environment(RuntimeStore.self) private var store

    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(chat.state.queued.enumerated()), id: \.offset) { index, prompt in
                HStack(spacing: 4) {
                    Text(prompt.text).font(.ui(TextSize.small)).foregroundStyle(Color.subtle).lineLimit(1)
                    Spacer(minLength: 8)
                    Button("Send now") { store.run(.sendNow(chat.ref, index)) }.buttonStyle(.quiet)
                    Button { store.run(.unqueue(chat.ref, index)) } label: {
                        Icon("cancel-01", size: 14).frame(width: 32, height: 36)
                    }
                    .buttonStyle(.press)
                    .foregroundStyle(Color.muted)
                    .accessibilityLabel("Remove from queue")
                }
                .padding(.leading, 16)
                .padding(.trailing, 6)
            }
        }
        .padding(.vertical, 4)
        .glassEffect(.regular, in: .rect(cornerRadius: 20))
        .transition(.rise)
    }
}

struct ContextRing: View {
    var share: Double
    var tokens: Int

    private static let warning = 0.8
    private static let size = 16.0

    @State private var isShown = false

    var body: some View {
        Button { isShown = true } label: {
            ZStack {
                Circle().stroke(Color.wash, lineWidth: 2)
                Circle().trim(from: 0, to: share)
                    .stroke(share >= Self.warning ? Color.warning : .subtle, style: StrokeStyle(lineWidth: 2, lineCap: .round))
                    .rotationEffect(.degrees(-90))
                    .animation(.drift, value: share)
            }
            .frame(width: Self.size, height: Self.size)
            .frame(width: 30, height: 34)
        }
        .buttonStyle(.press)
        .popover(isPresented: $isShown) {
            Text("\(share.formatted(.percent.precision(.fractionLength(0)))) of the context used · \(tokens.formatted(.number.notation(.compactName))) tokens")
                .font(.ui(TextSize.small))
                .padding(14)
                .presentationCompactAdaptation(.popover)
        }
        .accessibilityLabel("Context used")
        .accessibilityValue(share.formatted(.percent.precision(.fractionLength(0))))
    }
}
