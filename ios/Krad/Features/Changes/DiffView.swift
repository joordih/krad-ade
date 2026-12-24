import SwiftUI

nonisolated struct DiffLine: Equatable, Sendable {
    var change: LineChange
    var text: String
    var old: Int?
    var new: Int?

    private static let headers = ["diff ", "index ", "--- ", "+++ ", "new file", "deleted file", "similarity", "rename ", "old mode", "new mode", "\\"]

    static func lines(of edit: FileEdit) -> [DiffLine] {
        edit.lines.map { DiffLine(change: $0.change, text: $0.text, old: $0.oldLine, new: $0.newLine) }
    }

    static func parse(_ patch: String) -> [DiffLine] {
        var lines: [DiffLine] = []
        var (old, new) = (0, 0)
        var isInside = false
        for raw in patch.split(separator: "\n", omittingEmptySubsequences: false) {
            if raw.hasPrefix("@@") {
                let numbers = raw.split(separator: " ").compactMap { part -> Int? in
                    guard part.first == "-" || part.first == "+" else { return nil }
                    return part.dropFirst().split(separator: ",").first.flatMap { Int($0) }
                }
                (old, new) = (numbers.first ?? 1, numbers.dropFirst().first ?? 1)
                isInside = true
                lines.append(DiffLine(change: .gap, text: String(raw)))
            } else if raw.hasPrefix("diff ") {
                isInside = false
            } else if !isInside, headers.contains(where: raw.hasPrefix) {
                continue
            } else if isInside, let mark = raw.first {
                let text = String(raw.dropFirst())
                switch mark {
                case "+":
                    lines.append(DiffLine(change: .added, text: text, new: new))
                    new += 1
                case "-":
                    lines.append(DiffLine(change: .removed, text: text, old: old))
                    old += 1
                case " ":
                    lines.append(DiffLine(change: .kept, text: text, old: old, new: new))
                    old += 1
                    new += 1
                default: break
                }
            }
        }
        return lines
    }
}

struct DiffView: View {
    var lines: [DiffLine]
    var language: String

    private static let most = 1_500

    private var numberWidth: Double {
        let largest = lines.map { max($0.old ?? 0, $0.new ?? 0) }.max() ?? 0
        return Double(String(largest).count) * 8 + 10
    }

    @State private var visible = 0.0

    var body: some View {
        ScrollView(.horizontal) {
            LazyVStack(alignment: .leading, spacing: 0) {
                ForEach(Array(lines.prefix(Self.most).enumerated()), id: \.offset) { _, line in row(line) }
            }
            .frame(width: max(width, visible), alignment: .leading)
        }
        .scrollIndicators(.hidden)
        .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
        .background(Color.panel)
        .onGeometryChange(for: Double.self) { $0.size.width } action: { visible = $0 }
    }

    private var width: Double {
        let longest = lines.prefix(Self.most).map(\.text.count).max() ?? 0
        return Double(longest) * 7.6 + numberWidth + 40
    }

    private func row(_ line: DiffLine) -> some View {
        HStack(spacing: 8) {
            Text((line.new ?? line.old).map(String.init) ?? "")
                .foregroundStyle(Color.disabled)
                .frame(width: numberWidth, alignment: .trailing)
            Text(mark(line.change)).foregroundStyle(color(line.change)).frame(width: 8)
            if line.change == .gap {
                Text(line.text.isEmpty ? "⋯" : line.text).foregroundStyle(Color.muted)
            } else {
                Text(Highlighter.render(line.text, language: language, size: TextSize.caption))
            }
        }
        .font(.mono(TextSize.caption))
        .lineLimit(1)
        .padding(.vertical, 2)
        .frame(maxWidth: .infinity, minHeight: 20, alignment: .leading)
        .background(fill(line.change))
    }

    private func mark(_ change: LineChange) -> String {
        switch change {
        case .added: "+"
        case .removed: "−"
        case .kept, .gap: ""
        }
    }

    private func color(_ change: LineChange) -> Color { change == .added ? .success : .failure }

    private func fill(_ change: LineChange) -> Color {
        switch change {
        case .added: .addedFill
        case .removed: .removedFill
        case .kept, .gap: .clear
        }
    }
}
