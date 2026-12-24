import SwiftUI

extension ToolCall {
    var verb: String {
        switch kind {
        case .read: "Read"
        case .edit: "Edit"
        case .search: "Search"
        case .shell: "Run"
        case .fetch: "Fetch"
        case .subagent: "Agent"
        case .checklist: "Tasks"
        case .question: "Ask"
        case .plan: "Plan"
        case .other: name
        }
    }

    var target: String { summary.isEmpty ? edits.first?.path ?? "" : summary }

    var added: Int { edits.reduce(0) { $0 + $1.added } }
    var removed: Int { edits.reduce(0) { $0 + $1.removed } }

    static func summary(of calls: [ToolCall]) -> String {
        if let single = calls.first, calls.count == 1 { return single.name }
        let explored = calls.count { $0.kind == .read || $0.kind == .search }
        let edited = calls.count { $0.kind == .edit }
        let other = calls.count - explored - edited
        guard explored + edited > 0 else { return "Ran \(calls.count) tools" }
        var parts: [String] = []
        if explored > 0 { parts.append("Explored \(files(explored))") }
        if edited > 0 { parts.append(parts.isEmpty ? "Edited \(files(edited))" : "edited \(edited)") }
        if other > 0 { parts.append("ran \(other) \(other == 1 ? "tool" : "tools")") }
        return parts.joined(separator: ", ")
    }

    private static func files(_ count: Int) -> String { count == 1 ? "1 file" : "\(count) files" }
}

extension ChatAsk {
    var title: String {
        switch kind {
        case .permission(let tool, let kind, let summary, _, let edit):
            Self.title(tool, kind, path: edit?.path ?? summary)
        case .acpPermission(let tool, _): Self.title(tool.name, tool.kind, path: tool.target)
        case .questions: "Needs your input"
        case .plan: "Ready to review the plan"
        case .link(let agent, _, _): "\(agent) wants to open a link"
        }
    }

    private static func title(_ tool: String, _ kind: ToolKind, path: String) -> String {
        let name = (path as NSString).lastPathComponent
        return switch kind {
        case .shell: "\(tool) wants to run a command"
        case .edit: name.isEmpty ? "\(tool) wants to edit a file" : "\(tool) wants to edit \(name)"
        case .read: name.isEmpty ? "\(tool) wants to read a file" : "\(tool) wants to read \(name)"
        case .search: "\(tool) wants to search"
        case .fetch: "\(tool) wants to fetch a URL"
        case .subagent: "\(tool) wants to launch a subagent"
        default: "\(tool) wants permission"
        }
    }
}

extension ChatModel {
    private static let working = "Working…"

    var activity: String {
        guard let last = messages.last, !last.isUser else { return Self.working }
        let part = last.parts.last {
            if case .thinking = $0 { return false }
            return true
        }
        guard case .tool(let call)? = part else { return Self.working }
        return call.target.isEmpty ? "\(call.verb)…" : "\(call.verb) \(call.target)"
    }
}

extension AttentionKind {
    var label: String {
        switch self {
        case .permission: "Permission"
        case .ask: "Question"
        case .error: "Error"
        case .finished: "Finished"
        }
    }

    var filter: String {
        switch self {
        case .permission: "Allow"
        case .ask: "Asks"
        case .error: "Errors"
        case .finished: "Finished"
        }
    }

    var color: Color {
        switch self {
        case .permission: .attentionText
        case .ask: .tint
        case .error: .failure
        case .finished: .success
        }
    }
}

func verdictLabel(_ verdict: String) -> String {
    switch verdict {
    case "Allowed": "Allowed"
    case "AllowedAlways": "Always allowed"
    case "Denied": "Denied"
    case "Answered": "Answered"
    case "PlanApproved": "Plan approved"
    case "PlanRejected": "Changes requested"
    case "Cancelled": "Cancelled"
    default: verdict
    }
}
