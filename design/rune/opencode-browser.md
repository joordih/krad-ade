# How opencode builds its integrated browser

Reference for building [artifacts in Krad](artifacts.md). Sections 1 to 9 describe
opencode's code. Section 10 says what Krad would take from it.

Read from [`anomalyco/opencode`][repo] at commit `67c9ff8b`, folder `packages/desktop` (MIT). Paths
are relative to that folder unless they start with `packages/`. It was read, not built or measured.

## 1. In short

The app does not link Chromium. It starts a second program, the engine, which runs CEF without a
window. The engine paints each page off screen and shares every frame with the app as a GPU surface.
The app draws that surface with Rune and sends mouse, keyboard and size changes back.

```mermaid
flowchart LR
    subgraph app[opencode desktop]
        ui[Browser tab<br/>features/browser]
        client[Client<br/>crates/browser-pane]
        rune[Rune<br/>El::native_surface]
        ui --> client
        client --> rune
    end
    subgraph engine[Engine process]
        manager[EngineManager<br/>apps/browser-engine]
        cef[CEF browser process]
        helpers[Helpers<br/>renderer, GPU, network]
        manager --> cef
        cef --> helpers
    end
    client -- "HostMsg: open, input, resize" --> manager
    manager -- "EngineMsg: title, cursor, state" --> client
    cef -- "GPU frames" --> client
```

| Part | Path | Rust lines | Job |
|---|---|---|---|
| Engine | [`apps/browser-engine`][engine] | 45,578 | Runs CEF, owns tabs, paints, enforces isolation |
| Client | [`crates/browser-pane`][client] | 38,808 | Installs and starts the engine, speaks the protocol, holds the Rune element |
| Interface | [`features/browser`][feature] | 31,267 | Tabs, address bar, prompts, agent tools, preview routing |
| Rules | [`crates/browser-policy`][policy] | 5,609 | Which URLs, paths and headers are allowed; shared by app and engine |

Most of this is a full browser: cookies, history, extensions, passkeys, downloads, agent tools.
Artifacts use a small part of it.

The engine pins `cef = "=158.1.0"` (the [tauri-apps/cef-rs](https://github.com/tauri-apps/cef-rs)
bindings) with only the `sandbox` feature. It is not in the app's dependency tree, so the app builds
without CEF.

## 2. Starting and stopping

1. The app starts the engine with `--socket <path>`, `--lang` and the profile folder in
   `OPENCODE_BROWSER_PROFILE`. It adds the GPU to use on Windows and Linux, or `--cpu-frames` when
   the app itself has no GPU ([`transport/proc.rs`][proc]).
2. The engine opens its socket before starting CEF, so the app can already connect and queue messages.
3. It starts CEF with `windowless_rendering_enabled` and `external_message_pump`
   ([`cef_runtime.rs`][cefrt]).
4. The app sends `Hello` with what it supports. The engine answers `Ready` with what it supports. Both
   sides use this to work with older versions of each other.

**One loop.** The engine's main thread handles app messages and calls `cef::do_message_loop_work()`
when CEF asks for it. Otherwise it sleeps, with a safety wake-up of 16 ms when busy and up to 30 s
when idle ([`lib.rs`][lib]).

**macOS needs two extra things.** The process must have an `NSApplication` subclass that implements
`CefAppProtocol` ([`mac_app.rs`][macapp]), and its run loop must be drained by hand.

**Ending and failing:**

| Situation | What happens |
|---|---|
| The app disconnects | The engine waits 15 s for it to come back, then exits |
| No tabs are open | The engine exits after 300 s |
| No `Ready` after connecting | Reported as hung after 30 s |
| A request gets no answer | Reported as hung after 5 s; a late answer recovers it |
| The engine crashes | One automatic restart; if that one fails too, a 60 s wait before another |

The engine runs in its own process group, so the app can kill Chromium's whole process tree. Several
windows share one engine through a multiplexer in the client, because the engine only accepts one
connection at a time ([`transport/mux`][mux]).

## 3. Protocol

One JSON object per line, over a private Unix socket (also on Windows). Types are in
[`protocol/`][protocol]; the engine keeps its own copy in `src/wire/` so that it does not depend on
Rune. These are the messages that artifacts would need:

| App to engine (`HostMsg`) | Engine to app (`EngineMsg`) |
|---|---|
| `Hello`, `Shutdown` | `Ready` |
| `OpenTab`, `CloseTab`, `Reload` | `TabUpdate`, `TabClosed`, `Refused` |
| `Resize`, `SetFrameRate`, `SetVisibleTabs` | `SharedFrame`, `DmabufPool`, `DmabufFrame`, `CpuFrame` |
| `MouseMove`, `MouseButton`, `Wheel`, `Key`, `Ime` | `ImeCursor` |
| `CopySelection`, `PasteText`, `EditCmd` | `CopiedText` |
| `FreezeTab`, `HibernateTab`, `FrameRead` | |
| `PreviewResponseHead`, `…Chunk`, `…End` | `PreviewFetch`, `PreviewCredit`, `PreviewDenied` |

The rest covers navigation, cookies, permissions, extensions, downloads, find and agent tools.

On macOS, GPU frames do not use the socket. They arrive through a separate Mach port.

## 4. Frames

CEF calls `on_accelerated_paint` with a GPU texture that is only valid during the call
([`handlers/render.rs`][render]). Each system passes it on differently:

| System | How the frame crosses | Copy | When a buffer can be reused |
|---|---|---|---|
| macOS | The `IOSurface` as a Mach port ([`mach_tx.rs`][machtx], [`mach_pipe.rs`][machpipe]) | None | CEF manages it |
| Windows | Named D3D11 textures, 4 per tab ([`d3d_frames.rs`][d3d]) | One, on the GPU | The app signals a shared fence |
| Linux | A few dmabufs per tab, sent once over the socket ([`dmabuf_frames`][dmabuf]) | One, on the GPU | The app sends `FrameRead` |
| No GPU | Shared memory with only the changed areas, or base64 in JSON as a last resort ([`cpu_transport`][cpu]) | On the CPU | The app confirms each frame |

On macOS, the path is:

1. The app registers a Mach service and sends its name in `Hello`.
2. The engine turns the `IOSurface` into a port with `IOSurfaceCreateMachPort` and sends it with the
   tab, frame number and size.
3. A thread of the app gets the surface back, wraps it with
   `native_surface::macos::PixelBuffer::from_iosurface` and pushes it into the tab's `NativeSurface`.
4. Rune paints the newest frame with `El::native_surface`.

**Frame rate.** It follows the display, between 60 and 240 per second. Software mode is limited to 60
and hidden tabs drop to 1 ([`input_fps.rs`][fps]).

**Things that are easy to miss:**

- `<select>` lists and date pickers are painted separately from the page. The engine has to combine
  both images ([`mac_popup.rs`][macpopup]).
- If the first GPU frame of a visible tab does not arrive in 3 s, the engine switches to software
  once ([`engine/software_mode.rs`][software]).
- Chromium ignores size changes while a tab is hidden. They are kept and applied when it is shown.
- On Linux, X11 is preferred even under Wayland, because it is the only mode that provides dmabufs.

## 5. Input

The Rune element forwards events in page coordinates ([`surface.rs`][surface]):

- **Mouse and wheel.** Consecutive moves and scrolls are merged before being sent. Moves are not
  merged during a drag.
- **Size.** Sent on layout. In quiet layouts it waits 32 ms for the size to settle.
- **Keyboard.** The app keeps its own shortcuts, such as changing tab and zoom, and sends the rest
  ([`keys.rs`][keys]).
- **Accents and Asian languages.** The page reports where its caret is (`ImeCursor`), so the system
  places its window there. Text goes back as `Ime { preedit, commit }`.
- **Cursor.** It arrives in `TabUpdate` and is applied without rebuilding the view.
- **Clipboard.** Copy and paste go through the app.

## 6. Life of a tab

| State | When | Effect |
|---|---|---|
| Active | Visible, or used by an agent | Display frame rate |
| Hidden | Not visible | 1 frame per second; its last image is dropped after 60 s |
| Frozen | 2 min hidden | The page stops running, through Chromium's page lifecycle |
| Hibernated | 15 min hidden | The page is closed; only its address and title remain |
| Waking | Shown again | It loads again from the start |

Pages that play sound, load, download, wait for an answer or have the camera on are not put to sleep
([`residency.rs` in the client][residency], [in the interface][residencyui]).

A hibernated page loses what it had in memory. An artifact would lose what was typed in it.

## 7. Artifacts and isolation

### From the tool to the screen

The agent calls `artifact_create` with a title and either a map of files or a folder
([`artifact.ts`][tool]). It can also read, update and delete artifacts. The feature is behind the
`artifacts` flag. Files of local artifacts are kept in `<data>/artifacts/<id>`, and an update replaces
the folder through a temporary copy. Other providers publish them to Cloudflare, S3 or Vercel.

```mermaid
sequenceDiagram
    participant U as User
    participant A as App
    participant E as Engine
    participant S as opencode server
    U->>A: Opens artifact://id/
    A->>E: OpenTab with PreviewSpec::Artifact
    E->>E: New context and random origin oc-preview://uuid
    E->>E: Applies and checks the restrictions
    E->>A: PreviewFetch index.html
    A->>S: GET /api/experimental/artifacts/id/view/index.html
    S-->>A: File
    A-->>E: PreviewResponseHead, Chunk, End
    E-->>A: Painted frames
```

The engine never reads an artifact from disk or from the server. It asks the app for each file, and the
app uses its own connection. This is why artifacts of a remote server work the same as local ones
([`features/browser/src/preview.rs`][preview]).

### Layers of isolation

1. **A separate context.** Each artifact has its own `CefRequestContext`, without the browser's
   cookies or sessions. If it cannot be created, the tab does not open
   ([`context/mod.rs`][context]).
2. **A random origin.** `oc-preview://<uuid>` only exists in that context. `artifact://` is just the
   address shown to the user ([`preview/scheme.rs`][scheme]).
3. **Closed until checked.** Everything except `about:blank` is blocked until the context's settings
   have been written and read back.
4. **A request filter.** Pages, workers, beacons and WebSockets can only reach their own origin.
   Redirects outside it are cancelled ([`preview/context.rs`][prevctx]).
5. **A strict CSP.** Scripts and styles may be inline, but everything has to come from the artifact
   itself: no CDN, no external API, no forms. Downloads are blocked too
   ([`browser-policy/src/preview.rs`][policypreview]).
6. **Fixed limits.** 512 MiB per response, 16 requests at a time per tab and 64 in total. Data is sent
   as the page consumes it, starting with 1 MiB.
7. **Revocation.** Closing the tab cancels its permission and its pending requests.
8. **Chromium's own sandbox**, on every system. On Linux it is turned off only when the system
   supports none.

The full policy for artifacts:

```text
sandbox allow-scripts allow-same-origin; default-src 'self'; script-src 'self' 'unsafe-inline';
style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:;
media-src 'self' data: blob:; connect-src 'self'; object-src 'none'; base-uri 'none';
form-action 'none'; frame-ancestors 'self'
```

`allow-same-origin` is acceptable here because the origin is unique to that artifact.

The responses also carry a `Connection-Allowlist` header, but the engine turns that Chromium feature
off because it crashed their CEF 156 build. It should not be counted as protection. WebRTC is limited
with the `disable_non_proxied_udp` setting instead.

### Startup switches

The engine removes dangerous switches it may have inherited, such as `no-sandbox`,
`disable-web-security` or `remote-debugging-port`. It then turns off extensions (when there are none),
component updates, sync, Safe Browsing downloads and other Google services
([`cef_runtime.rs`][cefrt]).

## 8. Installing and updating

The engine is downloaded in two parts, so most updates are small:

| Part | Size | Changes when |
|---|---|---|
| CEF | 127 to 142 MB | The CEF version changes |
| Wrapper, opencode's own code | 1.8 to 3.4 MB | `ENGINE_REVISION` changes |

- The app only accepts the exact revision it was built for (76 at this commit).
- The download runs in the background, resumes if it is cut and waits on metered connections or
  battery.
- Nothing runs before it is verified: publisher signature on macOS and Windows, SHA-256 on Linux.
- On macOS both parts are joined with an APFS clone, which takes no extra space.
- Versions can be revoked from the update feed.

On macOS the bundle has the CEF framework, the main program and five helper apps: `Helper`, `(GPU)`,
`(Renderer)`, `(Plugin)` and `(Alerts)`. It needs permission for JIT and unsigned executable memory
([`entitlements.plist`][entitlements]). [`install-local.sh`][installlocal] builds and signs it for
development, and is the best starting point for a prototype.

With the stock CEF 158.0.7 our prototype needed two more helper apps, `(Aperitif)` for the GPU, network and
storage processes and `(Aperitif Renderer)` for the pages. Without them those processes do not start and
the log says "Sandbox setup failed" or error 1003.

CEF comes from their own builds, in [`anomalyco/cef-builds`](https://github.com/anomalyco/cef-builds),
because they include proprietary video codecs. The stock build does not have them.
[`docs/releasing.md`][releasing] describes the whole release.

## 9. What it costs

- **Memory.** Their guide limits the app to 200 MB active, but I found no figure for the engine.
- **Processes.** One for the browser, one for the GPU, one for the network and at least one per page
  origin. This is how Chromium works; it was not measured here.
- **Upkeep.** Many comments in the code explain fixes for a specific CEF version. Each CEF update has
  to be tested again on every system.

## 10. What Krad takes from it

This is the starting point for the engine. Nothing of it is built yet.

| Piece | For Krad's artifacts |
|---|---|
| Separate engine, outside the workspace | Copy the idea |
| Startup, message loop, `NSApplication` | Copy, nearly as is |
| Frames on macOS, `<select>` lists included | Copy first |
| Frames on Windows and Linux | Copy later, one system at a time |
| JSON protocol | Copy the format, with only the messages in section 3 |
| Protocol types | One shared crate, not two copies |
| Mouse, keyboard, accents, clipboard | Copy |
| Context, origin, filter, CSP | Copy whole; do not simplify |
| Files served by the app | Copy; the runtime provides them, so SSH and cloud sessions work |
| Tab states | Simplify: active, hidden, closed |
| Software frames | Only the simplest mode at first |
| Download in two parts, signature checks | Copy when it is released |
| Profile, cookies, history, extensions, passkeys, downloads, address bar, agent tools | Leave out |

**How it fits in Krad:**

- `krad-runtime` stores the artifacts and serves their files. The engine never touches them.
- The new client crate cannot use Rune, which is only allowed in `krad-rune`. It hands over the
  received surface and `krad-rune` turns it into a `NativeSurface`.
- The Rune revision pinned here already has what is needed: `El::native_surface`,
  `PixelBuffer::from_iosurface` and `El::ime_cursor`.
- Artifacts need no profile on disk, so there is nothing to protect in the system keychain.
- The CSP blocks CDNs. The tool given to agents has to say that every library must be included in the
  artifact.
- I found no automatic reload of an open artifact in opencode's browser code. Krad needs one for
  `update_artifact`.

**Suggested order:**

1. Engine on macOS that opens one local page and sends its frames.
2. Mouse, wheel, keyboard and size.
3. Isolation, with files served by the app, and tests that try to escape it.
4. Hiding, closing and restarting after a crash.
5. Measure memory, frame rate and opening time, and decide whether to go on.
6. Windows, Linux and distribution.

[repo]: https://github.com/anomalyco/opencode/tree/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop
[engine]: https://github.com/anomalyco/opencode/tree/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine
[client]: https://github.com/anomalyco/opencode/tree/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/crates/browser-pane
[feature]: https://github.com/anomalyco/opencode/tree/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/features/browser
[policy]: https://github.com/anomalyco/opencode/tree/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/crates/browser-policy
[proc]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/crates/browser-pane/src/transport/proc.rs#L84
[cefrt]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/src/cef_runtime.rs#L115
[lib]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/src/lib.rs#L692
[macapp]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/src/mac_app.rs
[mux]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/crates/browser-pane/src/transport/mux/mod.rs
[protocol]: https://github.com/anomalyco/opencode/tree/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/crates/browser-pane/src/protocol
[render]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/src/handlers/render.rs#L431
[machtx]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/src/mach_tx.rs
[machpipe]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/crates/browser-pane/src/mach_pipe.rs#L330
[d3d]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/src/d3d_frames.rs
[dmabuf]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/src/dmabuf_frames/mod.rs
[cpu]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/src/cpu_transport/mod.rs
[fps]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/src/input_fps.rs
[macpopup]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/src/mac_popup.rs
[software]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/src/engine/software_mode.rs
[surface]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/crates/browser-pane/src/surface.rs
[keys]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/crates/browser-pane/src/keys.rs
[residency]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/crates/browser-pane/src/residency.rs#L92
[residencyui]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/features/browser/src/residency.rs
[tool]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/core/src/tool/plugin/artifact.ts
[preview]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/features/browser/src/preview.rs#L178
[context]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/src/context/mod.rs
[scheme]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/src/preview/scheme.rs
[prevctx]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/src/preview/context.rs
[policypreview]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/crates/browser-policy/src/preview.rs#L30
[entitlements]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/entitlements.plist
[installlocal]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/apps/browser-engine/scripts/install-local.sh
[releasing]: https://github.com/anomalyco/opencode/blob/67c9ff8ba7b86cf85e4a659f5c1cabd9883c2064/packages/desktop/docs/releasing.md
