import Foundation

nonisolated struct FileChange: Sendable, Hashable, Identifiable {
    var path: String
    var kind: String
    var origin: String?

    var id: String { path }
}

nonisolated struct LineCount: Sendable, Equatable {
    var added = 0
    var removed = 0

    var isEmpty: Bool { added == 0 && removed == 0 }
}

nonisolated struct GroupGit: Sendable, Equatable {
    var root: String
    var head: String?
    var branch: String?
    var upstream: String?
    var ahead: Int
    var behind: Int
    var staged: [FileChange]
    var unstaged: [FileChange]
    var changes: [FileChange]
    var lines: [String: LineCount]
}

nonisolated struct GitRead: Sendable, Equatable {
    var host: JSON
    var root: String
    var git: GroupGit?
}

nonisolated extension FileChange {
    enum Tone: Sendable { case modified, added, removed }

    init?(json: JSON) {
        guard let path = json["path"].text else { return nil }
        self.init(path: path, kind: json["kind"].text ?? "modified", origin: json["origin"].text)
    }

    var json: JSON { ["path": .string(path), "kind": .string(kind), "origin": JSON(origin)] }

    var mark: String {
        switch kind {
        case "added": "A"
        case "deleted": "D"
        case "renamed": "R"
        case "untracked": "U"
        case "conflicted": "!"
        default: "M"
        }
    }

    var tone: Tone {
        switch kind {
        case "added", "untracked": .added
        case "deleted", "conflicted": .removed
        default: .modified
        }
    }

    var name: String { (path as NSString).lastPathComponent }

    var folder: String { (path as NSString).deletingLastPathComponent }
}

nonisolated extension GroupGit {
    init?(json: JSON) {
        guard let root = json["repo_root"].text else { return nil }
        let status = json["status"]
        self.init(
            root: root,
            head: status["head"].text,
            branch: status["branch"].text,
            upstream: status["upstream"].text,
            ahead: status["ahead"].int ?? 0,
            behind: status["behind"].int ?? 0,
            staged: status["staged"].items.compactMap(FileChange.init),
            unstaged: status["unstaged"].items.compactMap(FileChange.init),
            changes: status["changes"].items.compactMap(FileChange.init),
            lines: json["lines"].fields.mapValues {
                LineCount(added: $0["added"].int ?? 0, removed: $0["removed"].int ?? 0)
            }
        )
    }

    var caption: String {
        var parts = [branch ?? (head == nil ? "" : "detached")]
        if ahead > 0 { parts.append("↑\(ahead)") }
        if behind > 0 { parts.append("↓\(behind)") }
        return parts.filter { !$0.isEmpty }.joined(separator: " ")
    }

    var total: LineCount {
        lines.values.reduce(into: LineCount()) {
            $0.added += $1.added
            $0.removed += $1.removed
        }
    }
}

nonisolated extension GitRead {
    init?(json: JSON) {
        guard let root = json["root"].text else { return nil }
        self.init(host: json["host"], root: root, git: GroupGit(json: json["git"]))
    }
}

nonisolated enum PathText {
    static func join(_ root: String, _ path: String) -> String {
        if path.hasPrefix("/") || path.contains(":\\") { return path }
        return root.hasSuffix("/") ? root + path : root + "/" + path
    }

    static func relative(_ path: String, to root: String) -> String {
        let prefix = root.hasSuffix("/") ? root : root + "/"
        return path.hasPrefix(prefix) ? String(path.dropFirst(prefix.count)) : path
    }
}
