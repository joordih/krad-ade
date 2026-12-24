# Integrate over ACP

The precedents are the best map, because the file list moves: read the diffs before editing.

- Level B: how `codex-acp` appears in `crates/krad-domain/src/agent/acp.rs` and `web/src/state/harnesses.ts`.
- Level C: `git show 0ba00970` (Command Code) and `git show b8f42efa` (its program name). Its UI lived in
  `krad-ui`, since replaced by `krad-rune`. For where things are today:
  `grep -rnE "CommandCode|command-code|command_code" crates web/src README.md`.

## Level A: a settings entry

No repo change. Give the user the agent for `acp.agents` in `settings.json` (`id`, `name`, `program`,
`args`, optional `env` and `terminal`); the shape is `AcpAgent` in `crates/krad-domain/src/agent/acp.rs`. The
app reads that file at start and is its only writer: they add the agent from Krad Web (Settings,
Integrations), or edit the file with the app closed, since the desktop's Settings only lists agents. A key in `env` is a secret reference (`McpValue`), never the
value itself.

## Level B: a built-in agent

1. Add the entry to `BUILT_IN_ACP_AGENTS`. What the fields decide:
   - `program`: a name nothing else on any platform uses. Command Code's `cmd` alias is also the Windows
     prompt, so every Windows computer looked like it had it installed.
   - `upkeep`: `ByApp` only for adapters the app installs and updates itself; a user's CLI is `ByUser`.
   - `adapts`: the native preset it belongs to in the model picker.
   - `history_with`: set it when the ACP agent and the CLI share the same stored conversations. It also
     makes a native preset without a chat open its chats through this agent.
   - `stands_for`: only when it can replace a native chat (Claude Code's adapter).
2. Mark: `AcpMark`, the svg in `assets/icons/brand-*.svg` (the vendor's own, one colour), and the name in
   `crates/krad-rune/src/ui/provider.rs`.
3. Mode names: if the agent's mode ids are not in `crates/krad-domain/src/agent/acp/permission.rs`, add the
   ones whose meaning is documented. Check the ids that already match too, because the match is by name
   alone: in Kimi 2.x `auto` never asks while `yolo` still asks about risky actions, the reverse of
   Krad's Auto and Bypass, and `agent` asks before writing in Copilot but wrote without asking in
   codex-acp 1.4.0. When a common word means different things, match the longer id the agent sends. An id you cannot match stays unmapped: the user still sees it by its own name,
   whereas a wrong match gives an agent more permission than the user chose. With no match for the mode
   the user picked, the agent stays in its own default, so check what that default does without asking.
4. The web keeps its own copy: `BUILT_IN_ACP`, `MARK_ICON` and `MARK_TONE` in
   `web/src/state/harnesses.ts`.
5. Update the tests that list the built-in agents, and the README's list of harnesses.

## Level C: a native preset too

Add the `AgentPreset` variant and let the compiler lead: the matches over it are meant to be exhaustive.
Answer each one from the assessment's evidence. These do **not** fail to compile when forgotten:

- `AgentPreset::NATIVE` and the ts type string above the enum, both in `agent.rs`; then
  `KRAD_WRITE_TS=1 cargo test -p krad-protocol --features ts --test typescript`.
- `CHECKED_HARNESSES` and the setup in `harness/health.rs`, with the sign-in probe in
  `crates/krad-chat/src/health.rs`. Take the minimum version from the one you tested.
- `PLAN_USAGE_HARNESSES` in `plan_usage.rs`, with a reader beside `krad-chat/src/harness/command_code/usage.rs`.
- The stored names in `agent/stored.rs`. They are persisted, so they are permanent.
- Comparisons with one harness, such as `hears_mid_turn` (`agent.rs`), `rewind.rs` and `checkpoint.rs`:
  find them with `grep -rnE '(==|matches!\().*(Antigravity|Opencode)|"antigravity"' crates`.
- The web's lists: `state/harnesses.ts` (including `isChatHarness`), `state/health.ts`,
  `state/usageModel.ts`, `state/kraddieFile.ts`, `ui/kraddies/KraddieCard.tsx`.

## What agents do differently

Each of these broke a real chat. Check them with the agent, not with its docs:

- **Questions sent as permissions.** Command Code asks its questions through
  `session/request_permission`, every option being `allow_once`. `krad-chat/src/harness/acp` tells them apart in
  `asks/pick.rs`.
- **Repeated option kinds.** Two options may share a kind, so they are shown by the agent's own names.
- **Plans.** Agents hand over a plan as a mode change, a permission or a file. agy writes a file whose
  metadata asks for review (`worker/planning.rs`). Run one turn in plan mode, approve it and see that it
  carries on.
- **Modes in two places.** Modes come in `modes`, in a config option of category `mode`, or both.
  opencode only has the option.
- **Refused choices.** An agent can refuse a mode it announced. Krad must show the mode it really runs.
- **Models only in `models`.** Kimi has no config options and folds thinking into the model id.
- **System prompt.** Some agents take it through a capability (`standard_system_prompt` in
  `acp/setup.rs`), agy through its own `_meta` (`acp/meta.rs`), most not at all.

Fix a difference in the shared client by what the agent sends, not by its name, so the next agent
benefits too. Branch on a name only for a vendor extension.

## Checks

1. The Verification section of `CLAUDE.md` for each crate touched, plus `npm run typecheck` and
   `npm test` in `web/`.
2. The real agent through Krad's client (spends one turn). It needs at least two modes in `modes` and a
   model list, so an agent without them, such as Kimi, fails it for that reason and needs its own test:

   ```bash
   KRAD_ACP_LIVE_AGENT="$(command -v <program>)" KRAD_ACP_LIVE_ID=<agent id> \
     cargo test -p krad-chat a_built_in_acp_agent_opens -- --ignored
   ```

3. For anything vendor specific, add an `#[ignore]` test next to it in
   `crates/krad-chat/src/harness/acp/chat/tests/live.rs`.
4. Ask the user to try in the app: a turn that writes a file, a question, plan mode with its approval,
   changing mode and model, and reopening the app to resume.
