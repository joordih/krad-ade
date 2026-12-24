import Foundation

nonisolated struct TerminalParser: Sendable {
    struct Sequence: Equatable, Sendable {
        var parameters: [Int]
        var isPrivate: Bool
        var final: Character

        func parameter(_ index: Int, or fallback: Int) -> Int {
            parameters.indices.contains(index) && parameters[index] > 0 ? parameters[index] : fallback
        }
    }

    enum Action: Equatable, Sendable {
        case print(Character)
        case control(UInt8)
        case escape(UInt8?, UInt8)
        case sequence(Sequence)
    }

    private enum State { case ground, escape, escapeMark(UInt8), sequence, text, textEscape }

    private static let escapeCode: UInt8 = 0x1b
    private static let bell: UInt8 = 0x07
    private static let longestSequence = 256

    private var state = State.ground
    private var collected: [UInt8] = []
    private var pending: [UInt8] = []

    mutating func parse(_ data: Data) -> [Action] {
        var actions: [Action] = []
        for byte in data { take(byte, &actions) }
        return actions
    }

    private mutating func take(_ byte: UInt8, _ actions: inout [Action]) {
        switch state {
        case .ground: ground(byte, &actions)
        case .escape: escape(byte, &actions)
        case .escapeMark(let mark):
            state = .ground
            actions.append(.escape(mark, byte))
        case .sequence: sequence(byte, &actions)
        case .text:
            if byte == Self.bell { state = .ground }
            if byte == Self.escapeCode { state = .textEscape }
        case .textEscape: state = byte == UInt8(ascii: "\\") ? .ground : .text
        }
    }

    private mutating func ground(_ byte: UInt8, _ actions: inout [Action]) {
        if byte == Self.escapeCode {
            pending = []
            state = .escape
        } else if byte < 0x20 || byte == 0x7f {
            pending = []
            actions.append(.control(byte))
        } else if byte < 0x80 {
            pending = []
            actions.append(.print(Character(UnicodeScalar(byte))))
        } else {
            if byte >= 0xc0 { pending = [] }
            pending.append(byte)
            guard let lead = pending.first, lead >= 0xc0 else { return pending = [] }
            let length = lead >= 0xf0 ? 4 : lead >= 0xe0 ? 3 : 2
            guard pending.count == length else { return }
            if let text = String(bytes: pending, encoding: .utf8) { actions += text.map(Action.print) }
            pending = []
        }
    }

    private mutating func escape(_ byte: UInt8, _ actions: inout [Action]) {
        switch byte {
        case UInt8(ascii: "["):
            collected = []
            state = .sequence
        case UInt8(ascii: "]"), UInt8(ascii: "P"), UInt8(ascii: "_"), UInt8(ascii: "^"), UInt8(ascii: "X"): state = .text
        case UInt8(ascii: "("), UInt8(ascii: ")"), UInt8(ascii: "#"), UInt8(ascii: "%"): state = .escapeMark(byte)
        default:
            state = .ground
            actions.append(.escape(nil, byte))
        }
    }

    private mutating func sequence(_ byte: UInt8, _ actions: inout [Action]) {
        guard byte >= 0x40, byte <= 0x7e else {
            if byte < 0x20 { return take(control: byte, &actions) }
            collected.append(byte)
            if collected.count > Self.longestSequence { state = .ground }
            return
        }
        state = .ground
        let text = String(decoding: collected, as: UTF8.self)
        guard !text.contains(where: { "><= !\"'$".contains($0) }) else { return }
        let isPrivate = text.hasPrefix("?")
        let numbers = text.drop { $0 == "?" }.split(omittingEmptySubsequences: false) { ";:".contains($0) }
        let parameters = numbers == [""] ? [] : numbers.map { Int($0) ?? 0 }
        actions.append(
            .sequence(Sequence(parameters: parameters, isPrivate: isPrivate, final: Character(UnicodeScalar(byte)))))
    }

    private mutating func take(control byte: UInt8, _ actions: inout [Action]) {
        if byte == Self.escapeCode { state = .escape } else { actions.append(.control(byte)) }
    }
}
