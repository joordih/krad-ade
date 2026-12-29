---
name: krad-add-harness
description: Add a new harness (a coding agent CLI such as Kimi, Goose, Cursor or Copilot) to Krad ADE, or judge how one should be integrated, over ACP or headless (stream-JSON, app server, HTTP server). Use when the user wants Krad to support another agent CLI, asks "ACP or headless/native?" for one, or wants to move an existing harness from one to the other.
---

# Add a harness to Krad

Two parts with a stop between them: an **assessment** of the CLI, built on evidence from running it, and
the **integration** at the level the user picks. Asked only for an opinion, end after the assessment.

Work in the krad repo and follow its `CLAUDE.md`. Answer in the user's language.

## 1. Identify the CLI

Check the program is installed (`command -v`), and record its version, its `--help` and the help of any
subcommand about `acp`, `server`, `exec`, `print`, `output-format` or `wire`. Look at what Krad already
has: `BUILT_IN_ACP_AGENTS` in `crates/krad-domain/src/agent/acp.rs` and `AgentPreset` in
`crates/krad-domain/src/agent/preset.rs`. It may be there already, at a lower level than the user wants.

If it is not installed, assess from its official docs and source, mark every such fact `docs only`, and
ask before installing anything.

The ACP registry (`https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json`) gives the
current version, package and ACP arguments of the agents listed in it.

Compare the installed version with the vendor's current release. The program on the user's `PATH` can be
an abandoned one: Kimi's old Python CLI and its replacement are both called `kimi`. Assess the version
Krad would support, and say which facts come from the installed one.

Done when you can list every machine interface the CLI has, each with its exact command, and know
whether the installed version is the current one.

## 2. Check the terms first

Find what the vendor's current terms and docs say about third-party apps driving the CLI in each
interface, and about using the user's subscription from them. Quote the sentence and its URL.

This comes first because it overrides everything technical, and it is read live because terms change.
Krad deleted a complete headless chat for Antigravity over its terms (commit `426e0150`, 29 November
2026), and Google's terms have permitted headless use since about a day later. A reason in the git
history was true on its date. Usage rules may also allow chats and bar unattended runs; that affects
Krad's automations, so report the two apart.

Read in the same pages whether the vendor trains on what the user sends, and how to opt out. Put it at
the top of the report when it does: the user is about to point the agent at private code.

Done when each interface is `allowed`, `forbidden` or `not found`, with its source. `not found` is an
honest answer that the user has to weigh; say it rather than inferring permission.

## 3. Probe it

Declared is not working: an agent may announce a mode and refuse it, or answer `initialize` and then
refuse the session for this account. Run the bundled probe, which works in a temporary folder and
approves nothing:

```bash
P=<this skill's folder>/scripts/probe_acp.py
python3 $P --set-modes -- <program> <acp args>
python3 $P --turn "Create a file named a.txt containing the word hi" -- <program> <acp args>
```

The first spends no tokens. The second runs a model turn on the user's account and shows whether text
streams, whether the agent asks before writing, and with which options; one or two such turns are fine,
more need the user's word. A turn that ends well with no text usually hides a failed sign-in: look in the
CLI's log before judging the agent. Tell the user when the probe reports a session it could not delete.

For the headless side, read the help and docs of its protocol and, when it could win step 4, run one
turn of it in a temporary folder with its default permissions. Establish its **shape**:

| Shape | Example | Can hold a chat? |
|---|---|---|
| Two-way protocol: asks reach the client and wait for its answer | Claude Code stream-JSON with control requests, `codex app-server`, opencode's HTTP server | Yes |
| One-way asks: prompts in, events out, even when one process takes many prompts | `codex exec --json`, `agy --input-format stream-json` | No: permissions and questions have nobody to answer them, so they are denied, skipped or approved unseen |

Done when every row of the evidence table in step 5 is filled from output you saw, or marked
`docs only` or `not checked`.

## 4. Decide

Take the first rule that applies:

1. **An interface the terms forbid is out**, however good it is.
2. **ACP is the CLI's own and passes the probe → ACP.** Krad's ACP client already covers streaming,
   permissions, questions, modes, models, plans, resume and sign-in, so the harness costs a table entry
   instead of a protocol to maintain, and every later fix to the client reaches it for free.
3. **ACP only through an adapter → ACP if the adapter is maintained** by the vendor or by the
   `agentclientprotocol` organisation and passes the probe. The adapter is a second program that must be
   installed and keep up with the CLI.
4. **Headless only when all three hold**: it is a two-way protocol; it gives something a Krad user would
   miss over ACP, named concretely; and that gap cannot be closed with a vendor `_meta` extension or a
   side command beside ACP. Plan usage, sign-in checks and history are usually side commands: agy's
   quota comes from `agy usage --json` while its chats run over ACP.
5. **None of them → terminal only.** The CLI runs in a Krad terminal, without a chat.

**Moving a harness that already works is a different question**, since its cost is already paid. List what
its chat does today and check each item in Krad over the other interface, reading the code: some ACP
features are switched on for one agent only (`hears_mid_turn`, `rewind.rs`, `checkpoint.rs`). Recommend
the move only if nothing users rely on is lost, and count the code that would really go, because usage,
history and model lists often stay. An adapter that starts the same native server removes no dependency.

For scale: Command Code over ACP, with usage, health and its terminal, was about 750 lines. Codex and
opencode, native, were about 2,800 and 3,500 for their first version, and each new chat feature is
written again for each of them.

For ACP, also pick the **level**, the lowest that gives what the user asked for:

| Level | What the user gets | Cost |
|---|---|---|
| A. Settings entry | A chat, today, on their own computer | No code: `acp.agents` in `settings.json` |
| B. Built-in ACP agent | Everyone gets it, with its name, mark and install command (like Codex over ACP) | A table entry, icon, web mirror |
| C. Built-in plus native preset | Also its terminal with resume, health and sign-in check, plan usage, shared history (like Command Code, Antigravity) | A new `AgentPreset` variant |

Level C needs the CLI to have what it shows: a resume flag for the terminal, a status command for
health, a readable quota for usage. Leave out the parts it lacks.

## 5. Report and stop

Give the recommendation in this format, then wait for the user's choice before editing the repo. This is
their call: it decides what Krad maintains for years.

```markdown
## <CLI> <version>: <ACP level A/B/C | headless | terminal only>
<Why, in two or three sentences, naming the rule that decided it.>

| | ACP (`<command>`) | Headless (`<command>`) |
|---|---|---|
| Terms for third-party apps | | |
| Shape / maintained by | | |
| Session opens on this account | | |
| Streams text, reasoning, tools | | |
| Permissions and questions reach the client | | |
| Modes (and which Krad mode each one is) | | |
| Plan approval | | |
| Models and effort | | |
| Resume, list, fork, close, delete | | |
| Message mid-turn | | |
| Usage and limits | | |
| MCP servers, images | | |

**What Krad would lack:** …
**Work:** <files or areas, and what is optional>
**Not checked:** …
```

Skip the headless column only if the CLI has no headless interface, and say so.

## 6. Integrate

- ACP, any level: read [references/acp-integration.md](references/acp-integration.md).
- Headless: read [references/headless-integration.md](references/headless-integration.md).
- Terminal only: the native preset part (level C) of the ACP reference, leaving `has_structured_chat`
  false and no built-in ACP agent.

Finish with the checks in the reference and report which ones ran, on which platform, and what the real
agent did. A harness counts as working once a real turn ran through Krad's own client; the probe only
shows that the agent speaks the protocol.
