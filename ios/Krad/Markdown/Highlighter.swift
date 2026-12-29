import SwiftUI

nonisolated enum Highlighter {
    private static let longest = 60_000

    private static let keywords: Set<String> = [
        "abstract", "actor", "any", "as", "async", "await", "break", "case", "catch", "class", "const", "continue",
        "crate", "def", "default", "defer", "del", "do", "elif", "else", "end", "enum", "except", "export", "extends",
        "extension", "extern", "false", "final", "finally", "fn", "for", "from", "func", "function", "guard", "if",
        "impl", "implements", "import", "in", "init", "instanceof", "interface", "internal", "is", "lambda", "let",
        "loop", "match", "mod", "move", "mut", "new", "nil", "none", "None", "null", "override", "package", "pass",
        "private", "protected", "protocol", "pub", "public", "raise", "ref", "return", "self", "Self", "some", "static",
        "struct", "super", "switch", "template", "then", "this", "throw", "throws", "trait", "true", "True", "False",
        "try", "type", "typealias", "typeof", "undefined", "unsafe", "use", "using", "val", "var", "virtual", "void",
        "when", "where", "while", "with", "yield",
    ]

    private static let hashComments: Set<String> = [
        "py", "python", "sh", "bash", "zsh", "shell", "console", "toml", "yaml", "yml", "rb", "ruby", "make",
        "makefile", "dockerfile", "r", "conf", "ini",
    ]

    enum Token: Sendable { case plain, keyword, string, comment, number, type }

    static func tokens(_ code: String, language: String) -> [(range: Range<String.Index>, token: Token)] {
        guard code.utf8.count <= longest else { return [] }
        let usesHash = hashComments.contains(language.lowercased())
        var found: [(Range<String.Index>, Token)] = []
        var at = code.startIndex
        while at < code.endIndex {
            let character = code[at]
            let start = at
            if (usesHash && character == "#") || (!usesHash && code[at...].hasPrefix("//")) {
                at = code[at...].firstIndex(of: "\n") ?? code.endIndex
                found.append((start..<at, .comment))
            } else if code[at...].hasPrefix("/*") {
                at = code[at...].range(of: "*/")?.upperBound ?? code.endIndex
                found.append((start..<at, .comment))
            } else if character == "\"" || character == "`" || character == "'" {
                at = stringEnd(code, from: at, quote: character)
                if at > code.index(after: start) { found.append((start..<at, .string)) }
            } else if character.isLetter || character == "_" {
                at = code[at...].firstIndex { !$0.isLetter && !$0.isNumber && $0 != "_" } ?? code.endIndex
                let word = String(code[start..<at])
                if keywords.contains(word) {
                    found.append((start..<at, .keyword))
                } else if character.isUppercase, word.contains(where: \.isLowercase) {
                    found.append((start..<at, .type))
                }
            } else if character.isNumber {
                at = code[at...].firstIndex { !$0.isHexDigit && $0 != "." && $0 != "_" && $0 != "x" } ?? code.endIndex
                found.append((start..<at, .number))
            } else {
                at = code.index(after: at)
            }
        }
        return found
    }

    private static func stringEnd(_ code: String, from start: String.Index, quote: Character) -> String.Index {
        var at = code.index(after: start)
        while at < code.endIndex {
            let character = code[at]
            if character == "\\" {
                at = code.index(at, offsetBy: 2, limitedBy: code.endIndex) ?? code.endIndex
                continue
            }
            if character == quote { return code.index(after: at) }
            if character == "\n" && quote != "`" { return quote == "'" ? code.index(after: start) : at }
            at = code.index(after: at)
        }
        return quote == "'" ? code.index(after: start) : code.endIndex
    }
}

extension Highlighter {
    static func render(_ code: String, language: String, size: Double = TextSize.mono) -> AttributedString {
        var text = AttributedString()
        var at = code.startIndex
        func add(_ range: Range<String.Index>, _ color: Color) {
            guard !range.isEmpty else { return }
            var piece = AttributedString(code[range])
            piece.foregroundColor = color
            text += piece
        }
        for (range, token) in tokens(code, language: language) {
            add(at..<range.lowerBound, .content)
            add(range, color(of: token))
            at = range.upperBound
        }
        add(at..<code.endIndex, .content)
        text.font = .mono(size)
        return text
    }

    private static func color(of token: Token) -> Color {
        switch token {
        case .plain: .content
        case .keyword: Theme.shared.color(\.keyword)
        case .string: Theme.shared.color(\.string)
        case .comment: Theme.shared.color(\.comment)
        case .number: Theme.shared.color(\.number)
        case .type: Theme.shared.color(\.typeName)
        }
    }
}
