import Foundation

nonisolated struct RuntimeError: LocalizedError, Equatable {
    var code: String
    var message: String

    var errorDescription: String? { message }

    static let notConnected = RuntimeError(code: "offline", message: "Not connected to your computer.")
    static let closed = RuntimeError(code: "closed", message: "The connection to your computer closed.")
}

nonisolated struct Permissions: Sendable, Equatable, Codable {
    var read = true
    var drive = true
    var answer = true
    var admin = false

    static let all = Permissions(read: true, drive: true, answer: true, admin: true)
}

nonisolated extension Permissions {
    init(json: JSON) {
        guard !json.isNull else {
            self = .all
            return
        }
        let names = Set(json.texts)
        func grants(_ name: String) -> Bool { names.contains(name) || json[name].isTrue }
        self.init(read: grants("read"), drive: grants("drive"), answer: grants("answer"), admin: grants("admin"))
    }
}

nonisolated enum LinkStatus: Sendable, Equatable {
    case connecting
    case open(Permissions)
    case waiting(seconds: Double)
    case refused(String)
    case incompatible(String)
    case closed

    var isOpen: Bool {
        if case .open = self { return true }
        return false
    }
}

nonisolated enum Feed: Sendable {
    case snapshot(RuntimeSnapshot)
    case event(JSON)
}

protocol RuntimeLink: AnyObject {
    var onStatus: (LinkStatus) -> Void { get set }
    var onFeed: (Feed) -> Void { get set }

    func connect()
    func close()
    func send(_ command: Command) async throws
    func ask(_ command: Command) async throws -> JSON
    func watch(_ terminal: AgentRef, _ hear: @escaping (Data) -> Void) async throws
    func unwatch(_ terminal: AgentRef)
}
