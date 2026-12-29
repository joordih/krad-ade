import SwiftUI

struct UserMessage: View {
    var message: ChatMessage
    var isLanding: Bool
    var canEdit: Bool
    var onEdit: () -> Void

    private static let radius = 16.0
    private static let widest = 460.0

    private var text: String { Fork.split(message.text)?.current ?? message.text }

    private var images: [ChatImage] {
        message.mentions.compactMap {
            if case .image(let image) = $0 { return image }
            return nil
        }
    }

    var body: some View {
        VStack(alignment: .trailing, spacing: 4) {
            VStack(alignment: .leading, spacing: 8) {
                if !images.isEmpty { MessageImages(images: images) }
                if !text.isEmpty {
                    Text(text)
                        .font(.ui())
                        .lineSpacing(4)
                        .foregroundStyle(Color.strong)
                        .textSelection(.enabled)
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .background(Color.bubble, in: .rect(cornerRadius: Self.radius))
            .modifier(LandingGlow(isLanding: isLanding, radius: Self.radius))
            .frame(maxWidth: Self.widest, alignment: .trailing)
            HStack(spacing: 0) {
                if canEdit {
                    Button(action: onEdit) { Icon("pencil-edit-01", size: 16).frame(width: 32, height: 32) }
                        .buttonStyle(.press)
                        .foregroundStyle(Color.muted)
                        .accessibilityLabel("Edit message")
                }
                if !text.isEmpty { CopyButton(text: text) }
            }
        }
        .frame(maxWidth: .infinity, alignment: .trailing)
        .padding(.leading, 40)
    }
}

private struct MessageImages: View {
    var images: [ChatImage]

    @Environment(RuntimeStore.self) private var store
    @State private var loaded: [ChatImage: UIImage] = [:]

    private static let side = 132.0

    var body: some View {
        HStack(spacing: 8) {
            ForEach(images, id: \.self) { image in
                ZStack {
                    RoundedRectangle(cornerRadius: 10).fill(Color.mark)
                    if let shown = loaded[image] {
                        Image(uiImage: shown).resizable().scaledToFill().transition(.opacity.animation(.fold))
                    } else {
                        Spinner()
                    }
                }
                .frame(width: Self.side, height: Self.side)
                .clipShape(.rect(cornerRadius: 10))
                .accessibilityLabel("Attached image")
            }
        }
        .task(id: images) {
            for image in images where loaded[image] == nil {
                loaded[image] = await store.picture(image).flatMap(UIImage.init)
            }
        }
    }
}

struct AssistantMessage: View, Equatable {
    var message: ChatMessage
    var isLast: Bool
    var canFork: Bool
    var onFork: () -> Void

    nonisolated static func == (left: Self, right: Self) -> Bool {
        left.message == right.message && left.isLast == right.isLast && left.canFork == right.canFork
    }

    private enum Piece {
        case text(String)
        case thinking(String)
        case tools([ToolCall])
        case ask(subject: String, verdict: String)
    }

    private var pieces: [Piece] {
        var pieces: [Piece] = []
        for part in message.parts {
            switch part {
            case .text(let text): pieces.append(.text(text))
            case .thinking(let text): pieces.append(.thinking(text))
            case .ask(let subject, let verdict): pieces.append(.ask(subject: subject, verdict: verdict))
            case .tool(let call):
                if case .tools(let calls)? = pieces.last {
                    pieces[pieces.count - 1] = .tools(calls + [call])
                } else {
                    pieces.append(.tools([call]))
                }
            }
        }
        return pieces.isEmpty && !message.text.isEmpty ? [.text(message.text)] : pieces
    }

    var body: some View {
        let pieces = pieces
        VStack(alignment: .leading, spacing: 12) {
            ForEach(Array(pieces.enumerated()), id: \.offset) { index, piece in
                view(piece, isOpen: message.running && index == pieces.count - 1)
            }
            if !message.checklist.isEmpty { ChecklistCard(items: message.checklist) }
            if let error = message.error { ErrorCard(text: error) }
            if !message.running && !message.text.isEmpty { actions.transition(.opacity.animation(.fold)) }
        }
        .foregroundStyle(Color.content)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var actions: some View {
        HStack(spacing: 0) {
            CopyButton(text: message.text)
            if canFork {
                Button(action: onFork) { Icon("git-branch", size: 16).frame(width: 32, height: 32) }
                    .buttonStyle(.press)
                    .foregroundStyle(Color.muted)
                    .accessibilityLabel("Fork chat from here")
            }
        }
        .padding(.leading, -8)
        .padding(.top, -6)
    }

    @ViewBuilder private func view(_ piece: Piece, isOpen: Bool) -> some View {
        switch piece {
        case .text(let text): LiveText(text: text, isLive: isOpen)
        case .thinking(let text): ThinkingRow(text: text, isLive: isOpen)
        case .tools(let calls): ToolGroup(calls: calls, outputs: message.outputs, isLive: isOpen)
        case .ask(let subject, let verdict):
            HStack(spacing: 8) {
                Icon(verdict == "Denied" || verdict == "PlanRejected" ? "cancel-circle" : "checkmark-circle-02", size: 15)
                Text(subject).lineLimit(1).truncationMode(.middle).foregroundStyle(Color.subtle)
                Text(verdictLabel(verdict))
            }
            .font(.ui(TextSize.small))
            .foregroundStyle(Color.muted)
        }
    }
}

private struct ThinkingRow: View {
    var text: String
    var isLive: Bool

    @State private var isOpen = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Button { withAnimation(.fold) { isOpen.toggle() } } label: {
                HStack(spacing: 6) {
                    Text(isLive ? "Thinking" : "Thought").sweepingLight(isLive)
                    Icon("arrow-right-01", size: 13).rotationEffect(.degrees(isOpen ? 90 : 0)).foregroundStyle(Color.muted)
                }
                .font(.ui(TextSize.small))
                .frame(minHeight: 28)
            }
            .buttonStyle(.press(0.98))
            if isOpen {
                StaticMarkdown(text: text, size: TextSize.row)
                    .foregroundStyle(Color.subtle)
                    .padding(.leading, 12)
                    .overlay(alignment: .leading) { Rectangle().fill(Color.wash).frame(width: 1) }
                    .transition(.fold)
            }
        }
    }
}

private struct ChecklistCard: View {
    var items: [ChecklistItem]

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    mark(item.status).frame(width: 16).alignmentGuide(.firstTextBaseline) { $0[.bottom] - 3 }
                    Text(item.text)
                        .strikethrough(item.status == .done, color: .muted)
                        .foregroundStyle(item.status == .active ? Color.strong : item.status == .done ? .muted : .subtle)
                }
                .font(.ui(TextSize.row))
            }
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.panel, in: .rect(cornerRadius: 10))
        .animation(.settle, value: items)
    }

    @ViewBuilder private func mark(_ status: ChecklistItem.Status) -> some View {
        switch status {
        case .done: Icon("checkmark-circle-02", size: 16).foregroundStyle(Color.success).transition(.scale.animation(.pop))
        case .active: Spinner(size: 13, color: .tint)
        case .pending: Icon("radio-button", size: 16).foregroundStyle(Color.disabled)
        }
    }
}
