import Foundation

nonisolated struct TerminalStyle: Equatable, Sendable {
    enum Tone: Equatable, Sendable {
        case standard
        case indexed(Int)
        case rgb(RGB)
    }

    var ink = Tone.standard
    var fill = Tone.standard
    var isBold = false
    var isDim = false
    var isUnderlined = false
    var isInverse = false
}

nonisolated struct TerminalCell: Equatable, Sendable {
    var character: Character = " "
    var style = TerminalStyle()
    var isContinuation = false
}

nonisolated struct TerminalScreen: Sendable {
    typealias Line = [TerminalCell]

    private static let historyLimit = 2_000
    private static let tabStop = 8

    private(set) var columns: Int
    private(set) var rows: Int
    private(set) var history: [Line] = []
    private(set) var lines: [Line]
    private(set) var cursor = (row: 0, column: 0)
    private(set) var showsCursor = true
    private(set) var usesApplicationKeys = false
    private(set) var bracketsPaste = false
    private(set) var replies = Data()

    private var style = TerminalStyle()
    private var region: ClosedRange<Int>
    private var saved: (row: Int, column: Int, style: TerminalStyle) = (0, 0, TerminalStyle())
    private var main: (lines: [Line], cursor: (row: Int, column: Int))?
    private var wrapsNext = false
    private var parser = TerminalParser()

    init(columns: Int, rows: Int) {
        self.columns = columns
        self.rows = rows
        lines = Array(repeating: Array(repeating: TerminalCell(), count: columns), count: rows)
        region = 0...(rows - 1)
    }

    private var blank: TerminalCell { TerminalCell(style: TerminalStyle(fill: style.fill)) }

    private var blankLine: Line { Array(repeating: blank, count: columns) }

    mutating func feed(_ data: Data) {
        for action in parser.parse(data) { perform(action) }
    }

    mutating func takeReplies() -> Data {
        defer { replies = Data() }
        return replies
    }

    mutating func resize(columns: Int, rows: Int) {
        guard columns > 0, rows > 0, columns != self.columns || rows != self.rows else { return }
        func fitted(_ line: Line) -> Line {
            line.count >= columns
                ? Array(line.prefix(columns)) : line + Array(repeating: TerminalCell(), count: columns - line.count)
        }
        while lines.count > rows {
            if cursor.row < lines.count - 1, lines.last?.allSatisfy({ $0.character == " " }) == true {
                lines.removeLast()
            } else {
                remember(lines.removeFirst())
                cursor.row = max(cursor.row - 1, 0)
            }
        }
        self.columns = columns
        self.rows = rows
        lines = lines.map(fitted)
        while lines.count < rows { lines.append(Array(repeating: TerminalCell(), count: columns)) }
        if var main {
            main.lines = Array((main.lines.map(fitted) + Array(repeating: fitted([]), count: rows)).prefix(rows))
            self.main = main
        }
        region = 0...(rows - 1)
        cursor = (min(cursor.row, rows - 1), min(cursor.column, columns - 1))
        wrapsNext = false
    }

    private mutating func remember(_ line: Line) {
        guard main == nil else { return }
        history.append(line)
        if history.count > Self.historyLimit { history.removeFirst(history.count - Self.historyLimit) }
    }

    private mutating func perform(_ action: TerminalParser.Action) {
        switch action {
        case .print(let character): print(character)
        case .control(let code): control(code)
        case .escape(let mark, let code): escape(mark, code)
        case .sequence(let sequence): sequence.isPrivate ? setMode(sequence) : control(sequence)
        }
    }

    private mutating func print(_ character: Character) {
        let width = character.terminalWidth
        if width == 0 {
            let column = max(cursor.column - (wrapsNext ? 0 : 1), 0)
            let joined = String(lines[cursor.row][column].character) + String(character)
            if joined.count == 1 { lines[cursor.row][column].character = Character(joined) }
            return
        }
        if wrapsNext || cursor.column + width > columns {
            cursor.column = 0
            lineFeed()
        }
        lines[cursor.row][cursor.column] = TerminalCell(character: character, style: style)
        if width == 2, cursor.column + 1 < columns {
            lines[cursor.row][cursor.column + 1] = TerminalCell(style: style, isContinuation: true)
        }
        wrapsNext = cursor.column + width >= columns
        cursor.column = min(cursor.column + width, columns - 1)
    }

    private mutating func control(_ code: UInt8) {
        switch code {
        case 0x08: cursor.column = max(cursor.column - 1, 0)
        case 0x09: cursor.column = min((cursor.column / Self.tabStop + 1) * Self.tabStop, columns - 1)
        case 0x0a, 0x0b, 0x0c: lineFeed()
        case 0x0d: cursor.column = 0
        default: return
        }
        wrapsNext = false
    }

    private mutating func lineFeed() {
        wrapsNext = false
        if cursor.row == region.upperBound {
            scrollUp(1)
        } else {
            cursor.row = min(cursor.row + 1, rows - 1)
        }
    }

    private mutating func scrollUp(_ count: Int) {
        for _ in 0..<min(count, region.count) {
            let line = lines.remove(at: region.lowerBound)
            if region.lowerBound == 0 { remember(line) }
            lines.insert(blankLine, at: region.upperBound)
        }
    }

    private mutating func scrollDown(_ count: Int) {
        for _ in 0..<min(count, region.count) {
            lines.remove(at: region.upperBound)
            lines.insert(blankLine, at: region.lowerBound)
        }
    }

    private mutating func escape(_ mark: UInt8?, _ code: UInt8) {
        guard mark == nil else { return }
        switch code {
        case UInt8(ascii: "7"): saved = (cursor.row, cursor.column, style)
        case UInt8(ascii: "8"): restore()
        case UInt8(ascii: "D"): lineFeed()
        case UInt8(ascii: "E"):
            cursor.column = 0
            lineFeed()
        case UInt8(ascii: "M"):
            if cursor.row == region.lowerBound { scrollDown(1) } else { cursor.row = max(cursor.row - 1, 0) }
        case UInt8(ascii: "c"): self = TerminalScreen(columns: columns, rows: rows)
        default: break
        }
    }

    private mutating func restore() {
        cursor = (min(saved.row, rows - 1), min(saved.column, columns - 1))
        style = saved.style
        wrapsNext = false
    }

    private mutating func move(row: Int, column: Int) {
        cursor = (row.clamped(to: 0...(rows - 1)), column.clamped(to: 0...(columns - 1)))
        wrapsNext = false
    }

    private mutating func control(_ sequence: TerminalParser.Sequence) {
        let count = max(sequence.parameter(0, or: 1), 1)
        switch sequence.final {
        case "A": move(row: cursor.row - count, column: cursor.column)
        case "B", "e": move(row: cursor.row + count, column: cursor.column)
        case "C", "a": move(row: cursor.row, column: cursor.column + count)
        case "D": move(row: cursor.row, column: cursor.column - count)
        case "E": move(row: cursor.row + count, column: 0)
        case "F": move(row: cursor.row - count, column: 0)
        case "G", "`": move(row: cursor.row, column: count - 1)
        case "d": move(row: count - 1, column: cursor.column)
        case "H", "f": move(row: count - 1, column: max(sequence.parameter(1, or: 1), 1) - 1)
        case "J": eraseScreen(sequence.parameter(0, or: 0))
        case "K": eraseLine(sequence.parameter(0, or: 0))
        case "L", "M": shiftLines(count, inserts: sequence.final == "L")
        case "P":
            lines[cursor.row].removeSubrange(cursor.column..<min(cursor.column + count, columns))
            lines[cursor.row] += Array(repeating: blank, count: columns - lines[cursor.row].count)
        case "@":
            lines[cursor.row].insert(contentsOf: Array(repeating: blank, count: min(count, columns)), at: cursor.column)
            lines[cursor.row] = Array(lines[cursor.row].prefix(columns))
        case "X":
            for column in cursor.column..<min(cursor.column + count, columns) { lines[cursor.row][column] = blank }
        case "S": scrollUp(count)
        case "T": scrollDown(count)
        case "m": applyStyle(sequence.parameters)
        case "r":
            let top = (count - 1).clamped(to: 0...(rows - 1))
            let bottom = (sequence.parameter(1, or: rows) - 1).clamped(to: 0...(rows - 1))
            if top < bottom { region = top...bottom }
            move(row: 0, column: 0)
        case "s": saved = (cursor.row, cursor.column, style)
        case "u": restore()
        case "n" where count == 6: replies.append(Data("\u{1b}[\(cursor.row + 1);\(cursor.column + 1)R".utf8))
        case "n" where count == 5: replies.append(Data("\u{1b}[0n".utf8))
        case "c": replies.append(Data("\u{1b}[?1;2c".utf8))
        default: break
        }
    }

    private mutating func eraseScreen(_ mode: Int) {
        switch mode {
        case 0:
            eraseLine(0)
            for row in (cursor.row + 1)..<max(rows, cursor.row + 1) { lines[row] = blankLine }
        case 1:
            eraseLine(1)
            for row in 0..<cursor.row { lines[row] = blankLine }
        case 3: history = []
        default: lines = Array(repeating: blankLine, count: rows)
        }
    }

    private mutating func eraseLine(_ mode: Int) {
        let range = switch mode {
        case 0: cursor.column..<columns
        case 1: 0..<(cursor.column + 1)
        default: 0..<columns
        }
        for column in range { lines[cursor.row][column] = blank }
    }

    private mutating func shiftLines(_ count: Int, inserts: Bool) {
        guard region.contains(cursor.row) else { return }
        for _ in 0..<min(count, region.upperBound - cursor.row + 1) {
            lines.remove(at: inserts ? region.upperBound : cursor.row)
            lines.insert(blankLine, at: inserts ? cursor.row : region.upperBound)
        }
    }

    private mutating func setMode(_ sequence: TerminalParser.Sequence) {
        guard sequence.final == "h" || sequence.final == "l" else { return }
        let isOn = sequence.final == "h"
        for mode in sequence.parameters {
            switch mode {
            case 1: usesApplicationKeys = isOn
            case 25: showsCursor = isOn
            case 47, 1047, 1049: isOn ? enterAlternate() : leaveAlternate()
            case 2004: bracketsPaste = isOn
            default: break
            }
        }
    }

    private mutating func enterAlternate() {
        guard main == nil else { return }
        main = (lines, cursor)
        lines = Array(repeating: blankLine, count: rows)
        move(row: 0, column: 0)
    }

    private mutating func leaveAlternate() {
        guard let main else { return }
        self.main = nil
        lines = main.lines
        region = 0...(rows - 1)
        move(row: main.cursor.row, column: main.cursor.column)
    }

    private mutating func applyStyle(_ parameters: [Int]) {
        var codes = parameters.isEmpty ? [0] : parameters
        while !codes.isEmpty {
            let code = codes.removeFirst()
            switch code {
            case 0: style = TerminalStyle()
            case 1: style.isBold = true
            case 2: style.isDim = true
            case 4: style.isUnderlined = true
            case 7: style.isInverse = true
            case 22: (style.isBold, style.isDim) = (false, false)
            case 24: style.isUnderlined = false
            case 27: style.isInverse = false
            case 30...37: style.ink = .indexed(code - 30)
            case 38: style.ink = Self.extended(&codes) ?? style.ink
            case 39: style.ink = .standard
            case 40...47: style.fill = .indexed(code - 40)
            case 48: style.fill = Self.extended(&codes) ?? style.fill
            case 49: style.fill = .standard
            case 90...97: style.ink = .indexed(code - 82)
            case 100...107: style.fill = .indexed(code - 92)
            default: break
            }
        }
    }

    private static func extended(_ codes: inout [Int]) -> TerminalStyle.Tone? {
        guard let kind = codes.first else { return nil }
        codes.removeFirst()
        if kind == 5, let index = codes.first {
            codes.removeFirst()
            return .indexed(index)
        }
        guard kind == 2, codes.count >= 3 else { return nil }
        let parts = codes.prefix(3).map { UInt32($0.clamped(to: 0...255)) }
        codes.removeFirst(3)
        return .rgb(RGB(parts[0] << 16 | parts[1] << 8 | parts[2]))
    }
}

nonisolated extension Character {
    private static let wide: [ClosedRange<UInt32>] = [
        0x1100...0x115f, 0x2e80...0x303e, 0x3041...0xa4cf, 0xac00...0xd7a3, 0xf900...0xfaff, 0xfe30...0xfe6f,
        0xff00...0xff60, 0xffe0...0xffe6, 0x1f300...0x1f64f, 0x1f680...0x1f6ff, 0x1f900...0x1f9ff, 0x20000...0x3fffd,
    ]

    var terminalWidth: Int {
        guard let scalar = unicodeScalars.first else { return 0 }
        switch scalar.properties.generalCategory {
        case .nonspacingMark, .enclosingMark, .format: return 0
        default: return Self.wide.contains { $0.contains(scalar.value) } ? 2 : 1
        }
    }
}
