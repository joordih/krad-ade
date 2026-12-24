import SwiftUI

struct MarkdownView: View {
    var blocks: [MarkdownBlock]
    var size = TextSize.body
    var tail: TailFade?

    private static let gap = 12.0

    var body: some View {
        VStack(alignment: .leading, spacing: Self.gap) {
            ForEach(Array(blocks.enumerated()), id: \.offset) { index, block in
                MarkdownBlockView(block: block, size: size, tail: index == blocks.count - 1 ? tail : nil)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

struct StaticMarkdown: View {
    var text: String
    var size = TextSize.body

    var body: some View {
        MarkdownView(blocks: MarkdownCache.blocks(of: text), size: size).textSelection(.enabled)
    }
}

enum MarkdownCache {
    private final class Entry {
        let blocks: [MarkdownBlock]
        init(_ blocks: [MarkdownBlock]) { self.blocks = blocks }
    }

    private static let cache: NSCache<NSString, Entry> = {
        let cache = NSCache<NSString, Entry>()
        cache.countLimit = 400
        return cache
    }()

    static func blocks(of text: String) -> [MarkdownBlock] {
        let key = text as NSString
        if let known = cache.object(forKey: key) { return known.blocks }
        let blocks = Markdown.parse(text)
        cache.setObject(Entry(blocks), forKey: key)
        return blocks
    }
}

private struct MarkdownBlockView: View {
    var block: MarkdownBlock
    var size: Double
    var tail: TailFade?

    private static let headingSteps = [4.0, 2.0, 1.0]
    private static let quoteBar = 2.0
    private static let lineGap = 4.0

    var body: some View {
        switch block {
        case .paragraph(let text):
            line(text)
        case .heading(let level, let text):
            line(text, size: size + (Self.headingSteps[safe: level - 1] ?? 0), weight: .semibold)
                .foregroundStyle(Color.strong)
                .padding(.top, 4)
                .accessibilityAddTraits(.isHeader)
        case .code(let language, let text):
            CodeBlock(language: language, text: text)
        case .quote(let blocks):
            MarkdownView(blocks: blocks, size: size, tail: tail)
                .foregroundStyle(Color.subtle)
                .padding(.leading, 14)
                .overlay(alignment: .leading) {
                    RoundedRectangle(cornerRadius: 1).fill(Color.mark).frame(width: Self.quoteBar)
                }
        case .list(let items):
            VStack(alignment: .leading, spacing: 6) {
                ForEach(Array(items.enumerated()), id: \.offset) { index, item in
                    MarkdownItemView(item: item, size: size, tail: index == items.count - 1 ? tail : nil)
                }
            }
        case .table(let header, let rows):
            MarkdownTable(header: header, rows: rows, size: size)
        case .rule:
            Rectangle().fill(Color.wash).frame(height: 1).padding(.vertical, 4)
        }
    }

    private func line(_ text: String, size: Double? = nil, weight: TextWeight = .regular) -> some View {
        FadingText(text: InlineText.render(text, size: size ?? self.size, weight: weight), tail: tail)
            .lineSpacing(Self.lineGap)
    }
}

private struct MarkdownItemView: View {
    var item: MarkdownItem
    var size: Double
    var tail: TailFade?

    private static let indent = 18.0

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            marker.font(.ui(size)).foregroundStyle(Color.muted).frame(minWidth: 14, alignment: .trailing)
            FadingText(text: InlineText.render(item.text, size: size), tail: tail)
                .lineSpacing(4)
                .strikethrough(item.marker == .task(true), color: .muted)
        }
        .padding(.leading, Double(item.depth) * Self.indent)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder private var marker: some View {
        switch item.marker {
        case .bullet: Text("•")
        case .number(let number): Text("\(number).").monospacedDigit()
        case .task(let isDone):
            Icon(isDone ? "checkmark-circle-02" : "radio-button", size: 15)
                .foregroundStyle(isDone ? Color.success : .muted)
                .alignmentGuide(.firstTextBaseline) { $0[.bottom] - 3 }
        }
    }
}

struct CodeBlock: View {
    var language: String
    var text: String

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(language.isEmpty ? "text" : language).font(.mono(TextSize.badge)).foregroundStyle(Color.muted)
                Spacer()
                CopyButton(text: text)
            }
            .padding(.leading, 12)
            .padding(.trailing, 4)
            .frame(height: 34)
            ScrollView(.horizontal) {
                Text(Highlighter.render(text, language: language))
                    .lineSpacing(3)
                    .fixedSize(horizontal: true, vertical: true)
                    .padding(.horizontal, 12)
                    .padding(.bottom, 12)
                    .textSelection(.enabled)
            }
            .scrollIndicators(.hidden)
            .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
        }
        .background(Color.panel, in: .rect(cornerRadius: 10))
    }
}

private struct MarkdownTable: View {
    var header: [String]
    var rows: [[String]]
    var size: Double

    private static let widest = 240.0

    var body: some View {
        ScrollView(.horizontal) {
            Grid(alignment: .topLeading, horizontalSpacing: 0, verticalSpacing: 0) {
                GridRow { ForEach(header.indices, id: \.self) { cell(header[$0], weight: .semibold) } }
                    .foregroundStyle(Color.strong)
                ForEach(rows.indices, id: \.self) { index in
                    Rectangle().fill(Color.wash).frame(height: 1)
                    GridRow { ForEach(rows[index].indices, id: \.self) { cell(rows[index][$0]) } }
                }
            }
            .background(Color.panel, in: .rect(cornerRadius: 10))
        }
        .scrollIndicators(.hidden)
        .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
    }

    private func cell(_ text: String, weight: TextWeight = .regular) -> some View {
        Text(InlineText.render(text, size: size - 2, weight: weight))
            .frame(maxWidth: Self.widest, alignment: .leading)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
    }
}

extension Array {
    subscript(safe index: Int) -> Element? { indices.contains(index) ? self[index] : nil }
}
