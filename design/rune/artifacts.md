# Artifacts in Rune

**Status:** decided: artifacts are built with CEF, the way opencode does it. A macOS prototype works and
has been [measured](#prototype-results). The first version inside Krad works on macOS with an engine built locally.

**Reference:** [how opencode builds its integrated browser](opencode-browser.md).

## The idea

An agent often has something to show that does not fit in a message: a dashboard, a diagram, a mockup,
an interactive explanation. With artifacts it writes a small web page, and Krad opens it beside the
chat.

The page is painted by Chromium (CEF), running in a process of its own. Rune draws the result inside
the window, like any other part of the interface. This replaces the atria approach of the `artifacts`
branch of krad-ade (joordih/krad-ade#55).

## How it would feel

1. The user asks for a comparison of two plans.
2. The agent publishes an artifact. A card with its title appears in the chat.
3. Clicking the card opens it in a tab of the side panel. It can be scrolled, clicked and typed in.
4. The user asks for a change. The agent publishes a new version and the open tab shows it.
5. Earlier versions stay available from the tab.

## Why CEF

| | CEF | atria | System web view |
|---|---|---|---|
| What an agent can make | Any web page | What its components allow | Any web page |
| Same result on every system | Yes | Yes | No |
| Agent-written code runs | Yes, isolated | No | Yes, isolated |
| Extra download | About 105 MB | None | None |
| Memory | About 240 MB with one open | Low | To be measured |
| Linux | Supported | Supported | Weaker |

CEF was chosen because agents already write HTML well, and because Krad Web and iOS could show the same
artifacts with the browser engine they already have. opencode ships this design today, on Rune, with an
MIT license.

What is given up against atria is native painting, a small footprint and the certainty that an agent
cannot run code.

opencode also has three native ways to show agent content: static HTML without styles, simple `ui`
fences, and widgets, which were closed without merging (anomalyco/opencode-rune#313,
anomalyco/opencode-rune#3524). None of them can show a full page.

## How it would work

```mermaid
flowchart LR
    agent[Agent] -- "create, update, read" --> runtime[krad-runtime<br/>files and versions]
    runtime -- event --> card[Card in the chat]
    card -- click --> tab[Side panel tab<br/>krad-rune]
    tab --> client[Client crate]
    client -- "input, size" --> engine[Engine<br/>CEF, separate process]
    engine -- "GPU frames" --> client
    engine -. "asks for each file" .-> client
    client -. "reads it" .-> runtime
```

| Piece | Where | Job |
|---|---|---|
| Tools | `krad-runtime` | `create_artifact`, `update_artifact` and `read_artifact` for the agents |
| Storage | `krad-runtime`, `krad-store` | The files and versions of each artifact |
| Card and tab | `krad-rune` | Showing, opening and changing version |
| Client | `krad-artifacts`, without Rune | Starting the engine, input, frames, serving files |
| Engine | `artifact-engine`, outside the workspace | CEF, painting and isolation |

- **The engine is small and our own.** opencode's is a full browser, about 46,000 lines of engine and
  39,000 of client. Only painting, input and isolation would be copied, keeping the MIT notice.
- **The engine never reads the artifact itself.** It asks for each file and the runtime provides it, so
  artifacts of SSH and cloud sessions work like local ones.
- **The krad-ade branch is not lost.** Its versions, cards and tabs can be ported by hand.

## Security

An artifact is code written by an agent, so it is treated as untrusted:

- It has its own browser context and a random origin, without cookies or sessions.
- It can only load its own files. No internet, no CDN, no access to the computer.
- Downloads, forms and device permissions are blocked.
- It runs inside Chromium's sandbox.

The cost is that an artifact has to include every library it uses. The tool has to tell the agent so.
The layers are explained in the
[reference](opencode-browser.md#layers-of-isolation).

## Costs

- **Download:** about 105 MB compressed and 277 MB on disk, only when the first artifact is opened.
- **Memory:** about 240 MB with one artifact open and nothing with the engine stopped.
- **Releases:** the engine has to be built, hosted, signed and updated for each system.
- **Upkeep:** Chromium's security updates have to be followed.

To limit them, the engine starts with the first artifact and stops after the last one. A hidden artifact
is paused, the engine stops five minutes later, and only the page on screen is alive.

## Plan

| Step | Result | Continue if |
|---|---|---|
| 1. Prototype | macOS, outside the repository: a local page in a Rune window, with scroll, clicks and typing | Memory and smoothness are acceptable |
| 2. Isolation | Files served by the app, and tests that try to escape | No test gets out |
| 3. Product | Tools, versions, card and tab, on macOS | It is useful in daily work |
| 4. Systems | Windows and Linux, signed downloads and updates | |
| 5. Later | A button in an artifact that answers the chat | |

Steps 1 and 2 were done on macOS in a prototype outside the repository. Step 3 is written: tools, versions,
card and tab. Chats without Krad's MCP server, such as
opencode, save artifacts with the `krad-ade-agents artifact` command instead.

## Prototype results

Measured on an Apple M4 with 16 GB and a 60 Hz display, with Chromium 158. The computer was busy with
other work, so the figures are indicative.

**Memory of the engine**, all its processes together:

| Situation | Memory |
|---|---|
| No artifact opened yet | 0 MB |
| 1 artifact | 238 MB |
| 3 artifacts, one of them animated | 423 MB |
| Two of them closed | 228 MB |
| Engine running without artifacts | 137 MB |
| Engine stopped | 0 MB |

**Smoothness**, with text streaming beside the artifact:

| Situation | Window | Engine CPU (100% is one core) |
|---|---|---|
| Text only | 59.7 fps | 0% |
| 1 static artifact | 60.0 fps | 1% |
| 1 animated artifact | 59.7 fps | 28% |
| 3 animated artifacts | 59.8 fps | 68% |

The longest single gap was 83 ms with artifacts and 33 ms with text only.

**Time until the first image reaches the app:**

- Engine stopped: 0.5 to 0.8 s.
- Engine running: 0.14 to 0.2 s.
- The very first start after building the engine: 4.6 s, seen once. The cause is not confirmed.

**Behaviour:** clicks, scroll, typing with accents, composed characters and `<select>` lists work through
Rune, with simulated events. The 14 isolation checks pass: no internet, files, camera, location, pop-ups
or navigation away.

**What it changes:**

- The engine stops after a while without artifacts. That returns 137 MB, and starting it again takes
  about half a second.
- Chromium 158 needs seven helper apps on macOS. See the
  [reference](opencode-browser.md#8-installing-and-updating).

## Still open

Where the engine is hosted and who signs it. It is not needed until step 4, because the prototype is
built and signed locally.
