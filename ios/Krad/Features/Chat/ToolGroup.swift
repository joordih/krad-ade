import SwiftUI

struct ToolGroup: View {
    var calls: [ToolCall]
    var outputs: [String: ToolOutput]
    var isLive: Bool

    @State private var isOpen = false

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Button { withAnimation(.fold) { isOpen.toggle() } } label: {
                HStack(spacing: 6) {
                    Text(ToolCall.summary(of: calls)).foregroundStyle(Color.subtle)
                        .contentTransition(.numericText())
                    if calls.count == 1, let target = calls.first?.target, !target.isEmpty {
                        Text(target)
                            .font(.mono(TextSize.caption)).foregroundStyle(Color.muted)
                            .lineLimit(1).truncationMode(.middle)
                    }
                    Icon("arrow-right-01", size: 13)
                        .rotationEffect(.degrees(isOpen ? 90 : 0))
                        .foregroundStyle(Color.muted)
                    if isLive { Spinner(size: 11) }
                }
                .font(.ui(TextSize.small))
                .frame(minHeight: 28)
            }
            .buttonStyle(.press(0.98))
            .accessibilityValue(isOpen ? "Expanded" : "Collapsed")
            if isOpen {
                VStack(alignment: .leading, spacing: 8) {
                    ForEach(Array(calls.enumerated()), id: \.offset) { _, call in
                        ToolStep(call: call, output: call.id.flatMap { outputs[$0] }, isAlone: calls.count == 1)
                    }
                }
                .padding(.leading, 12)
                .overlay(alignment: .leading) { Rectangle().fill(Color.wash).frame(width: 1) }
                .transition(.fold)
            }
        }
        .animation(.settle, value: calls.count)
    }
}

private struct ToolStep: View {
    var call: ToolCall
    var output: ToolOutput?
    var isAlone: Bool

    @State private var isOpen = false

    private static let longestOutput = 6_000

    private var hasDetails: Bool {
        !call.edits.isEmpty || output.map { !$0.text.isEmpty || $0.failure != nil } ?? false
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if !isAlone || !call.edits.isEmpty {
                Button { withAnimation(.fold) { isOpen.toggle() } } label: { header }
                    .buttonStyle(.press(0.98))
                    .disabled(!hasDetails || isAlone)
            }
            if isOpen || isAlone { details.transition(.fold) }
        }
    }

    private var header: some View {
        HStack(spacing: 8) {
            Text(call.verb).font(.ui(TextSize.small)).foregroundStyle(Color.muted)
            Text(call.target).font(.mono(TextSize.caption)).foregroundStyle(Color.subtle)
                .lineLimit(1).truncationMode(.middle)
            if output?.failure != nil {
                Text("Error").font(.ui(TextSize.caption)).foregroundStyle(Color.failure)
            } else {
                LineCounts(lines: LineCount(added: call.added, removed: call.removed))
            }
        }
        .frame(minHeight: 26)
    }

    @ViewBuilder private var details: some View {
        ForEach(Array(call.edits.enumerated()), id: \.offset) { _, edit in
            DiffView(lines: DiffLine.lines(of: edit), language: (edit.path as NSString).pathExtension)
                .clipShape(.rect(cornerRadius: 8))
        }
        if let output {
            if !output.text.isEmpty {
                Text(output.text.prefix(Self.longestOutput))
                    .font(.mono(TextSize.caption))
                    .foregroundStyle(Color.subtle)
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(10)
                    .background(Color.panel, in: .rect(cornerRadius: 8))
            }
            if let failure = output.failure {
                Text(failure).font(.ui(TextSize.small)).foregroundStyle(Color.failure)
            }
        }
    }
}

struct LineCounts: View {
    var lines: LineCount

    var body: some View {
        HStack(spacing: 5) {
            if lines.added > 0 {
                RollingNumber(text: "+\(lines.added)", value: Double(lines.added)).foregroundStyle(Color.success)
            }
            if lines.removed > 0 {
                RollingNumber(text: "−\(lines.removed)", value: Double(lines.removed)).foregroundStyle(Color.failure)
            }
        }
        .fixedSize()
    }
}
