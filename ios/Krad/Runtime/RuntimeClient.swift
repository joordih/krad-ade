import Foundation

final class RuntimeClient: RuntimeLink {
    var onStatus: (LinkStatus) -> Void = { _ in }
    var onFeed: (Feed) -> Void = { _ in }

    private static let protocolVersion = 1
    private static let revision = 12
    private static let firstBackoff = 1.0
    private static let longestBackoff = 30.0
    private static let largestFrame = 32 * 1024 * 1024
    private static let unsupported = "unsupported"

    private typealias Reply = CheckedContinuation<Void, any Error>
    private typealias Answer = CheckedContinuation<JSON, any Error>

    private let computer: Computer
    private let build: String
    private let session: URLSession
    private var socket: URLSessionWebSocketTask?
    private var reading: Task<Void, Never>?
    private var retry: Task<Void, Never>?
    private var welcomed = false
    private var stopped = true
    private var backoff = firstBackoff
    private var nextRequest = 1
    private var lastRun: Int?
    private var lastSeq: Int?
    private var replies: [Int: Reply] = [:]
    private var answers: [Int: Answer] = [:]
    private var terminals: [AgentRef: (Data) -> Void] = [:]

    init(computer: Computer, build: String) {
        self.computer = computer
        self.build = build
        let configuration = URLSessionConfiguration.ephemeral
        configuration.httpShouldSetCookies = false
        configuration.waitsForConnectivity = false
        session = URLSession(configuration: configuration, delegate: NamedTrust(computer), delegateQueue: nil)
    }

    deinit { session.invalidateAndCancel() }

    func connect() {
        guard stopped || (socket == nil && retry != nil) else { return }
        stopped = false
        backoff = Self.firstBackoff
        open()
    }

    func close() {
        stopped = true
        retry?.cancel()
        retry = nil
        drop()
        onStatus(.closed)
    }

    func send(_ command: Command) async throws {
        let id = takeRequest()
        try await withCheckedThrowingContinuation { (reply: Reply) in
            replies[id] = reply
            post(["type": "command", "id": .integer(id), "command": command.json], for: id)
        }
    }

    func ask(_ command: Command) async throws -> JSON {
        let id = takeRequest()
        let answer = try await withCheckedThrowingContinuation { (answer: Answer) in
            answers[id] = answer
            post(["type": "command", "id": .integer(id), "command": command.json], for: id)
        }
        if answer["kind"].text == "failed" {
            throw RuntimeError(code: answer["code"].text ?? "failed", message: answer["message"].text ?? "It failed.")
        }
        return answer
    }

    func watch(_ terminal: AgentRef, _ hear: @escaping (Data) -> Void) async throws {
        terminals[terminal] = hear
        try await send(.watch(terminal))
    }

    func unwatch(_ terminal: AgentRef) {
        guard terminals.removeValue(forKey: terminal) != nil, welcomed else { return }
        Task { try? await send(.unwatch(terminal)) }
    }

    private func takeRequest() -> Int {
        defer { nextRequest += 1 }
        return nextRequest
    }

    private func open() {
        retry?.cancel()
        retry = nil
        onStatus(.connecting)
        guard let request = computer.socketRequest else {
            onStatus(.refused("This address is not valid."))
            return
        }
        let socket = session.webSocketTask(with: request)
        socket.maximumMessageSize = Self.largestFrame
        self.socket = socket
        socket.resume()
        write([
            "type": "hello", "protocol": .integer(Self.protocolVersion), "revision": .integer(Self.revision),
            "build": .string(build),
        ])
        reading = Task { [weak self] in await Self.read(socket) { [weak self] in self?.heard($0, from: socket) } }
    }

    @concurrent
    private static func read(_ socket: URLSessionWebSocketTask, _ hear: @MainActor @Sendable (Heard?) -> Void) async {
        while !Task.isCancelled {
            guard case .data(let data)? = try? await socket.receive() else { break }
            guard let frame = Frame(data: data) else { continue }
            await hear(Heard(frame: frame))
        }
        await hear(nil)
    }

    private func heard(_ heard: Heard?, from source: URLSessionWebSocketTask) {
        guard source === socket else { return }
        switch heard {
        case nil: lost()
        case .terminal(let bytes): terminals[bytes.terminal]?(bytes.bytes)
        case .snapshot(let sequence, let snapshot):
            lastSeq = sequence
            onFeed(.snapshot(snapshot))
        case .event(let sequence, let event):
            lastSeq = sequence
            onFeed(.event(event))
        case .message(let message): take(message)
        }
    }

    private func take(_ message: JSON) {
        let id = message["id"].int ?? 0
        switch message["type"].text {
        case "welcome": welcome(message)
        case "refused" where !welcomed: refuse(message)
        case "reply": settle(id, message["reply"])
        case "answered": answers.removeValue(forKey: id)?.resume(returning: message["answer"])
        default: break
        }
    }

    private func welcome(_ message: JSON) {
        if let least = message["min_revision"].int, least > Self.revision {
            return stop(.incompatible("Update this app to connect to your computer."))
        }
        welcomed = true
        backoff = Self.firstBackoff
        nextRequest = message["first_request"].int ?? nextRequest
        let run = message["run"].int
        var subscribe: JSON = ["type": "subscribe"]
        if run == lastRun, let lastSeq { subscribe["since"] = .integer(lastSeq) }
        lastRun = run
        write(subscribe)
        for terminal in terminals.keys { Task { try? await send(.watch(terminal)) } }
        onStatus(.open(Permissions(json: message["permissions"])))
    }

    private func refuse(_ message: JSON) {
        let text = message["message"].text ?? "Your computer refused the connection."
        stop(message["code"].text == Self.unsupported ? .incompatible(text) : .refused(text))
    }

    private func settle(_ id: Int, _ reply: JSON) {
        guard reply["outcome"].text == "refused" else {
            replies.removeValue(forKey: id)?.resume()
            return
        }
        fail(id, RuntimeError(code: reply["code"].text ?? "failed", message: reply["message"].text ?? "It was refused."))
    }

    private func fail(_ id: Int, _ error: any Error) {
        replies.removeValue(forKey: id)?.resume(throwing: error)
        answers.removeValue(forKey: id)?.resume(throwing: error)
    }

    private func post(_ message: JSON, for id: Int) {
        guard welcomed else { return fail(id, RuntimeError.notConnected) }
        write(message) { [weak self] in self?.fail(id, RuntimeError.notConnected) }
    }

    private func write(_ message: JSON, otherwise failed: @escaping @MainActor @Sendable () -> Void = {}) {
        guard let socket, let frame = try? Frame.encode(message) else { return failed() }
        socket.send(.data(frame)) { error in
            guard error != nil else { return }
            Task { @MainActor in failed() }
        }
    }

    private func stop(_ status: LinkStatus) {
        stopped = true
        drop()
        onStatus(status)
    }

    private func drop() {
        reading?.cancel()
        reading = nil
        socket?.cancel(with: .goingAway, reason: nil)
        socket = nil
        welcomed = false
        let (replies, answers) = (self.replies, self.answers)
        self.replies = [:]
        self.answers = [:]
        for reply in replies.values { reply.resume(throwing: RuntimeError.closed) }
        for answer in answers.values { answer.resume(throwing: RuntimeError.closed) }
    }

    private func lost() {
        let status = (socket?.response as? HTTPURLResponse)?.statusCode
        drop()
        guard !stopped else { return }
        if status == Computer.unauthorized || status == Computer.forbidden {
            return stop(.refused("This iPhone is no longer paired with your computer."))
        }
        let delay = backoff
        backoff = min(backoff * 2, Self.longestBackoff)
        onStatus(.waiting(seconds: delay))
        retry = Task { [weak self] in
            try? await Task.sleep(for: .seconds(delay))
            guard !Task.isCancelled else { return }
            self?.open()
        }
    }
}

nonisolated private enum Heard: Sendable {
    case message(JSON)
    case snapshot(Int?, RuntimeSnapshot)
    case event(Int?, JSON)
    case terminal(TerminalBytes)

    init(frame: Frame) {
        switch frame {
        case .terminal(let bytes): self = .terminal(bytes)
        case .message(let message) where message["type"].text == "feed":
            let sequence = message["seq"].int
            self = message["feed"].text == "snapshot"
                ? .snapshot(sequence, RuntimeSnapshot(json: message)) : .event(sequence, message["kind"])
        case .message(let message): self = .message(message)
        }
    }
}
