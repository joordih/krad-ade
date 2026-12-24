import SwiftUI

enum InlineText {
    private final class Entry {
        let text: AttributedString
        init(_ text: AttributedString) { self.text = text }
    }

    private static let cache: NSCache<NSString, Entry> = {
        let cache = NSCache<NSString, Entry>()
        cache.countLimit = 2_000
        return cache
    }()

    private static let codeShrink = 1.5

    static func render(_ source: String, size: Double, weight: TextWeight = .regular) -> AttributedString {
        let key = "\(Theme.shared.version)|\(size)|\(weight)|\(source)" as NSString
        if let known = cache.object(forKey: key) { return known.text }
        var text = parse(source)
        for run in text.runs {
            let intent = run.inlinePresentationIntent ?? []
            let isBold = intent.contains(.stronglyEmphasized)
            if intent.contains(.code) {
                text[run.range].font = .mono(size - codeShrink)
                text[run.range].backgroundColor = .bubble
            } else if intent.contains(.emphasized) {
                text[run.range].font = .uiItalic(size, bold: isBold)
            } else {
                text[run.range].font = .ui(size, isBold ? .semibold : weight)
            }
            if isBold { text[run.range].foregroundColor = .strong }
            if intent.contains(.strikethrough) { text[run.range].strikethroughStyle = .single }
            if run.link != nil {
                text[run.range].foregroundColor = .tint
                text[run.range].underlineStyle = .single
            }
        }
        cache.setObject(Entry(text), forKey: key)
        return text
    }

    private static func parse(_ source: String) -> AttributedString {
        let options = AttributedString.MarkdownParsingOptions(
            interpretedSyntax: .inlineOnlyPreservingWhitespace, failurePolicy: .returnPartiallyParsedIfPossible)
        return (try? AttributedString(markdown: source, options: options)) ?? AttributedString(source)
    }
}
