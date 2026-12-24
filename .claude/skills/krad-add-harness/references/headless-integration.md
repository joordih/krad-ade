# Integrate a headless protocol

A new protocol client in `krad-chat` plus everything a native harness has. Confirm with the user that
they want this size of change, and split it into PRs: the chat first, extras later.

Read the closest precedent before designing:

| The CLI offers | Copy the structure of | First commit |
|---|---|---|
| JSON-RPC over stdio | `crates/krad-chat/src/harness/codex/` | `5855ea22` |
| An HTTP server with an event stream | `crates/krad-chat/src/harness/opencode/` | `09ee52c5` |
| NDJSON with control requests | `crates/krad-chat/src/{live,process,parse,control}.rs` | |

## The chat

1. A module `crates/krad-chat/src/harness/<harness>/` whose chat implements `LiveHarness` (`live.rs`): it takes
   each `Order` and emits `LiveEvent`s. An `Order` the CLI cannot do has to surface, not vanish.
2. Wire types as serde structs, tolerant of unknown fields and event kinds: the CLI updates by itself on
   the user's computer, ahead of Krad.
3. Asks held until the user answers, and settled when the turn ends or is interrupted.
4. Permission modes mapped to the CLI's own policy, never to a wider one than chosen.
5. History read back from the CLI's store, so that a resumed chat shows its messages.
6. Tests with recorded output of the real CLI, plus an `#[ignore]` live test.

## The rest of the app

- The `AgentPreset` variant, with everything under "Level C" in
  [acp-integration.md](acp-integration.md), here with a structured chat: `chat_preference` returns a
  place and `worker_surface` is `Chat`.
- `ChatBackend`, `ChatLaunch` and `runs_in_runtime` in `crates/krad-runtime/src/chats/`, and the model
  listing in `crates/krad-runtime/src/harnesses/models.rs`.
- The fixed lists of harnesses in `krad-rune`, which compile without the new one:
  `grep -rnE "AgentPreset; [0-9]+\]" crates`.
- Whatever `grep -rln "AgentPreset::Codex" crates` shows and the compiler did not point at.

If the CLI also speaks ACP, decide with the user whether to offer both: `stands_for` and `OfferedTwin`
let one stand in for the other, at the cost of maintaining two.

## Checks

Those of the ACP reference, with the live test of the new module instead of the ACP one, and the same
round in the app.
