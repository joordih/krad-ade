<p align="center">
  <img src="assets/screenshots/social-preview-readme.png" alt="Krad ADE: many coding agents, one native workspace" width="100%">
</p>

<p align="center">
  Run coding agents side by side, inspect their changes and pick up the same session from your phone.
</p>
<p align="center">
  <a href="https://getkrad.dev">Website</a> ·
  <a href="https://getkrad.dev/docs">Docs</a> ·
  <a href="#getting-started">Get started</a> ·
  <a href="#krad-connect">Connect a device</a> ·
  <a href="#build-from-source">Build</a> ·
  <a href="API.md">Agents API</a>
</p>

![A lead chat delegates a passkey implementation and a review. The reviewer’s conversation is open in the right panel.](assets/screenshots/desktop-subagents.webp)

Krad ADE is a native development environment for macOS, Windows and Linux. A project points to a folder.
A session keeps the conversation, open files and terminals for one piece of work together. You can
give a subagent a separate Git worktree, follow its progress and review its diff before bringing
the changes back.

The desktop runs the agents. **Krad Connect** lets a browser, iPhone, iPad or Android device
join that running workspace. You can answer a question from your phone while the build continues
on your computer.

## Getting started

| Start here | What you need |
| --- | --- |
| [Desktop releases](https://github.com/joordih/krad-ade/releases) | Choose a package for your platform. Availability varies by release. [Build from source](#build-from-source) for the latest changes on `beta`. |
| [Krad Web](#krad-web) | A running desktop with the web client included. Try it on the same computer without setting up a private network. |
| [Android](android/README.md) | Android 12 or later. Choose **Explore the demo** in a debug build to try a sample workspace. |
| [iPhone and iPad](ios/README.md) | iOS or iPadOS 26.1 or later. Choose **Try the demo** to explore the SwiftUI client without pairing. |

### Your first session

1. **Open a project.** Pick a repository on this computer, in WSL or on an SSH host. Check the
   destination above the composer before starting work.
2. **Choose an agent.** Install and sign in to a supported tool on the machine that will run it.
   Check **Settings → Harnesses** if a tool is missing. The picker shows models and effort levels
   available on that host.
3. **Choose a permission mode.** Start with **Manual** to review edits and commands as the agent
   requests them. Use **Plan** to discuss an approach first.
4. **Give the agent a specific task.** Try the prompt below on a project with an existing test suite.
   Open the subagent row to follow its work or answer a request.

> Find a missing test for the login flow. Ask a subagent to write it in a separate worktree.
> Run the test and show me the diff before changing the implementation.

<details>
<summary>Agent setup, models and permissions</summary>

| Integration | Setup |
| --- | --- |
| Claude Code, Codex, opencode v2 | Make `claude`, `codex` or `opencode` available on the host’s `PATH` and sign in with that tool. |
| Antigravity, Command Code and other ACP agents | Configure the agent under **Settings → ACP agents**. The adapter supplies the available models. |
| Gateway | Set the endpoint, key and models under **Settings → Gateway** for a compatible Anthropic or OpenAI endpoint. |
| MCP tools | Configure servers in **Settings → MCP** or review the project’s `.mcp.json` before trusting it. |

**Accept edits** lets the agent change files without asking about every edit. **Auto** delegates
more decisions to the agent. The controls available depend on the selected agent.

![The desktop model picker with Claude Code models and an effort slider](assets/screenshots/desktop-picker.webp)

</details>

## Features

### Work with several agents

A lead can split a task among subagents and receive their reports in the conversation. Open any
worker in the side panel to read tool calls, send a follow-up or answer a permission request. Use
**Variants** when you want competing solutions to the same problem. Compare their diffs, test
results, time and usage before choosing one.

**Inbox** collects questions, permissions, errors and finished turns. **Usage** shows provider
limits, reset times, tokens and costs when the provider supplies them. A session can keep working
while you switch to another project.

### Review the code in context

Open **File changes** beside a chat to inspect what changed. Select a file to compare revisions,
comment on a line or revert a block. For a larger edit, switch to **Editor** and keep the agent
beside your code. The editor supports project search, language servers, diagnostics and a minimap.

![Editor mode with a Rust file, project tree, test output and a review conversation](assets/screenshots/desktop-editor.webp)

<details>
<summary>See the diff viewer and terminal side by side with chat</summary>

**Inspect a change.** Follow the session’s edits from the file list to the affected lines.

![The changes panel showing a Rust diff and modified files next to the chat](assets/screenshots/desktop-changes.webp)

**Verify the result.** Run the project’s tests in a terminal attached to the session.

![A terminal showing test results alongside the agent’s response](assets/screenshots/desktop-terminal.webp)

</details>

### Keep work moving between sessions

| When you want to… | Use |
| --- | --- |
| Explore a different approach | Fork a chat from an earlier message, or rewind and inspect which files would be restored. |
| Repeat a task across repositories | Save a session template under `.krad-ade/templates` with the initial prompt and agent settings. |
| Run a recurring check | Give a Kraddie instructions and memory, then trigger an automation on a schedule or an event. |
| Review a pull or merge request | Connect GitHub or GitLab under **Settings → Integrations** to inspect changes, discussions and checks. |
| Keep a decision near the code | Write a Markdown note, link to source and find it later from the command palette. |
| Move a long task off your computer | Configure an SSH host or cloud runner. Review the destination and uncommitted changes before transferring a session. |
| Inspect an interactive HTML result | Open an artifact beside the chat. The [artifact engine](crates/krad-rune/README.md#artifacts) currently requires a separate macOS setup. |

## Krad Connect

Open **Settings → Krad Connect** on the desktop. Keep Krad running while using a paired client.
Only pair devices you trust. Depending on their permissions, they can read conversations, direct
agents and approve actions on your computer.

### Android and iOS

1. Install [Tailscale](https://tailscale.com/download) on the computer and mobile device. Connect
   both to the same private network and enable MagicDNS and HTTPS certificates for that network.
2. Turn on **Let your phone connect** in Krad. Wait for the HTTPS address, then choose **Pair a phone**.
3. Scan the QR code in the mobile client or enter the address and one-time code. The code expires
   after ten minutes. To revoke access, choose **Remove** on the desktop.

<p align="center">
  <img src="assets/screenshots/android-home.png" width="31%" alt="Android Home with a project composer, activity, usage and recent sessions">
  <img src="assets/screenshots/android-chat.png" width="31%" alt="Android chat showing the agent’s tool calls, Rust code and checklist">
  <img src="assets/screenshots/android-inbox.png" width="31%" alt="Android Inbox with a command request, a plan and a question">
</p>
<p align="center"><em>Android demo · Home, chat and Inbox</em></p>

**Android** remembers multiple paired computers and connects to one at a time. Choose a project,
start or resume a chat, change the model and effort, and answer requests. When you return to the
app, it synchronizes with the desktop. Wider windows show the session list and chat together.

![Android tablet in the light theme with project sessions and the selected chat in two panes](assets/screenshots/android-tablet.png)

<details>
<summary>Approving a plan on Android</summary>

Read the complete original text, including Markdown link definitions. Choose **Manual**,
**Accept edits** or **Auto** when available, or request changes. Granting a permission or approving
a plan requires device authentication. If the connection or request changes during authentication,
review the current request again.

<p align="center">
  <img src="assets/screenshots/android-plan.png" width="320" alt="The original plan text and Manual mode, with approval disabled until a screen lock is set">
</p>

</details>

**iPhone and iPad** use a native SwiftUI client. Open a session, answer requests, inspect files
and changes, or use the terminal attached to the computer. See the [iOS setup guide](ios/README.md)
for pairing, demo mode and simulator tests.

### Krad Web

For a browser on the desktop itself, enable **Open Krad in a browser on this computer** and choose
**Pair a browser → Open in browser**. The local address is `http://127.0.0.1:7421`. A browser on
your private network can use the phone connection’s HTTPS address instead. Krad serves one address
at a time. Switching addresses preserves existing pairings.

### Themes

Krad includes 28 themes. Android can also import desktop theme JSON files and synchronize personal
themes from the paired computer. The [theme catalog](web/docs/protocol.md#theme-catalog) requires
read access. If the server cannot read its themes, Android keeps its last valid copy.

<details>
<summary>Desktop appearance settings and theme files</summary>

![Desktop appearance settings with dark and light previews, interface scale and font controls](assets/screenshots/desktop-settings.webp)

Browse the [theme files](assets/themes) or start with [Krad Dusk](assets/themes/builtin/krad-dusk.json).
The desktop also provides Krad Light and Krad Dark directly from its built-in palettes.

</details>

## Build from source

### Desktop

The [Beta workflow](.github/workflows/beta.yml) builds a [prerelease](https://github.com/joordih/krad-ade/releases)
for macOS, Windows and Linux when changes land on this branch. Krad Beta has a separate icon and
shares its configuration folder with Krad ADE. Run one at a time. Beta does not update itself.

Install Git, [rustup](https://rustup.rs/), [just](https://github.com/casey/just), the
[GitHub CLI](https://cli.github.com/) and Node.js 22 with npm. The repository pins its
[Rust nightly](rust-toolchain.toml). The Ghostty recipe uses the GitHub CLI to download the
prebuilt terminal library. Authenticate with `gh auth login` if needed.

| Platform | Additional build requirements |
| --- | --- |
| macOS | Xcode command line tools and CMake |
| Linux | Vulkan drivers, a C/C++ toolchain, CMake, pkg-config, libclang and development headers for ALSA, libxkbcommon and Wayland |
| Windows | Rust’s `x86_64-pc-windows-gnu` target, MinGW GCC and pkgconf in MSYS2 UCRT64. Run `just conpty` from the repository before building. |

```sh
gh repo clone joordih/krad-ade
cd krad-ade
git switch beta
just ghostty-libs
just web
cargo build --release -p krad-app
cargo run --release -p krad-rune
```

Building `krad-app` puts the `krad` CLI and its `krad-ade-agents` alias beside the desktop executable.
The desktop embeds the web client at compile time. After changing `web/`, run `just web` and rebuild
the desktop. Set `KRAD_WEB_REQUIRED=1` during compilation to fail the build if the web bundle is missing.

### Mobile

**Android.** Open [android/](android/) in Android Studio. Install SDK platform 37.1 and build tools
37.0.0. The Gradle daemon uses JDK 25 and the Java source level is 17. From the repository root,
build and install the debug app on a connected test device with the following commands.

```sh
cd android
./gradlew :app:assembleDebug
adb install -r -t app/build/outputs/apk/debug/app-debug.apk
```

On Windows use `gradlew.bat`. The [Android guide](android/README.md) covers signing, the demo,
instrumented tests and compatibility checks. Keep your release signing key outside the repository.

**iOS.** Open [Krad.xcodeproj](ios/Krad.xcodeproj) in Xcode 27 or later. Select the Krad scheme
and an iPhone or iPad simulator, then press Run. For a physical device, choose a signing team first.

## Keyboard

| Desktop action | Windows and Linux | macOS |
| --- | --- | --- |
| Command palette | Ctrl + Shift + P | ⌘ K |
| New chat tab | Ctrl + T, or Ctrl + Shift + T in a terminal | ⌘ T |
| New agent with a prompt | Ctrl + Alt + N | ⌘ ⌥ N |
| Find in files | Ctrl + Alt + F | ⌘ ⇧ F |
| Settings | Ctrl + , | ⌘ , |

See the [desktop guide](crates/krad-rune/README.md) for tab behavior, SSH sessions, settings,
extensions and shortcuts specific to the editor and terminal.

## Architecture

The Rust runtime owns live sessions, agent processes and terminal state. The desktop connects
through `krad-client`. Krad Connect exposes the same runtime to paired clients over WebSocket.
Each connection negotiates a protocol revision and permissions before subscribing to updates.

| Area | Source |
| --- | --- |
| Desktop UI and colors | [Rune client](crates/krad-rune), [palette](crates/krad-palette) |
| State and persistence | [Runtime](crates/krad-runtime), [client](crates/krad-client), [store](crates/krad-store) |
| Agent conversations and tools | [Chat](crates/krad-chat), [agent bus](crates/krad-agents) |
| Terminal and remote machines | [PTY and ConPTY](crates/krad-pty), [libghostty-vt integration](crates/krad-term), [hosts](crates/krad-host) |
| Connected clients | [Web listener](crates/krad-web-listener), [React web client](web), [SwiftUI](ios), [Java and Compose](android) |

For a new client, start with the [runtime protocol](web/docs/protocol.md) and its
[wire schema](sdk/schema/krad-runtime-protocol.json). For scripts that coordinate agents, use
the [Agents API](API.md). For an extension that contributes commands or views, see the
[Rust SDK](sdk/rust/README.md) or [TypeScript SDK](sdk/typescript/README.md).

## Contributing

Read the [contribution guide](CONTRIBUTING.md) and [engineering rules](CLAUDE.md) first.
Use the [glossary](CONTEXT.md) for project terminology. Report security issues through
[SECURITY.md](SECURITY.md).

Run the checks for the parts you changed. Start each command in the repository root.

| Area | Checks |
| --- | --- |
| Rust workspace | `just format-check`, `just lint`, `just release-preflight` |
| Web | `npm --prefix web ci`, `npm --prefix web run typecheck`, `npm --prefix web test` |
| Android | `cd android && ./gradlew test lint checkLanguages checkPackages checkModules checkMaterial` |
| iOS | [Simulator test command](ios/README.md#test-it) |

## License

Krad is available under either the [Apache License 2.0](LICENSE-APACHE) or the
[MIT License](LICENSE-MIT), at your option. Unless explicitly stated otherwise, contributions
intentionally submitted for inclusion are dual licensed under those terms.

Third-party notices are included with the [icons](assets/icons), [file icons](assets/file-icons/LICENSE.md)
and [fonts](assets/fonts).
