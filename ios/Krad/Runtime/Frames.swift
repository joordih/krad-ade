import Foundation

nonisolated struct TerminalBytes: Sendable, Equatable {
    var terminal: AgentRef
    var bytes: Data
}

nonisolated enum Frame: Sendable, Equatable {
    case message(JSON)
    case terminal(TerminalBytes)
}

nonisolated extension Frame {
    private static let messageKind: UInt8 = 1
    private static let terminalKind: UInt8 = 2
    private static let nameLengthBytes = 2
    private static let terminalIdBytes = 8

    static func encode(_ message: JSON) throws -> Data {
        var frame = Data([messageKind])
        frame.append(try message.encoded())
        return frame
    }

    init?(data: Data) {
        guard let kind = data.first else { return nil }
        let body = data.dropFirst()
        switch kind {
        case Self.messageKind:
            guard let message = try? JSON(data: Data(body)) else { return nil }
            self = .message(message)
        case Self.terminalKind:
            guard let bytes = Self.terminalBytes(body) else { return nil }
            self = .terminal(bytes)
        default:
            return nil
        }
    }

    private static func terminalBytes(_ body: Data) -> TerminalBytes? {
        guard body.count >= nameLengthBytes + terminalIdBytes else { return nil }
        let length = Int(bigEndian(body.prefix(nameLengthBytes)))
        let named = body.dropFirst(nameLengthBytes)
        guard named.count >= length + terminalIdBytes,
            let environment = String(data: Data(named.prefix(length)), encoding: .utf8)
        else { return nil }
        let rest = named.dropFirst(length)
        let terminal = Int(truncatingIfNeeded: bigEndian(rest.prefix(terminalIdBytes)))
        return TerminalBytes(
            terminal: AgentRef(environment: environment, terminal: terminal),
            bytes: Data(rest.dropFirst(terminalIdBytes))
        )
    }

    private static func bigEndian(_ bytes: Data) -> UInt64 {
        bytes.reduce(0) { $0 << UInt8.bitWidth | UInt64($1) }
    }
}
