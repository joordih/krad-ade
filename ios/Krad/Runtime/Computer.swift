import Foundation
import Network

nonisolated struct Computer: Codable, Sendable, Hashable, Identifiable {
    var address: URL
    var name: String
    var machine: String?

    static let unauthorized = 401
    static let forbidden = 403

    private static let cookieName = "krad-pairing"
    private static let defaultPort = 7421
    private static let loopback: Set<String> = ["localhost", "127.0.0.1", "::1", "[::1]"]

    var id: String { origin }
}

nonisolated extension Computer {
    init?(typed: String) {
        let trimmed = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }
        let hasScheme = trimmed.contains("://")
        guard var parts = URLComponents(string: hasScheme ? trimmed : "https://" + trimmed),
            let host = parts.host, !host.isEmpty
        else { return nil }
        let isLoopback = Self.loopback.contains(host)
        if !hasScheme && isLoopback { parts.scheme = "http" }
        guard parts.scheme == "https" || (parts.scheme == "http" && isLoopback) else { return nil }
        if parts.port == nil && !hasScheme { parts.port = Self.defaultPort }
        parts.path = ""
        parts.query = nil
        parts.fragment = nil
        parts.user = nil
        parts.password = nil
        guard let address = parts.url else { return nil }
        let isAddress = host.allSatisfy { $0.isNumber || $0 == "." } || host.contains(":")
        self.init(address: address, name: isAddress ? host : host.split(separator: ".").first.map(String.init) ?? host)
    }

    var origin: String { Self.origin(of: address) }

    var reach: URL {
        guard let machine, IPv4Address(machine).map({ "\($0)" }) == machine, address.scheme == "https",
            var parts = URLComponents(url: address, resolvingAgainstBaseURL: false)
        else { return address }
        parts.host = machine
        return parts.url ?? address
    }

    private static func origin(of address: URL) -> String {
        var parts = URLComponents()
        parts.scheme = address.scheme
        parts.host = address.host()
        parts.port = address.port
        return parts.string ?? address.absoluteString
    }

    var token: String? { Keychain.read(origin) }

    func request(_ path: String, query: [URLQueryItem] = [], method: String = "GET") -> URLRequest {
        var url = reach.appending(path: path)
        if !query.isEmpty { url.append(queryItems: query) }
        var request = URLRequest(url: url)
        request.httpMethod = method
        request.httpShouldHandleCookies = false
        request.setValue(Self.origin(of: reach), forHTTPHeaderField: "Origin")
        if let token { request.setValue("\(Self.cookieName)=\(token)", forHTTPHeaderField: "Cookie") }
        return request
    }

    var socketRequest: URLRequest? {
        var request = request("runtime")
        guard let url = request.url, var parts = URLComponents(url: url, resolvingAgainstBaseURL: false) else { return nil }
        parts.scheme = parts.scheme == "https" ? "wss" : "ws"
        request.url = parts.url
        return parts.url == nil ? nil : request
    }

    static func token(in response: HTTPURLResponse) -> String? {
        guard let header = response.value(forHTTPHeaderField: "Set-Cookie") else { return nil }
        let pair = header.split(separator: ";").first?.split(separator: "=", maxSplits: 1)
        guard let pair, pair.count == 2, pair[0].trimmingCharacters(in: .whitespaces) == cookieName else { return nil }
        return String(pair[1])
    }
}
