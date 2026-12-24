import Foundation

nonisolated enum MarkdownBlock: Equatable, Sendable {
    case paragraph(String)
    case heading(level: Int, text: String)
    case code(language: String, text: String)
    case quote([MarkdownBlock])
    case list([MarkdownItem])
    case table(header: [String], rows: [[String]])
    case rule
}

nonisolated struct MarkdownItem: Equatable, Sendable {
    enum Marker: Equatable, Sendable {
        case bullet
        case number(String)
        case task(Bool)
    }

    var marker: Marker
    var depth: Int
    var text: String
}

nonisolated enum Markdown {
    private static let fences = ["```", "~~~"]
    private static let deepestHeading = 6
    private static let indentWidth = 2
    private static let shortestRule = 3

    static func parse(_ text: String) -> [MarkdownBlock] {
        var parser = Parser(lines: text.split(separator: "\n", omittingEmptySubsequences: false).map(String.init))
        return parser.blocks()
    }

    private struct Parser {
        var lines: [String]
        var at = 0

        mutating func blocks() -> [MarkdownBlock] {
            var blocks: [MarkdownBlock] = []
            while at < lines.count {
                let line = lines[at]
                let trimmed = line.trimmingCharacters(in: .whitespaces)
                if trimmed.isEmpty {
                    at += 1
                } else if let fence = fences.first(where: trimmed.hasPrefix) {
                    blocks.append(code(fence, opening: trimmed))
                } else if let heading = heading(trimmed) {
                    blocks.append(heading)
                    at += 1
                } else if isRule(trimmed) {
                    blocks.append(.rule)
                    at += 1
                } else if trimmed.hasPrefix(">") {
                    blocks.append(quote())
                } else if item(line) != nil {
                    blocks.append(list())
                } else if isTable() {
                    blocks.append(table())
                } else {
                    blocks.append(paragraph())
                }
            }
            return blocks
        }

        private mutating func code(_ fence: String, opening: String) -> MarkdownBlock {
            let language = opening.dropFirst(fence.count).trimmingCharacters(in: .whitespaces)
            at += 1
            var body: [String] = []
            while at < lines.count, !lines[at].trimmingCharacters(in: .whitespaces).hasPrefix(fence) {
                body.append(lines[at])
                at += 1
            }
            at += 1
            return .code(language: language, text: body.joined(separator: "\n"))
        }

        private func heading(_ line: String) -> MarkdownBlock? {
            let level = line.prefix { $0 == "#" }.count
            guard (1...deepestHeading).contains(level), line.dropFirst(level).first == " " else { return nil }
            return .heading(level: level, text: line.dropFirst(level).trimmingCharacters(in: .whitespaces))
        }

        private func isRule(_ line: String) -> Bool {
            let marks = line.filter { !$0.isWhitespace }
            guard marks.count >= shortestRule, let mark = marks.first, "-*_".contains(mark) else { return false }
            return marks.allSatisfy { $0 == mark }
        }

        private mutating func quote() -> MarkdownBlock {
            var inner: [String] = []
            while at < lines.count {
                let trimmed = lines[at].trimmingCharacters(in: .whitespaces)
                guard trimmed.hasPrefix(">") else { break }
                let body = trimmed.dropFirst()
                inner.append(String(body.first == " " ? body.dropFirst() : body))
                at += 1
            }
            var parser = Parser(lines: inner)
            return .quote(parser.blocks())
        }

        private func item(_ line: String) -> MarkdownItem? {
            let indent = line.prefix { $0 == " " || $0 == "\t" }.reduce(0) { $0 + ($1 == "\t" ? indentWidth : 1) }
            let body = line.trimmingCharacters(in: .whitespaces)
            let depth = indent / indentWidth
            if let first = body.first, "-*+".contains(first), body.dropFirst().first == " " {
                let text = body.dropFirst(2).trimmingCharacters(in: .whitespaces)
                if text.hasPrefix("[ ] ") { return MarkdownItem(marker: .task(false), depth: depth, text: String(text.dropFirst(4))) }
                if text.lowercased().hasPrefix("[x] ") {
                    return MarkdownItem(marker: .task(true), depth: depth, text: String(text.dropFirst(4)))
                }
                return MarkdownItem(marker: .bullet, depth: depth, text: text)
            }
            let number = body.prefix(while: \.isNumber)
            let rest = body.dropFirst(number.count)
            guard !number.isEmpty, let mark = rest.first, mark == "." || mark == ")", rest.dropFirst().first == " "
            else { return nil }
            return MarkdownItem(
                marker: .number(String(number)), depth: depth, text: rest.dropFirst(2).trimmingCharacters(in: .whitespaces))
        }

        private mutating func list() -> MarkdownBlock {
            var items: [MarkdownItem] = []
            while at < lines.count {
                let line = lines[at]
                if let item = item(line) {
                    items.append(item)
                } else if line.trimmingCharacters(in: .whitespaces).isEmpty {
                    guard at + 1 < lines.count, self.item(lines[at + 1]) != nil else { break }
                } else if line.first?.isWhitespace == true, !items.isEmpty, !opensFence(line) {
                    items[items.count - 1].text += "\n" + line.trimmingCharacters(in: .whitespaces)
                } else {
                    break
                }
                at += 1
            }
            return .list(items)
        }

        private func opensFence(_ line: String) -> Bool {
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            return fences.contains(where: trimmed.hasPrefix)
        }

        private func isTable() -> Bool {
            guard at + 1 < lines.count, lines[at].contains("|") else { return false }
            let marks = lines[at + 1].trimmingCharacters(in: .whitespaces)
            return marks.contains("-") && marks.contains("|") && marks.allSatisfy { "|-: ".contains($0) }
        }

        private mutating func table() -> MarkdownBlock {
            let header = cells(lines[at])
            at += 2
            var rows: [[String]] = []
            while at < lines.count, lines[at].contains("|") {
                var row = cells(lines[at])
                while row.count < header.count { row.append("") }
                rows.append(Array(row.prefix(header.count)))
                at += 1
            }
            return .table(header: header, rows: rows)
        }

        private func cells(_ line: String) -> [String] {
            var body = line.trimmingCharacters(in: .whitespaces)
            if body.hasPrefix("|") { body.removeFirst() }
            if body.hasSuffix("|") { body.removeLast() }
            var cells = [""]
            var isEscaped = false
            for character in body {
                if character == "|" && !isEscaped { cells.append("") } else { cells[cells.count - 1].append(character) }
                isEscaped = character == "\\"
            }
            return cells.map { $0.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: "\\|", with: "|") }
        }

        private mutating func paragraph() -> MarkdownBlock {
            var body = [lines[at].trimmingCharacters(in: .whitespaces)]
            at += 1
            while at < lines.count {
                let line = lines[at]
                let trimmed = line.trimmingCharacters(in: .whitespaces)
                let ends = trimmed.isEmpty || trimmed.hasPrefix(">") || opensFence(line) || heading(trimmed) != nil
                    || item(line) != nil || isRule(trimmed) || isTable()
                if ends { break }
                body.append(trimmed)
                at += 1
            }
            return .paragraph(body.joined(separator: "\n"))
        }
    }
}

nonisolated struct LiveMarkdown {
    private var settled: [MarkdownBlock] = []
    private var settledBytes = 0
    private var text = ""

    private static let gap = "\n\n"

    mutating func blocks(of next: String) -> [MarkdownBlock] {
        if !next.hasPrefix(text) { self = LiveMarkdown() }
        text = next
        let start = next.utf8.index(next.startIndex, offsetBy: settledBytes)
        let open = next[start...]
        if let cut = Self.lastGap(open) {
            settled += Markdown.parse(String(open[..<cut]))
            settledBytes = next.utf8.distance(from: next.startIndex, to: cut)
            return settled + Markdown.parse(String(next[cut...]))
        }
        return settled + Markdown.parse(String(open))
    }

    private static func lastGap(_ text: Substring) -> String.Index? {
        var isFenced = false
        var last: String.Index?
        var start = text.startIndex
        while let end = text[start...].firstIndex(of: "\n") {
            let line = text[start..<end].drop(while: \.isWhitespace)
            if line.hasPrefix("```") || line.hasPrefix("~~~") { isFenced.toggle() }
            let next = text.index(after: end)
            if line.isEmpty, !isFenced, next < text.endIndex, !text[next].isWhitespace, !continuesList(text[next...]) {
                last = next
            }
            start = next
        }
        return last
    }

    private static func continuesList(_ rest: Substring) -> Bool {
        guard let first = rest.first else { return false }
        return first.isNumber || "-*+".contains(first)
    }
}
