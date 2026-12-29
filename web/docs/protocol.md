# Protocol

The runtime speaks `krad-protocol` (ADR-0052 in `../../docs/adr/`). Its Rust source is
`../../crates/krad-protocol/src/`; its TypeScript shape is `../src/protocol/`. A browser reaches it
through web access (ADR-0056, `../../crates/krad-web-listener`).

## Transport

- One WebSocket per runtime at `/runtime`, same origin as the page. Each WebSocket message is one
  frame: a kind byte then its body. Kind `1` is a JSON `Message`; kind `2` is terminal output: an
  8-byte big-endian terminal id, then raw PTY bytes. `src/runtime/frames.ts` does both.
- The socket only opens from the page's own origin; the pairing token rides in an `HttpOnly` cookie
  and the server puts it into the `hello`. Script never sees the token.
- Paths come as the runtime's platform writes them: a runtime on Windows sends `C:\work\src`, while
  git's own paths always use `/`. Take names, parents and joins from `src/state/paths.ts`, never from
  splitting on `/`.

## Session

1. Send `hello` (`protocol: 1`, `revision: PROTOCOL_REVISION`, `build`). The answer is `welcome`
   (with `revision`, `min_revision`, `run`, `permissions` and `first_request`) or `refused` (not
   paired, or `unsupported`: another major version or a client revision below `min_revision`). A
   `welcome` of another major version, or whose `min_revision` is above `PROTOCOL_REVISION`, and an
   `unsupported` refusal stop the client as `incompatible`, never on the pairing screen. A missing
   `revision` reads as 0; check it before using a newer command or field.
2. Number requests from `welcome.first_request`, incrementing; the runtime refuses ids outside the
   connection's range.
3. Send `subscribe`. The first `feed` is a full snapshot (`feed: "snapshot"`), then events
   (`feed: "event"`), each with a rising `seq`.
4. After a reconnect, if `welcome.run` equals the previous run, send `subscribe { since: lastSeq }`
   to receive only the missed events (or a fresh snapshot when too many were missed). A different
   `run` means the runtime restarted: subscribe from scratch. `RuntimeClient` does all of this.

## Permissions

`read` (follow, snapshot, watch terminals), `answer` (asks, questions, plans), `drive` (everything
that changes state, uploads), `admin` (settings, runners, pairing codes). `welcome.permissions` says
what this browser holds; hide or disable what it lacks rather than letting the runtime refuse.

## Commands

A `command` names an `area` and usually a `verb` (see `Command.ts` and each `*Command.ts`). The
runtime replies at once with `reply`: `{ outcome: "accepted" }` or
`{ outcome: "refused", code, message }`. What the command did arrives later as events everyone sees.

Some commands produce a result for the caller only: `file`, `repo`, `language`, and several `chat`
reads. Their result arrives as an `answered` event carrying the request id. Use
`client.ask(command)`, which resolves with that `Answer` (or rejects with `RuntimeError(code)`).

Areas worth knowing first:

| Area | What it covers |
| --- | --- |
| `environments`, `session`, `group`, `node` | the sidebar: environments, groups, sessions, their tabs (nodes) |
| `chat` | chat pages, sending, queueing, models, effort, asks, questions, plans, images |
| `terminal` | open, write, resize, scroll, close, `watch` for output bytes |
| `git`, `changes`, `repo` | status, staging, commits, branches, diffs, history, session changes |
| `review`, `code_host` | GitHub and GitLab review, sign-in |
| `file` | read, write, list, search, replace, notes vault, `put` (bytes), `watch` (file tree) |
| `editor`, `language` | runtime buffers and their language server (see `editor-sync.md`) |
| `kraddie`, `variant`, `cloud`, `runner` | Kraddies and automations, variants, cloud sessions and runners |
| `settings`, `attention`, `usage`, `models`, `health` | the rest of the shell |

## Events and the snapshot

`Snapshot.ts` lists everything the first feed carries; `EventKind.ts` lists every event. A reducer
applies events to the snapshot by `type`. Unknown event types and unknown enum values must be
ignored, never treated as errors: the protocol only grows by adding (`Unknown` variants exist on the
Rust side for this).

## Terminals

- Terminal output is raw bytes for a terminal emulator. `client.watchTerminal(agentRef, onBytes)`
  sends `terminal/watch`; the first bytes are a replay of up to 64 KiB, then live output. Terminal
  frames carry only the terminal id, so keep one watch per id.
- Feed the bytes to an emulator (ghostty-web first, xterm.js if it falls short), encode keys in the
  emulator and send them with `terminal/write` (`by: "user"`), report the grid with
  `terminal/resize` (`GridSize`: cols, rows, cell pixel size). Selection, search and scrollback stay
  in the browser. Discard the emulator's own replies to terminal queries: the runtime's emulator
  already answered them.

## Bus delegations

Agents call the agents bus; the runtime answers most requests itself and delegates the rest (open a
file, some Kraddie and extension requests) to one client. `client.onDelegated(listener)` makes this
browser that client and `client.respond(delegation, response)` answers. Only one client holds the
delegations at a time, and the desktop app takes them too, so offer it as an explicit toggle
("answer agent requests here") and answer every request it receives, with `Response` errors when the
browser cannot do what was asked.

## HTTP paths

`src/runtime/http.ts` wraps them:

| Path | Use |
| --- | --- |
| `POST /pairing` | redeem a pairing code into the cookie (`redeemPairingCode`) |
| `DELETE /pairing` | forget this browser's cookie (`forgetPairing`) |
| `POST /upload?environment=&dir=&name=` | raw file body into a folder, needs `drive` (`upload`); for attachments, then pass the returned path |
| `GET /theme.css` | the `--krad-*` properties for the runtime's theme and tuning |
| `GET /themes` | the active theme's id and the user's own themes as JSON, needs `read`; no wrapper in `http.ts`, native clients use it |

### Theme catalog

`GET /themes` answers `{"version":1,"active":"my-theme","themes":[…]}` as `application/json`, read
again on every request:

- `themes` holds only the user's own themes, each in the desktop's theme format (the one of
  `assets/themes/`), sorted by name. The shipped themes are not in it. A file that does
  not read as a theme is left out, unknown fields are dropped, and so is a theme whose id is already
  taken by a shipped one or by an earlier one, because the desktop never paints with it.
- `active` is the id the runtime's settings resolve to, of a shipped theme or of one in `themes`. A
  selected theme that no longer exists resolves to `krad-light` or `krad-dark`, as in `/theme.css`.
  It is `null` when the appearance follows the system and the light and dark themes differ: the
  runtime does not know the system's appearance. Theme tuning and per-environment themes are not
  part of it.
- The request needs the pairing cookie, a pairing with `read` and an `Origin` equal to the page's
  own, which a native client sends itself. Anything else is a `403` with `{"error"}`; a stopped
  runtime is a `503`.
- The catalog is whole or refused. At most 256 `.json` files are read, of 64 KiB each and 1 MiB
  together, counting the ones that turn out not to be themes. Past any of them the answer is a `500`
  with `{"error":"the themes are over the size limit"}`; a folder or a file that cannot be read, or a
  file that changes size while it is read, is a `500` with `{"error":"the themes could not be read"}`.
  The error names no file or path. On any of these keep the last valid catalog.
- A computer without a themes folder has no themes of its own: a `200` with `"themes":[]`, which
  does replace the last catalog.
- An older computer has no such path and answers its web page (`200` with `text/html`) or a `404`:
  treat any answer that is not JSON of a known `version` as no catalog.

## Gotchas

- 64-bit ids are plain `number`s in JSON; they stay below 2^53.
- A `TextEdit` in `editor` uses flat UTF-16 offsets; `language` positions use `{ line, character }`
  in UTF-16. JavaScript strings are UTF-16, so CodeMirror positions map directly.
- `Option` fields are optional properties that may also be `null`.
- A WebSocket message is capped at 8 MiB: send files through `/upload`, never as JSON bytes.

## Cloud runners through this computer

The browser only ever talks to this computer's runtime. To follow a cloud runner, the client wraps
messages as `{"type":"via_runner","runner":N,"message":…}`; the runtime opens the line to that runner
and answers with the same wrapper, and the runner's terminal bytes arrive as frame kind 3
(`u64 runner`, `u64 terminal`, bytes). `client.relay(runner)` hides all of this: it returns a
`RuntimeClient` that behaves like a direct one, reconnects with its parent and gets the runner's own
snapshot. Permissions are the intersection of the browser's pairing and the runner's. Only
`hello`, `subscribe`, `ask_snapshot` and commands are relayed.

## Notifications

`GET /push` gives the runtime's VAPID public key, `POST /push` keeps a browser's push subscription
(only Apple, Google, Mozilla and Microsoft push services are accepted) and `DELETE /push` with
`{"endpoint"}` forgets it; all need a paired browser. The runtime sends a notification when a chat
goes from working to waiting or done, with `{title, body, tag, url}`, `url` being a `#s=` address.
