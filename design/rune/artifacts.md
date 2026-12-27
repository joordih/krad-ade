# Artifacts in Rune: proposal

Status: for discussion. Nothing here is implemented or measured.

Agents would publish HTML artifacts that open beside the chat, painted by Chromium (CEF) in a
process of its own. This replaces the atria approach of the `artifacts` branch of krad-ade
(joordih/krad-ade#55).

## What opencode does

`anomalyco/opencode-rune` is archived. The code continues in `anomalyco/opencode`, under
`packages/desktop`, with an MIT license. It shows agent-made content in four ways.

| | How it is painted | State |
|---|---|---|
| Artifacts and HTML previews | Chromium sidecar | Shipped |
| Static HTML in Files | Native; text, lists and tables only, without CSS or scripts | Shipped |
| `ui` fences in a reply | Native; 18 simple parts, no charts, tables or actions | Shipped |
| Widgets | Native; confined JavaScript with controls, tables, charts and answers to the agent | Closed without merging (anomalyco/opencode-rune#313, anomalyco/opencode-rune#3524) |

How its Chromium sidecar works:

- The app does not link CEF. The engine is a separate process, downloaded when it is needed.
- It renders off screen and shares each frame as a GPU surface: IOSurface on macOS, a D3D11 texture
  on Windows and a dmabuf on Linux. Rune paints it with `El::native_surface`.
- Input goes back to the engine through a local socket.
- Each artifact has its own random origin and a CSP that only allows requests to that origin.

## Why CEF

- Agents already write HTML well, with any layout, chart or interaction.
- It behaves the same on macOS, Windows and Linux.
- Krad Web and iOS could show the same artifacts with the engine they already have.
- The Rune revision pinned here has `El::native_surface`.

What is given up against atria: native painting, a small footprint and an agent that cannot run code.

## Proposal

1. **A small engine of our own**, outside the workspace. opencode's is a full browser, about 40,000
   lines of engine and 32,000 of client. Only painting, input and isolation would be copied, keeping
   the MIT notice.
2. **A client crate** that starts the engine and speaks its protocol. The view stays in `krad-rune`.
3. **The runtime** keeps the files and versions of each artifact and offers agents
   `create_artifact`, `update_artifact` and `read_artifact`. The versions, cards and tabs of the
   krad-ade branch can be ported by hand.
4. **The interface** shows a card in the chat, which opens a tab of the side panel.
5. **Later:** a button in an artifact that answers the chat.

## Costs

- **Download:** opencode's engine is about 130 to 140 MB compressed.
- **Memory:** expected in the hundreds of MB while an artifact is open. To be measured.
- **Releases:** the engine has to be built, hosted and updated for each platform. opencode signs and
  notarizes it on macOS.
- **Security:** agent-written scripts run in Chromium, so its security updates have to be followed.

To limit them: Chromium starts with the first artifact and stops with the last one, hidden artifacts
are slowed down and then closed, and only one or two stay alive at a time.

## First step

A macOS prototype outside the repository: a local HTML file painted by CEF in a Rune window, with
scrolling, clicks and typing. It measures:

- Memory with zero, one and three artifacts, and whether it is returned after closing them.
- The frame rate of the window with an animated artifact beside streaming text.
- The time from click to first paint, with the engine stopped and running.

If memory is too high, the alternative is the system's web view (WKWebView, WebView2): no download,
but different behaviour on each platform and weaker support on Linux.

## To decide

- Is CEF the way to go, instead of atria?
- Are the `cef` crate (Apache-2.0 or MIT), an engine outside the workspace and a new client crate
  accepted?
- Where would the engine be hosted, and who signs it?
