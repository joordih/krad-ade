import Foundation

nonisolated struct Harness: Hashable, Sendable, Codable {
    var id: String

    static let shell = Harness(id: "Shell")
    static let claudeCode = Harness(id: "ClaudeCode")
    static let codex = Harness(id: "Codex")
    static let opencode = Harness(id: "Opencode")
    static let antigravity = Harness(id: "Antigravity")
    static let commandCode = Harness(id: "CommandCode")
    static let gateway = Harness(id: "Gateway")
    static let claudeCodeAcp = Harness(id: "Acp:claude-code-acp")
}

nonisolated extension Harness {
    enum Tone: Sendable { case brand, antigravity, strong, accent, subtle }

    private struct Native {
        var label: String
        var icon: String
        var tone: Tone
    }

    private struct BuiltIn {
        var name: String
        var adapts: Harness
        var standsIn = false
        var keepsHistory = false
        var icon = Harness.acpIcon
        var tone = Tone.strong
    }

    private static let acpPrefix = "Acp:"
    private static let acpSuffix = " (ACP)"
    private static let acpIcon = "plug-socket"

    private static let natives: [Harness: Native] = [
        .shell: Native(label: "Shell", icon: "computer-terminal-01", tone: .subtle),
        .claudeCode: Native(label: "Claude Code", icon: "brand-claude", tone: .brand),
        .codex: Native(label: "Codex", icon: "brand-openai", tone: .strong),
        .opencode: Native(label: "opencode", icon: "brand-opencode", tone: .strong),
        .antigravity: Native(label: "Antigravity", icon: "brand-antigravity", tone: .antigravity),
        .commandCode: Native(label: "Command Code", icon: "brand-command-code", tone: .strong),
        .gateway: Native(label: "Gateway", icon: "flow-connection", tone: .accent),
    ]

    private static let builtIns: [Harness: BuiltIn] = [
        .claudeCodeAcp: BuiltIn(name: "Claude Code", adapts: .claudeCode, standsIn: true),
        Harness(id: "Acp:codex-acp"): BuiltIn(name: "Codex", adapts: .codex),
        Harness(id: "Acp:opencode"): BuiltIn(name: "opencode", adapts: .opencode),
        Harness(id: "Acp:antigravity"): BuiltIn(
            name: "Antigravity", adapts: .antigravity, keepsHistory: true, icon: "brand-antigravity", tone: .antigravity),
        Harness(id: "Acp:command-code"): BuiltIn(
            name: "Command Code", adapts: .commandCode, keepsHistory: true, icon: "brand-command-code"),
    ]

    private static let chatOrder: [Harness] = [
        .claudeCodeAcp, .claudeCode, .opencode, .codex, .gateway,
        Harness(id: "Acp:codex-acp"), Harness(id: "Acp:opencode"),
        Harness(id: "Acp:antigravity"), Harness(id: "Acp:command-code"),
    ]

    var isAcp: Bool { id.hasPrefix(Self.acpPrefix) }

    var canChat: Bool { self != .shell && self != .antigravity && self != .commandCode }

    var forChat: Harness {
        if canChat { return self }
        return Self.builtIns.first { $0.value.keepsHistory && $0.value.adapts == self }?.key ?? .claudeCode
    }

    var nativeTwin: Harness {
        guard let builtIn = Self.builtIns[self], builtIn.standsIn else { return self }
        return builtIn.adapts
    }

    var adapted: Harness { Self.builtIns[self]?.adapts ?? self }

    var icon: String {
        let twin = nativeTwin
        return Self.natives[twin]?.icon ?? Self.builtIns[twin]?.icon ?? Self.acpIcon
    }

    var tone: Tone {
        let twin = nativeTwin
        return Self.natives[twin]?.tone ?? Self.builtIns[twin]?.tone ?? .strong
    }

    func label(settings: JSON = .null) -> String {
        if let native = Self.natives[self] { return native.label }
        if let builtIn = Self.builtIns[self] {
            return builtIn.standsIn ? builtIn.name : builtIn.name + Self.acpSuffix
        }
        guard isAcp else { return id }
        let agent = String(id.dropFirst(Self.acpPrefix.count))
        let custom = settings["acp"]["agents"].items.first { $0["id"].text == agent }?["name"].text
        return custom.map { $0 + Self.acpSuffix } ?? agent
    }

    var restoresFiles: Bool { self == .claudeCode || self == .opencode || self == .gateway }

    var rewinds: Bool { restoresFiles || self == .codex || (isAcp && adapted == .antigravity) }

    var forks: Bool { rewinds }

    var setsPermissionMode: Bool { !isAcp && self != .gateway }

    static func available(settings: JSON, detected: [Harness], gatewayReady: Bool) -> [Harness] {
        let custom = settings["acp"]["agents"].items
            .compactMap { $0["id"].text.map { Harness(id: acpPrefix + $0) } }
            .filter { builtIns[$0] == nil }
        let prefersAcp = settings["offered_twin"].text == "Acp"
        return (chatOrder + custom).filter { harness in
            if harness == .gateway { return gatewayReady }
            guard detected.contains(harness) else { return false }
            if prefersAcp { return harness != .claudeCode || !detected.contains(.claudeCodeAcp) }
            return harness != .claudeCodeAcp || !detected.contains(.claudeCode)
        }
    }

    static func preferred(settings: JSON) -> Harness {
        guard let id = settings["default_harness"].text else { return .claudeCode }
        return Harness(id: id).forChat
    }
}
