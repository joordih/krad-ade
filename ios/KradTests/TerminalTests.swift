import Foundation
import Testing

@testable import Krad

struct TerminalTests {
    private func screen(_ text: String, columns: Int = 10, rows: Int = 3) -> TerminalScreen {
        var screen = TerminalScreen(columns: columns, rows: rows)
        for byte in text.utf8 { screen.feed(Data([byte])) }
        return screen
    }

    private func text(_ screen: TerminalScreen) -> [String] {
        screen.lines.map { line in
            String(line.filter { !$0.isContinuation }.map(\.character)).trimmingCharacters(in: .whitespaces)
        }
    }

    @Test func linesWrapAndScrollIntoHistory() {
        let screen = screen("one\r\ntwo\r\nthree\r\nabcdefghijkl")
        #expect(text(screen) == ["three", "abcdefghij", "kl"])
        #expect(screen.history.count == 2)
    }

    @Test func colorsApplyToTheirText() {
        let screen = screen("\u{1b}[1;32mok\u{1b}[0m \u{1b}[38;2;1;2;3mx")
        #expect(screen.lines[0][0].style.ink == .indexed(2))
        #expect(screen.lines[0][0].style.isBold)
        #expect(screen.lines[0][2].style == TerminalStyle())
        #expect(screen.lines[0][3].style.ink == .rgb(RGB(0x010203)))
    }

    @Test func theAlternateScreenGivesBackTheMainOne() {
        let screen = screen("shell\u{1b}[?1049h\u{1b}[2Jvim\u{1b}[?1049l")
        #expect(text(screen)[0] == "shell")
        #expect(screen.cursor.column == 5)
    }

    @Test func wideCharactersTakeTwoCells() {
        let screen = screen("日本")
        #expect(screen.cursor.column == 4)
        #expect(text(screen)[0] == "日本")
    }

    @Test func aProgramCanAskForTheCursor() {
        var screen = screen("ab\u{1b}[6n")
        #expect(screen.takeReplies() == Data("\u{1b}[1;3R".utf8))
        #expect(screen.takeReplies().isEmpty)
    }

    @Test func erasingAndMovingNeverLeaveTheScreen() {
        for final in "ABCDEFGHJKLMPSTXdfr@" {
            for count in ["", "0", "1", "3", "99999"] {
                _ = screen("abc\r\ndef\u{1b}[\(count)\(final)z\u{1b}[\(count);\(count)\(final)z")
            }
        }
    }

    @Test(arguments: [(1, 1), (4, 2), (80, 24)])
    func resizingKeepsTheCursorInside(_ columns: Int, _ rows: Int) {
        var screen = screen("one\r\ntwo\r\nthree")
        screen.resize(columns: columns, rows: rows)
        #expect(screen.lines.count == rows && screen.lines.allSatisfy { $0.count == columns })
        #expect(screen.cursor.row < rows && screen.cursor.column < columns)
        screen.feed(Data("more text\r\n".utf8))
    }
}
