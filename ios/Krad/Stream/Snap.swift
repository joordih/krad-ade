import Foundation

nonisolated enum Snap {
    private static let longestWord = 16
    private static let longestRow = 280
    private static let longestNumber = 4
    private static let fences = ["```", "~~~"]
    private static let marks: [Character] = ["#", "`", "~", "-", "*", "+", ">", "_"]
    private static let wordEnds: Set<Character> = [".", ",", "!", "?", ";", ":", ")", "]"]

    static func visible(_ text: String, upTo bytes: Int, holdsRows: Bool) -> Substring {
        var end = atWord(text, boundary(text, bytes))
        if holdsRows {
            let start = lineStart(text[..<end])
            if isOpenRow(text[start..<end]) {
                end = start == text.startIndex ? start : text.index(before: start)
            }
        }
        while true {
            let shown = trimmed(text[..<end])
            let start = lineStart(shown)
            let line = shown[start...].trimmingCharacters(in: .whitespaces)
            if shown.isEmpty || !onlyOpensBlock(line) { return shown }
            end = start
        }
    }

    private static func boundary(_ text: String, _ bytes: Int) -> String.Index {
        guard bytes < text.utf8.count else { return text.endIndex }
        var index = text.utf8.index(text.startIndex, offsetBy: max(bytes, 0))
        while index > text.startIndex, index.samePosition(in: text) == nil { index = text.utf8.index(before: index) }
        return index
    }

    private static func atWord(_ text: String, _ end: String.Index) -> String.Index {
        guard end < text.endIndex, !text[end].isWhitespace else { return end }
        let head = text[..<end]
        let word = head.lastIndex { $0.isWhitespace || wordEnds.contains($0) }.map(text.index(after:)) ?? text.startIndex
        return text[word..<end].utf8.count < longestWord ? word : end
    }

    private static func lineStart(_ text: Substring) -> String.Index {
        text.lastIndex(of: "\n").map(text.index(after:)) ?? text.startIndex
    }

    private static func trimmed(_ text: Substring) -> Substring {
        guard let last = text.lastIndex(where: { !$0.isWhitespace }) else { return text.prefix(0) }
        return text[...last]
    }

    private static func isOpenRow(_ line: Substring) -> Bool {
        line.drop(while: \.isWhitespace).first == "|" && line.utf8.count < longestRow
    }

    private static func onlyOpensBlock(_ line: String) -> Bool {
        guard !line.isEmpty else { return true }
        let number = line.last == "." || line.last == ")" ? String(line.dropLast()) : line
        let isNumber = !number.isEmpty && number.count <= longestNumber && number.allSatisfy { $0.isASCII && $0.isNumber }
        let opensFence = fences.contains(where: line.hasPrefix) && !line.contains(" ")
        return isNumber || opensFence || marks.contains { mark in line.allSatisfy { $0 == mark } }
    }
}
