import Foundation

nonisolated extension EditLine {
    init(json: JSON) {
        self.init(
            change: json["change"].text.flatMap(LineChange.init) ?? .kept,
            text: json["text"].text ?? "",
            oldLine: json["old_line"].int,
            newLine: json["new_line"].int
        )
    }
}

nonisolated extension FileEdit {
    init?(json: JSON) {
        guard let path = json["path"].text else { return nil }
        self.init(path: path, lines: json["lines"].items.map(EditLine.init))
    }
}

nonisolated extension ToolCall {
    init(json: JSON) {
        self.init(
            id: json["id"].text,
            name: json["name"].text ?? "",
            kind: json["kind"].text.flatMap(ToolKind.init) ?? .other,
            summary: json["summary"].text ?? "",
            edits: json["edits"].items.compactMap(FileEdit.init)
        )
    }
}

nonisolated extension AnswerPart {
    init?(json: JSON) {
        guard let (name, value) = json.variant else { return nil }
        switch name {
        case "thinking": self = .thinking(value.text ?? "")
        case "text": self = .text(value.text ?? "")
        case "tool": self = .tool(ToolCall(json: value))
        case "ask": self = .ask(subject: value["subject"].text ?? "", verdict: value["verdict"].variant?.name ?? "")
        default: return nil
        }
    }
}

nonisolated extension ChatImage {
    init?(json: JSON) {
        guard let path = json["path"].text, let format = json["format"].text else { return nil }
        self.init(path: path, format: format)
    }

    var json: JSON { ["path": .string(path), "format": .string(format)] }
}

nonisolated extension Mention {
    init?(json: JSON) {
        guard let (name, value) = json.variant else { return nil }
        switch name {
        case "Path":
            guard let path = value.text else { return nil }
            self = .path(path)
        case "Image":
            guard let image = ChatImage(json: value) else { return nil }
            self = .image(image)
        default:
            return nil
        }
    }

    var json: JSON {
        switch self {
        case .path(let path): ["Path": .string(path)]
        case .image(let image): ["Image": image.json]
        }
    }
}

nonisolated extension Prompt {
    init(json: JSON) {
        self.init(text: json["text"].text ?? "", mentions: json["mentions"].items.compactMap(Mention.init))
    }

    var json: JSON { ["text": .string(text), "mentions": .array(mentions.map(\.json))] }
}

nonisolated extension ChatMessage {
    init(json: JSON) {
        self.init(
            isUser: json["speaker"].text?.lowercased() == "user",
            text: json["text"].text ?? "",
            parts: json["parts"].items.compactMap(AnswerPart.init),
            error: json["error"].text,
            running: json["running"].isTrue,
            mentions: json["mentions"].items.compactMap(Mention.init),
            checklist: json["checklist"]["items"].items.map { item in
                ChecklistItem(
                    text: item["text"].text ?? "",
                    status: item["status"].text.flatMap(ChecklistItem.Status.init) ?? .pending
                )
            },
            canRewind: !json["rewind"].isNull,
            outputs: json["tool_outputs"].fields.mapValues {
                ToolOutput(text: $0["text"].text ?? "", failure: $0["failure"].text)
            }
        )
    }

    mutating func append(_ piece: String) {
        text += piece
        if case .text(let known)? = parts.last {
            parts[parts.count - 1] = .text(known + piece)
        } else {
            parts.append(.text(piece))
        }
    }
}

nonisolated extension ChatState {
    init(json: JSON) {
        let modes = json["acp"]["modes"]
        self.init(
            harness: Harness(id: json["harness"].text ?? Harness.claudeCode.id),
            working: json["working"].isTrue,
            alive: json["alive"].isTrue,
            resume: json["resume"].text,
            model: json["model"].text,
            chosenModel: json["chosen_model"].text,
            effort: json["effort"].text,
            permissionMode: json["permission_mode"].text,
            contextTokens: json["context"]["tokens"].int,
            contextWindow: json["context"]["window"].int,
            queued: json["queued"].items.map(Prompt.init),
            problem: json["problem"].text,
            notices: json["notices"].texts,
            workingSince: json["working_since"].systemTime,
            hasEarlier: json["earlier"].isTrue,
            commands: json["commands"].items.map {
                CommandOffer(name: $0["name"].text ?? "", description: $0["description"].text ?? "")
            },
            account: json["account"].text,
            acpModes: modes["available"].items.compactMap { mode in
                mode["id"].text.map { AcpMode(id: $0, name: mode["name"].text ?? $0) }
            },
            acpMode: modes["current"].text
        )
    }
}

nonisolated extension Question {
    init(json: JSON) {
        self.init(
            question: json["question"].text ?? "",
            header: json["header"].text,
            options: json["options"].items.map {
                QuestionOption(label: $0["label"].text ?? "", description: $0["description"].text)
            },
            allowsMany: json["multiSelect"].isTrue
        )
    }
}

nonisolated extension AskKind {
    init?(json: JSON) {
        guard let (name, value) = json.variant else { return nil }
        switch name {
        case "permission":
            self = .permission(
                tool: value["tool"].text ?? "",
                kind: value["kind"].text.flatMap(ToolKind.init) ?? .other,
                summary: value["summary"].text ?? "",
                title: value["title"].text,
                edit: FileEdit(json: value["edit"])
            )
        case "questions":
            self = .questions(value.items.map(Question.init))
        case "plan":
            self = .plan(value["plan"].text ?? "")
        case "acp_permission":
            self = .acpPermission(
                tool: ToolCall(json: value["tool"]),
                options: value["options"].items.compactMap { option in
                    guard let id = option["id"].text else { return nil }
                    return PermissionOption(id: id, name: option["name"].text ?? id, kind: option["kind"].text ?? "")
                }
            )
        case "url":
            self = .link(
                agent: value["agent"].text ?? "",
                message: value["message"].text ?? "",
                url: value["url"].text ?? ""
            )
        default:
            return nil
        }
    }
}

nonisolated extension ChatAsk {
    init?(json: JSON) {
        guard let chat = AgentRef(json: json["chat"]), let id = json["ask"].int, let kind = AskKind(json: json["kind"])
        else { return nil }
        self.init(chat: chat, id: id, kind: kind, canAllowAlways: json["can_allow_always"].isTrue)
    }
}

nonisolated extension ChatPage {
    init?(json: JSON) {
        guard let chat = AgentRef(json: json["chat"]) else { return nil }
        let messages = json["messages"].items.map(ChatMessage.init)
        let from = json["from"].int ?? 0
        self.init(chat: chat, length: json["len"].int ?? from + messages.count, from: from, messages: messages)
    }
}

nonisolated extension ChatSummary {
    init?(json: JSON) {
        guard let page = ChatPage(json: json["tail"]) else { return nil }
        self.init(
            state: ChatState(json: json["state"]),
            page: page,
            asks: json["asks"].items.compactMap(ChatAsk.init)
        )
    }
}
