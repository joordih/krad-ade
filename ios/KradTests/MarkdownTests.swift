import Testing

@testable import Krad

struct MarkdownTests {
    @Test func aStreamParsesLikeTheWholeText() {
        let text = DemoScript.reply
        var live = LiveMarkdown()
        var last: [MarkdownBlock] = []
        for count in stride(from: 1, through: text.count, by: 7) { last = live.blocks(of: String(text.prefix(count))) }
        last = live.blocks(of: text)
        var whole = LiveMarkdown()
        #expect(last == whole.blocks(of: text))
        #expect(last.contains(.heading(level: 2, text: "What changed")))
        #expect(last.contains { if case .table(let header, let rows) = $0 { header.count == 3 && rows.count == 2 } else { false } })
        #expect(last.contains { if case .code(let language, _) = $0 { language == "rust" } else { false } })
    }

    @Test func aPatchKeepsLineNumbers() throws {
        let lines = DiffLine.parse("diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -4,2 +4,2 @@\n kept\n-old\n+new\n")
        let removed = try #require(lines.first { $0.change == .removed })
        let added = try #require(lines.first { $0.change == .added })
        #expect((removed.text, removed.old) == ("old", 5))
        #expect((added.text, added.new) == ("new", 5))
    }
}
