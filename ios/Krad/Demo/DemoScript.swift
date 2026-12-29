import Foundation

enum DemoScript {
    static let environment = "studio"
    static let nextId = 20
    static let main = AgentRef(environment: environment, terminal: 1)
    static let asking = AgentRef(environment: environment, terminal: 4)

    private static let root = "/work/zirconite"
    private static let pieceLength = 34
    private static let hour = 3_600.0

    static let reply = """
        The reconnect loop now waits longer after each failure and starts over once the socket opens.

        ## What changed

        - **Backoff** doubles from `1 s` up to `30 s`, so a sleeping laptop is not hammered.
        - The last sequence number is kept, so a short drop *resumes* instead of loading everything again.

        ```rust
        fn next_delay(current: Duration) -> Duration {
            // Never wait more than the limit
            (current * 2).min(MAX_BACKOFF)
        }
        ```

        | Case | Before | Now |
        |---|---|---|
        | Short drop | Full reload | Resumes |
        | Laptop asleep | 60 tries/min | 2 tries/min |

        1. All 42 tests pass.
        2. Nothing else calls `next_delay`.

        > The change is not committed yet.
        """

    static var pieces: [String] {
        var pieces: [String] = []
        var rest = reply[...]
        while !rest.isEmpty {
            pieces.append(String(rest.prefix(pieceLength)))
            rest = rest.dropFirst(pieceLength)
        }
        return pieces
    }

    static let steps: [JSON] = [
        ["thinking": "The client retries at a fixed pace. I should look at how the socket is reopened before changing it."],
        tool("1", "Read", "Read", "src/runtime/client.rs"),
        tool("2", "Grep", "Search", "next_delay"),
        [
            "tool": [
                "id": "3", "name": "Edit", "kind": "Edit", "summary": "src/runtime/client.rs", "edits": [edit],
            ]
        ],
    ]

    private static let edit: JSON = [
        "path": "src/runtime/client.rs",
        "lines": [
            ["change": "Kept", "text": "fn next_delay(current: Duration) -> Duration {", "old_line": 41, "new_line": 41],
            ["change": "Removed", "text": "    RETRY_EVERY", "old_line": 42],
            ["change": "Added", "text": "    (current * 2).min(MAX_BACKOFF)", "new_line": 42],
            ["change": "Kept", "text": "}", "old_line": 43, "new_line": 43],
        ],
    ]

    private static func tool(_ id: String, _ name: String, _ kind: String, _ summary: String) -> JSON {
        ["tool": ["id": .string(id), "name": .string(name), "kind": .string(kind), "summary": .string(summary)]]
    }

    static func state(working: Bool = false) -> JSON {
        [
            "harness": "ClaudeCode", "working": .bool(working), "alive": true, "resume": "demo",
            "chosen_model": "opus", "effort": "high", "permission_mode": "manual",
            "context": ["tokens": 84_200, "window": 200_000], "queued": [], "notices": [],
            "working_since": working ? time(.now) : nil,
            "commands": [
                ["name": "review", "description": "Review the local changes"],
                ["name": "compact", "description": "Shorten the conversation"],
            ],
        ]
    }

    private static func time(_ date: Date) -> JSON {
        ["secs_since_epoch": .integer(Int(date.timeIntervalSince1970)), "nanos_since_epoch": 0]
    }

    static func user(_ text: String) -> JSON {
        ["speaker": "User", "text": .string(text), "parts": [], "running": false, "mentions": [], "rewind": ["Prompt": 0]]
    }

    static func assistant(_ parts: [JSON], running: Bool) -> JSON {
        let text = parts.compactMap { $0["text"].text }.joined(separator: "\n\n")
        return [
            "speaker": "Assistant", "text": .string(text), "parts": .array(parts), "running": .bool(running),
            "tool_outputs": ["1": ["text": "fn next_delay(current: Duration) -> Duration {\n    RETRY_EVERY\n}"]],
        ]
    }

    static func ask(_ id: Int, _ chat: AgentRef) -> JSON {
        [
            "type": "chat_ask", "chat": chat.json, "ask": .integer(id), "can_allow_always": true,
            "kind": [
                "permission": [
                    "tool": "Bash", "kind": "Shell", "summary": "cargo test -p krad-runtime reconnect", "title": nil,
                    "edit": nil,
                ]
            ],
        ]
    }

    static func attention(_ target: AgentRef) -> JSON {
        [
            "type": "attention_raised", "target": target.json, "kind": "permission",
            "title": "Bash wants to run a command", "at": .string(Date.now.ISO8601Format()),
        ]
    }

    static func tab(_ id: Int) -> JSON { ["id": .integer(id), "tiles": [["id": .integer(id), "share": 1]]] }

    static func session(_ id: Int, group: Int, name: String, tiles: [Int], hue: String? = nil) -> JSON {
        [
            "id": .integer(id), "group": .integer(group), "name": .string(name),
            "tabs": ["tabs": .array(tiles.map(tab))], "last_chat": JSON(tiles.first), "look": ["color": JSON(hue)],
        ]
    }

    static let sessions: [Int: JSON] = [
        1: session(1, group: 1, name: "Reconnect after sleep", tiles: [1, 2, 3]),
        2: session(2, group: 1, name: "Release notes for 0.4", tiles: [4]),
        3: session(3, group: 2, name: "Pricing page copy", tiles: [5]),
    ]

    private static func node(_ id: Int, _ title: String, _ kind: String, _ harness: String?, group: Int) -> JSON {
        [
            "id": .integer(id), "title": .string(title), "state": "Idle", "kind": .string(kind),
            "harness": JSON(harness), "group": .integer(group),
        ]
    }

    private static func chat(_ ref: AgentRef, _ messages: [JSON], state: JSON, asks: JSON = []) -> JSON {
        [
            "state": state, "asks": asks,
            "tail": ["chat": ref.json, "len": .integer(messages.count), "from": 0, "messages": .array(messages)],
        ]
    }

    private static func change(_ path: String, _ kind: String) -> JSON { ["path": .string(path), "kind": .string(kind)] }

    private static let questions: JSON = [
        "questions": [
            [
                "question": "Which changes should the notes lead with?", "header": "Highlights", "multiSelect": false,
                "options": [
                    ["label": "Editing sent messages", "description": "The most requested change"],
                    ["label": "WSL projects", "description": "New on Windows"],
                    ["label": "Faster start", "description": "Half the time on a cold launch"],
                ],
            ]
        ]
    ]

    static var snapshot: JSON {
        [
            "environments": [
                [
                    "name": .string(environment), "title": "Studio", "host": ["kind": "local"], "next_id": .integer(nextId),
                    "groups": [
                        ["id": 1, "name": "zirconite", "root": .string(root)],
                        ["id": 2, "name": "website", "root": "/work/website"],
                    ],
                    "nodes": [
                        node(1, "Reconnect loop", "Chat", "ClaudeCode", group: 1),
                        node(2, "Shell", "Terminal", nil, group: 1),
                        node(3, "Second opinion", "Chat", "Codex", group: 1),
                        node(4, "Release notes", "Chat", "ClaudeCode", group: 1),
                        node(5, "Pricing copy", "Chat", "Opencode", group: 2),
                    ],
                    "sessions": .array([1, 2, 3].compactMap { sessions[$0] }),
                ]
            ],
            "chats": [
                chat(
                    main,
                    [
                        user("Why does the app hammer the runtime while my laptop sleeps?"),
                        assistant(
                            [
                                tool("1", "Read", "Read", "src/runtime/client.rs"),
                                tool("2", "Grep", "Search", "RETRY_EVERY"),
                                ["text": "The client retries **every second**, forever. `next_delay` returns a constant, so nothing slows it down.\n\nA doubling wait with a limit fixes it. Want me to write it?"],
                            ], running: false),
                    ], state: state()),
                chat(
                    asking,
                    [
                        user("Write the release notes for 0.4"),
                        assistant([["text": "I read the merged changes. One question before I write."]], running: true),
                    ], state: state(working: true),
                    asks: [["chat": asking.json, "ask": 1, "can_allow_always": false, "kind": questions]]),
            ],
            "attention": [
                "waiting": [
                    ["target": asking.json, "kind": "ask", "since": .string(Date.now.addingTimeInterval(-hour / 10).ISO8601Format())]
                ],
                "history": [
                    [
                        "target": main.json, "kind": "finished", "title": "Reconnect loop finished",
                        "at": .string(Date.now.addingTimeInterval(-hour).ISO8601Format()),
                    ]
                ],
            ],
            "usage": ["shown": [usage("ClaudeCode", "Max", [("five_hours", 38, 2), ("weekly", 84, 52)]), usage("Codex", "Pro", [("weekly", 12, 90)])]],
            "models": ["listed": [claude, codex]],
            "hosts": ["local": [["place": ["place": "native"], "agents": ["ClaudeCode", "Codex", "Opencode"]]], "hosts": []],
            "git": [git], "settings": ["default_harness": "ClaudeCode"], "gateway": ["state": "unset"],
        ]
    }

    private static func usage(_ harness: String, _ plan: String, _ windows: [(String, Int, Double)]) -> JSON {
        [
            "host": ["kind": "local"], "harness": .string(harness),
            "reading": [
                "fresh": [
                    "plan": .string(plan),
                    "windows": .array(windows.map { span, used, hours in
                        [
                            "span": .string(span), "used": .integer(used), "limited": false,
                            "resets_at": .integer(Int(Date.now.addingTimeInterval(hours * hour).timeIntervalSince1970)),
                        ]
                    }),
                ]
            ],
        ]
    }

    private static func offer(_ value: String, _ name: String, _ detail: String, recommended: Bool = false) -> JSON {
        [
            "value": .string(value), "name": .string(name), "description": .string(detail), "aliases": [],
            "efforts": ["low", "medium", "high", "xhigh", "max"], "default_effort": "high", "recommended": .bool(recommended),
        ]
    }

    private static let claude: JSON = [
        "host": ["kind": "local"], "harness": "ClaudeCode",
        "models": [
            offer("opus", "Opus", "Most capable for hard work", recommended: true),
            offer("sonnet", "Sonnet", "Fast and capable for daily work"), offer("haiku", "Haiku", "Fastest for small tasks"),
        ],
    ]

    private static let codex: JSON = [
        "host": ["kind": "local"], "harness": "Codex",
        "models": [offer("codex", "Codex", "The default coding model", recommended: true)],
    ]

    private static let git: JSON = [
        "host": ["kind": "local"], "root": .string(root),
        "git": [
            "repo_root": .string(root),
            "status": [
                "head": "a1b2c3", "branch": "reconnect", "upstream": "origin/reconnect", "ahead": 1, "behind": 0,
                "changes": [change("src/runtime/client.rs", "modified"), change("docs/reconnect.md", "untracked")],
                "staged": [change("src/runtime/client.rs", "modified")],
                "unstaged": [change("docs/reconnect.md", "untracked")],
            ],
            "lines": [
                "src/runtime/client.rs": ["added": 18, "removed": 6], "docs/reconnect.md": ["added": 24, "removed": 0],
            ],
        ],
    ]

    static let shell =
        "\u{1b}[32m➜\u{1b}[0m \u{1b}[36mzirconite\u{1b}[0m cargo test\r\n\u{1b}[1;32m   Compiling\u{1b}[0m krad-runtime v0.4.0\r\n\u{1b}[1;32m    Finished\u{1b}[0m in 4.2s\r\nrunning 42 tests\r\ntest reconnect::doubles ... \u{1b}[32mok\u{1b}[0m\r\ntest reconnect::resumes ... \u{1b}[32mok\u{1b}[0m\r\n\r\ntest result: \u{1b}[32mok\u{1b}[0m. 42 passed; 0 failed\r\n\r\n\u{1b}[32m➜\u{1b}[0m \u{1b}[36mzirconite\u{1b}[0m "

    static func answer(_ command: JSON) -> JSON {
        let ask = command["ask"]
        switch (command["area"].text, ask["verb"].text ?? command["verb"].text) {
        case ("file", "list"):
            let directory = ask["dir"].text ?? root
            let isRoot = directory == root
            let folders = isRoot ? ["src", "docs"] : []
            let files = isRoot ? ["Cargo.toml", "README.md"] : ["client.rs", "main.rs"]
            func entry(_ name: String, _ kind: String) -> JSON {
                ["name": .string(name), "path": .string(directory + "/" + name), "kind": .string(kind)]
            }
            return ["kind": "entries", "entries": .array(folders.map { entry($0, "directory") } + files.map { entry($0, "file") })]
        case ("file", "read"):
            return ["kind": "file_text", "text": .string(source), "len": .integer(source.utf8.count), "truncated": false]
        case ("repo", "diff"): return ["kind": "diff", "text": .string(patch)]
        case ("repo", "replace_text"): return ["kind": "text_replaced", "replaced": true]
        case ("repo", "chat_skills"):
            return ["kind": "chat_skills", "skills": [["name": "ship", "description": "Prepare a release"]]]
        case ("chat", "mentions"):
            let query = command["query"].text ?? ""
            let paths = ["src/runtime/client.rs", "src/main.rs", "docs/reconnect.md", "README.md"]
                .filter { query.isEmpty || $0.localizedCaseInsensitiveContains(query) }
            return ["kind": "mentions", "entries": .array(paths.map { ["path": .string($0), "kind": "file"] })]
        default: return ["kind": "done"]
        }
    }

    private static let source = """
        use std::time::Duration;

        const MAX_BACKOFF: Duration = Duration::from_secs(30);

        pub struct Client {
            delay: Duration,
        }

        fn next_delay(current: Duration) -> Duration {
            // Never wait more than the limit
            (current * 2).min(MAX_BACKOFF)
        }
        """

    private static let patch = """
        diff --git a/src/runtime/client.rs b/src/runtime/client.rs
        index 1111111..2222222 100644
        --- a/src/runtime/client.rs
        +++ b/src/runtime/client.rs
        @@ -39,5 +39,6 @@ impl Client {
         }
        \u{20}
         fn next_delay(current: Duration) -> Duration {
        -    RETRY_EVERY
        +    // Never wait more than the limit
        +    (current * 2).min(MAX_BACKOFF)
         }
        """
}
