# Artifacts in Rune: proposal

**Status:** for discussion. Nothing here is implemented or measured.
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
| Extra download | About 130 to 140 MB | None | None |
| Memory | High, to be measured | Low | To be measured |
| Linux | Supported | Supported | Weaker |

CEF is proposed because agents already write HTML well, and because Krad Web and iOS could show the same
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
| Client | New crate, without Rune | Starting the engine, input, frames, serving files |
| Engine | Outside the workspace | CEF, painting and isolation |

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

- **Download:** about 130 to 140 MB compressed, only when the first artifact is opened.
- **Memory:** expected in the hundreds of MB while an artifact is open. This is an estimate.
- **Releases:** the engine has to be built, hosted, signed and updated for each system.
- **Upkeep:** Chromium's security updates have to be followed.

To limit them, the engine starts with the first artifact and stops after the last one. Hidden artifacts
are slowed down and then closed, and only one or two stay alive at a time.

## Plan

| Step | Result | Continue if |
|---|---|---|
| 1. Prototype | macOS, outside the repository: a local page in a Rune window, with scroll, clicks and typing | Memory and smoothness are acceptable |
| 2. Isolation | Files served by the app, and tests that try to escape | No test gets out |
| 3. Product | Tools, versions, card and tab, on macOS | It is useful in daily work |
| 4. Systems | Windows and Linux, signed downloads and updates | |
| 5. Later | A button in an artifact that answers the chat | |

The prototype measures:

- Memory with zero, one and three artifacts, and whether it is returned after closing them.
- The frame rate of the window with an animated artifact beside streaming text.
- The time from click to first paint, with the engine stopped and running.

If memory is too high, the alternative is the system's web view (WKWebView, WebView2).

## To decide

1. Is CEF the way to go, instead of atria?
2. Are the `cef` crate (Apache-2.0 or MIT), an engine outside the workspace and a new client crate
   accepted?
3. Where would the engine be hosted, and who signs it?
