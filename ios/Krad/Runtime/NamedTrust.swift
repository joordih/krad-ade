import Foundation

nonisolated final class NamedTrust: NSObject, URLSessionDelegate {
    private let name: String?
    private let machine: String?

    init(_ computer: Computer) {
        name = computer.address.host()
        machine = computer.reach == computer.address ? nil : computer.reach.host()
    }

    func urlSession(
        _ session: URLSession, didReceive challenge: URLAuthenticationChallenge
    ) async -> (URLSession.AuthChallengeDisposition, URLCredential?) {
        let space = challenge.protectionSpace
        guard space.authenticationMethod == NSURLAuthenticationMethodServerTrust, let machine, space.host == machine
        else { return (.performDefaultHandling, nil) }
        guard let name, let trust = space.serverTrust, Self.isTrusted(trust, as: name)
        else { return (.performDefaultHandling, nil) }
        return (.useCredential, URLCredential(trust: trust))
    }

    static func isTrusted(_ trust: SecTrust, as name: String) -> Bool {
        let policy = SecPolicyCreateSSL(true, name as CFString)
        return SecTrustSetPolicies(trust, policy) == errSecSuccess && SecTrustEvaluateWithError(trust, nil)
    }
}
