import Foundation

nonisolated enum ToolKind: String, Sendable {
    case shell = "Shell"
    case read = "Read"
    case edit = "Edit"
    case search = "Search"
    case fetch = "Fetch"
    case subagent = "Subagent"
    case checklist = "Checklist"
    case question = "Question"
    case plan = "Plan"
    case other = "Other"
}

nonisolated enum LineChange: String, Sendable {
    case kept = "Kept"
    case removed = "Removed"
    case added = "Added"
    case gap = "Gap"
}

nonisolated struct EditLine: Sendable, Equatable {
    var change: LineChange
    var text: String
    var oldLine: Int?
    var newLine: Int?
}

nonisolated struct FileEdit: Sendable, Equatable {
    var path: String
    var lines: [EditLine]

    var added: Int { lines.count { $0.change == .added } }
    var removed: Int { lines.count { $0.change == .removed } }
}

nonisolated struct ToolCall: Sendable, Equatable {
    var id: String?
    var name: String
    var kind: ToolKind
    var summary: String
    var edits: [FileEdit]
}

nonisolated enum AnswerPart: Sendable, Equatable {
    case thinking(String)
    case text(String)
    case tool(ToolCall)
    case ask(subject: String, verdict: String)
}

nonisolated struct ChatImage: Sendable, Hashable {
    var path: String
    var format: String
}

nonisolated enum Mention: Sendable, Hashable {
    case path(String)
    case image(ChatImage)
}

nonisolated struct Prompt: Sendable, Equatable {
    var text: String
    var mentions: [Mention] = []

    var isEmpty: Bool { text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && mentions.isEmpty }
}

nonisolated struct ChecklistItem: Sendable, Equatable {
    enum Status: String, Sendable { case pending, active = "in_progress", done }

    var text: String
    var status: Status
}

nonisolated struct ToolOutput: Sendable, Equatable {
    var text: String
    var failure: String?
}

nonisolated struct ChatMessage: Sendable, Equatable {
    var isUser: Bool
    var text: String
    var parts: [AnswerPart]
    var error: String?
    var running: Bool
    var mentions: [Mention]
    var checklist: [ChecklistItem]
    var canRewind: Bool
    var outputs: [String: ToolOutput]
}

nonisolated struct ChatState: Sendable, Equatable {
    var harness = Harness.claudeCode
    var working = false
    var alive = false
    var resume: String?
    var model: String?
    var chosenModel: String?
    var effort: String?
    var permissionMode: String?
    var contextTokens: Int?
    var contextWindow: Int?
    var queued: [Prompt] = []
    var problem: String?
    var notices: [String] = []
    var workingSince: Date?
    var hasEarlier = false
    var commands: [CommandOffer] = []
    var account: String?
    var acpModes: [AcpMode] = []
    var acpMode: String?
}

nonisolated struct CommandOffer: Sendable, Equatable, Identifiable {
    var name: String
    var description: String

    var id: String { name }
}

nonisolated struct AcpMode: Sendable, Equatable, Identifiable {
    var id: String
    var name: String
}

nonisolated struct QuestionOption: Sendable, Equatable {
    var label: String
    var description: String?
}

nonisolated struct Question: Sendable, Equatable {
    var question: String
    var header: String?
    var options: [QuestionOption]
    var allowsMany: Bool
}

nonisolated struct PermissionOption: Sendable, Equatable, Identifiable {
    var id: String
    var name: String
    var kind: String
}

nonisolated enum AskKind: Sendable, Equatable {
    case permission(tool: String, kind: ToolKind, summary: String, title: String?, edit: FileEdit?)
    case questions([Question])
    case plan(String)
    case acpPermission(tool: ToolCall, options: [PermissionOption])
    case link(agent: String, message: String, url: String)
}

nonisolated struct ChatAsk: Sendable, Equatable, Identifiable {
    var chat: AgentRef
    var id: Int
    var kind: AskKind
    var canAllowAlways: Bool
}

nonisolated struct ChatPage: Sendable, Equatable {
    var chat: AgentRef
    var length: Int
    var from: Int
    var messages: [ChatMessage]
}

nonisolated struct ChatSummary: Sendable, Equatable {
    var state: ChatState
    var page: ChatPage
    var asks: [ChatAsk]
}
