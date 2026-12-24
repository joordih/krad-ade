import SwiftUI

struct AskCard: View {
    var ask: ChatAsk
    var waiting = 1

    private static let declined = "The user declined this"
    private static let tallest = 260.0

    @Environment(RuntimeStore.self) private var store
    @State private var isAnswered = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 9) {
                AttentionDot()
                Text(ask.title).font(.ui(TextSize.row, .medium)).foregroundStyle(Color.strong).lineLimit(2)
                Spacer(minLength: 0)
                if waiting > 1 {
                    Text("1 of \(waiting)").font(.ui(TextSize.caption)).foregroundStyle(Color.muted)
                }
            }
            content
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 16)
        .disabled(isAnswered)
        .opacity(isAnswered ? 0.6 : 1)
        .sensoryFeedback(.success, trigger: isAnswered) { $1 }
    }

    @ViewBuilder private var content: some View {
        switch ask.kind {
        case .permission(_, let kind, let summary, _, let edit):
            details(kind: kind, summary: summary, edits: edit.map { [$0] } ?? [])
            HStack(spacing: 8) {
                Button("Allow once") { answer("allow") }.buttonStyle(.filled)
                if ask.canAllowAlways {
                    Button("Always") { answer("allow_always") }.buttonStyle(.bordered(.strong))
                }
                Spacer(minLength: 0)
                Button("Deny") { deny() }.buttonStyle(.quiet)
            }
        case .acpPermission(let tool, let options):
            details(kind: tool.kind, summary: tool.summary, edits: tool.edits)
            AcpOptions(options: options) { answer(["chosen": .string($0)]) }
        case .questions(let questions):
            QuestionForm(questions: questions) { answers in
                finish(.answerQuestions(ask.chat, ask: ask.id, answers))
            } onSkip: {
                deny()
            }
        case .plan(let plan):
            PlanReview(plan: plan) { mode in
                finish(.approvePlan(ask.chat, ask: ask.id, mode))
            } onChange: { message in
                deny(message)
            }
        case .link(_, let message, let url):
            VStack(alignment: .leading, spacing: 6) {
                Text(message).font(.ui(TextSize.small)).foregroundStyle(Color.content)
                Text(url).font(.mono(TextSize.caption)).foregroundStyle(Color.subtle).textSelection(.enabled).lineLimit(3)
            }
            HStack(spacing: 8) {
                if let link = URL(string: url), link.scheme == "https" {
                    Link("Open link", destination: link)
                        .buttonStyle(.filled)
                        .simultaneousGesture(TapGesture().onEnded { answer("allow") })
                }
                Button("Decline") { deny() }.buttonStyle(.quiet)
            }
        }
    }

    @ViewBuilder private func details(kind: ToolKind, summary: String, edits: [FileEdit]) -> some View {
        if !edits.isEmpty {
            ScrollView {
                VStack(spacing: 8) {
                    ForEach(Array(edits.enumerated()), id: \.offset) { _, edit in
                        VStack(alignment: .leading, spacing: 6) {
                            HStack {
                                Text(edit.path).font(.mono(TextSize.caption)).foregroundStyle(Color.subtle)
                                    .lineLimit(1).truncationMode(.head)
                                Spacer(minLength: 8)
                                LineCounts(lines: LineCount(added: edit.added, removed: edit.removed))
                            }
                            DiffView(lines: DiffLine.lines(of: edit), language: (edit.path as NSString).pathExtension)
                                .clipShape(.rect(cornerRadius: 8))
                        }
                    }
                }
            }
            .frame(maxHeight: Self.tallest)
            .fixedSize(horizontal: false, vertical: true)
            .scrollBounceBehavior(.basedOnSize)
        } else if !summary.isEmpty {
            ScrollView {
                Text(kind == .shell ? Highlighter.render(summary, language: "sh") : AttributedString(summary))
                    .font(.mono())
                    .foregroundStyle(Color.content)
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(12)
            }
            .frame(maxHeight: Self.tallest)
            .fixedSize(horizontal: false, vertical: true)
            .scrollBounceBehavior(.basedOnSize)
            .background(Color.panel, in: .rect(cornerRadius: 10))
        }
    }

    private func answer(_ answer: JSON) { finish(.answer(ask.chat, ask: ask.id, answer)) }

    private func deny(_ message: String = declined) { answer(["deny": ["message": .string(message)]]) }

    private func finish(_ command: Command) {
        isAnswered = true
        Task {
            if await !store.perform(command) { isAnswered = false }
        }
    }
}

private struct AcpOptions: View {
    var options: [PermissionOption]
    var onPick: (String) -> Void

    private static let order = ["allow_once", "allow_always", "reject_once", "reject_always"]

    private var sorted: [PermissionOption] {
        options.sorted { (Self.order.firstIndex(of: $0.kind) ?? .max) < (Self.order.firstIndex(of: $1.kind) ?? .max) }
    }

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 8) {
                ForEach(sorted) { option in
                    let button = Button(option.name) { onPick(option.id) }
                    if option.id == sorted.first?.id {
                        button.buttonStyle(.filled)
                    } else if option.kind.hasPrefix("allow") {
                        button.buttonStyle(.bordered(.strong))
                    } else {
                        button.buttonStyle(.quiet)
                    }
                }
            }
        }
        .scrollIndicators(.hidden)
        .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
    }
}

private struct PlanReview: View {
    var plan: String
    var onApprove: (PermissionMode) -> Void
    var onChange: (String) -> Void

    private static let declined = "The user declined this plan."
    private static let tallest = 340.0

    @State private var changes = ""

    private var wanted: String { changes.trimmingCharacters(in: .whitespacesAndNewlines) }

    var body: some View {
        ScrollView {
            StaticMarkdown(text: plan, size: TextSize.row).foregroundStyle(Color.content).padding(12)
        }
        .frame(maxHeight: Self.tallest)
        .fixedSize(horizontal: false, vertical: true)
        .background(Color.panel, in: .rect(cornerRadius: 10))
        TextField("Suggest changes to the plan…", text: $changes, axis: .vertical)
            .font(.ui(TextSize.row))
            .lineLimit(1...4)
        HStack(spacing: 8) {
            Menu("Approve plan…") {
                Button("Approve manually") { onApprove(.manual) }
                Button("Accept edits") { onApprove(.acceptEdits) }
                Button("Auto") { onApprove(.auto) }
            }
            .buttonStyle(.filled)
            Spacer(minLength: 0)
            Button(wanted.isEmpty ? "Decline plan" : "Request changes") {
                onChange(wanted.isEmpty ? Self.declined : wanted)
            }
            .buttonStyle(.quiet)
        }
    }
}
