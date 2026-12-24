import Foundation

nonisolated struct PairingLink: Equatable, Sendable {
    var computer: Computer
    var code: String

    private static let key = "pair"
    private static let machineKey = "at"
    private static let scheme = "krad"

    init?(_ text: String) {
        guard let parts = URLComponents(string: text.trimmingCharacters(in: .whitespacesAndNewlines)) else { return nil }
        let pairs = parts.fragment?.split(separator: "&").map { $0.split(separator: "=", maxSplits: 1) } ?? []
        guard let code = pairs.first(where: { $0.first == Self.key[...] && $0.count == 2 })?.last,
            let url = parts.string,
            var computer = Computer(typed: parts.scheme == Self.scheme ? url.replacing("\(Self.scheme)://", with: "") : url)
        else { return nil }
        computer.machine = pairs.first { $0.first == Self.machineKey[...] && $0.count == 2 }.map { String($0[1]) }
        self.computer = computer
        self.code = String(code)
    }
}

nonisolated enum Pairing {
    private static let installKey = "install"
    private static let installPrefix = "web-"
    private static let installBytes = 12
    private static let success = 200..<300

    private static func session(for computer: Computer) -> URLSession {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.httpShouldSetCookies = false
        configuration.timeoutIntervalForRequest = 15
        return URLSession(configuration: configuration, delegate: NamedTrust(computer), delegateQueue: nil)
    }

    private static func install() -> String {
        if let known = UserDefaults.standard.string(forKey: installKey) { return known }
        let made = installPrefix + (0..<installBytes)
            .map { _ in String(format: "%02x", UInt8.random(in: .min ... .max)) }.joined()
        UserDefaults.standard.set(made, forKey: installKey)
        return made
    }

    static func redeem(_ code: String, on computer: Computer, device: String) async throws {
        var request = computer.request("pairing", method: "POST")
        request.setValue(nil, forHTTPHeaderField: "Cookie")
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        let body: JSON = [
            "code": .string(code.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()),
            "install": .string(install()), "device": .string(device),
        ]
        request.httpBody = try body.encoded()
        let (_, response) = try await fetch(request, from: computer)
        guard let token = Computer.token(in: response) else {
            throw RuntimeError(code: "failed", message: "Your computer did not return a pairing.")
        }
        guard Keychain.save(token, for: computer.origin) else {
            throw RuntimeError(code: "failed", message: "The pairing could not be saved in the Keychain.")
        }
    }

    static func forget(_ computer: Computer) async {
        _ = try? await fetch(computer.request("pairing", method: "DELETE"), from: computer)
        Keychain.forget(computer.origin)
    }

    static func theme(of computer: Computer) async -> String? {
        guard let (data, _) = try? await fetch(computer.request("theme.css"), from: computer) else { return nil }
        return String(data: data, encoding: .utf8)
    }

    private static func fetch(
        _ request: URLRequest, from computer: Computer
    ) async throws -> (Data, HTTPURLResponse) {
        let session = session(for: computer)
        defer { session.finishTasksAndInvalidate() }
        let (data, response) = try await session.data(for: request)
        guard let response = response as? HTTPURLResponse else { throw RuntimeError.notConnected }
        guard success.contains(response.statusCode) else {
            let message = (try? JSON(data: data))?["error"].text ?? HTTPURLResponse.localizedString(forStatusCode: response.statusCode)
            throw RuntimeError(code: String(response.statusCode), message: message)
        }
        return (data, response)
    }
}
