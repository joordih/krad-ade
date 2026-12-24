import Observation
import SwiftUI

@Observable
final class MessageEdit {
    enum Stage { case writing, askingFiles, sent }

    let index: Int
    let original: String
    let mentions: [Mention]
    private let quoted: String
    private let length: Int
    var text: String
    var stage = Stage.writing

    init(index: Int, message: ChatMessage, length: Int) {
        self.index = index
        self.length = length
        mentions = message.mentions
        let current = Fork.split(message.text)?.current ?? message.text
        original = message.text
        quoted = String(message.text.dropLast(current.count))
        text = current
    }

    var prompt: Prompt { Prompt(text: quoted + text, mentions: mentions) }

    func isDone(in chat: ChatModel) -> Bool {
        guard let message = chat.message(at: index) else { return true }
        return stage == .sent && (chat.length < length || message.text != original)
    }
}

struct MessageEditor: View {
    @Bindable var edit: MessageEdit
    var chat: ChatModel
    var onClose: () -> Void

    @Environment(RuntimeStore.self) private var store
    @FocusState private var isFocused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            TextField("Message", text: $edit.text, axis: .vertical)
                .font(.ui())
                .foregroundStyle(Color.strong)
                .focused($isFocused)
                .disabled(edit.stage != .writing)
            HStack(spacing: 8) {
                Spacer()
                switch edit.stage {
                case .writing:
                    Button("Cancel") { withAnimation(.settle) { onClose() } }.buttonStyle(.quiet)
                    Button("Send") { send(restoring: nil) }.buttonStyle(.filled).disabled(edit.prompt.isEmpty)
                case .askingFiles:
                    Button("Cancel") { withAnimation(.settle) { onClose() } }.buttonStyle(.quiet)
                    Button("Keep files") { send(restoring: false) }.buttonStyle(.bordered(.strong))
                    Button("Restore files too") { send(restoring: true) }.buttonStyle(.filled)
                case .sent:
                    Spinner()
                    Text("Sending…").font(.ui(TextSize.small)).foregroundStyle(Color.muted)
                }
            }
            .transition(.face)
        }
        .padding(14)
        .background(Color.raised, in: .rect(cornerRadius: 16))
        .overlay { RoundedRectangle(cornerRadius: 16).strokeBorder(Color.wash) }
        .animation(.morph, value: edit.stage)
        .onAppear { isFocused = true }
        .onChange(of: edit.isDone(in: chat)) { if $1 { onClose() } }
    }

    private func send(restoring: Bool?) {
        if restoring == nil, chat.state.harness.restoresFiles, chat.changedFiles(after: edit.index) {
            edit.stage = .askingFiles
            return
        }
        let before = edit.stage
        edit.stage = .sent
        chat.expectLanding()
        Task {
            let command = Command.rewind(chat.ref, edit.index, edit.prompt, restoringFiles: restoring ?? false)
            if await !store.perform(command) { edit.stage = before }
        }
    }
}
