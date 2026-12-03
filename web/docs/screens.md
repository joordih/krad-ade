# Screens

Every desktop screen to replicate, in build order: the first ones make the web usable remotely, the
later ones complete the replica. Source folders are under
`../../crates/krad-ui/src/environment_shell/` unless written otherwise. Tick a box only when the
screen passes step 4 of the loop in `../AGENTS.md`. `[~]` marks a screen that exists in a first
version: finish what its line says is missing.

## 1. Shell

- [~] **Pairing and connection.** Pair with a code, show connection state (connecting, waiting to
  retry, refused, open), forget this browser. Done: the pairing screen with its connection pill
  (connecting, retrying with its countdown, refused, disconnected), a normalized code field that
  auto-pairs from `#pair=` once, inline pairing errors, and the unreleased code hint
  (`src/ui/pairing/Pairing.tsx`, `src/ui/pairing/pairingState.ts`, `src/ui/App.tsx`); forget this
  browser in the sidebar's small "This browser" menu (`forgetPairing`). Missing: the desktop's
  pairing screen states and wording beyond the pill, and a pass against a live runtime.
  Desktop counterpart: Settings → Cloud runners pairing. `src/runtime/http.ts`, `client.onStatus`.
- [~] **Window frame, backdrop, top bar.** `../window_frame.rs`, `backdrop.rs`, `top_bar.rs`,
  `../theme.rs` (backdrop gradient, surface levels, shadows: `--krad-shadow-*`). Done: the backdrop
  gradient with its veil, and a top bar with the current session's context, the connection pill, an
  attention jump button when something waits, and a sidebar collapse toggle on wide screens
  (`src/ui/shell/Backdrop.tsx`, `src/ui/shell/TopBar.tsx`, `src/styles/chrome.css`). Missing: window
  material and tint, backdrop images, the desktop's titlebar buttons, and a pass against a live
  runtime.
- [~] **Sidebar.** Environments, groups, sessions, agent status dots, attention badges. `sidebar/`,
  `sessions_view.rs`, `attention/`. Areas: `environments`, `session`, `group`, `attention`. Done:
  environment switch, groups with branch, sessions with state, cloud sessions merged in
  (`src/ui/sidebar/`), new session in a group (with its first chat), rename and close a session,
  mute a session, attention badges, a jump button that walks the waiting queue, the attention inbox
  with its history filter, dismiss and clear history across local and cloud runtimes, session icons
  and colours with an appearance popover, compact sidebar density from runtime settings, Kraddie
  sessions under their Kraddie, session menus by right click, long press or the phone's "..." button
  (`src/ui/sidebar/AttentionInbox.tsx`, `SessionLookPopover.tsx`, `src/state/attention.ts`).
  Missing: a pass against a live runtime and the desktop side by side.
- [~] **Panes and tabs.** Session panes, tab strip, splitting, focus, drag to reorder. `session_pane/`,
  `layout.rs`, `surface.rs`, `crates/krad-domain/src/persisted_layout/` (from the repo root) for its types. Tabs are runtime state (`node` area); pane
  arrangement is per browser (keep it in `localStorage`). Done: the tab strip with focus, a new chat
  (harness-agnostic: its model picks the harness), a new terminal with a chosen harness, close and rename a tab,
  tab menus by right click, long press or the phone's "..." button, horizontal and vertical splits
  with pane focus and close, drag to reorder tabs inside a pane or onto another pane's strip, menu
  reordering for touch, draggable divider ratios, and the per-browser pane arrangement
  (`src/state/panes.ts`, `src/ui/session/PaneSplit.tsx`, `usePanes.ts`).
  Missing: a pass against a live runtime and the desktop side by side.
- [~] **Command palette.** `palette/`, `../components`, key bindings in `../keymap.rs`. Done: the
  palette with fuzzy search across commands, sessions and open tabs, sectioned results with their
  shortcut hints, arrow/Enter/Escape navigation, and the global key map (⌘K/Ctrl+K, quick open, new
  session, next attention, toggle panel, toggle sidebar)
  (`src/state/keymap.ts`, `src/state/palette.ts`, `src/ui/palette/`, `src/styles/palette.css`).
  Missing: the desktop's remaining bindings and its live-runtime check.
- [~] **Toasts and dialogs.** `toasts/`, `dialog_parts/`, `name_dialogs/`, `context_menu/`. Done:
  the four toast levels with the runtime's lifetime, a pause while pointed at, a close button, dedup
  and a cap of five, runtime problems and failed commands as errors, and Promise-based confirmation
  and prompt dialogs (Escape cancels, Enter confirms, backdrop click cancels, destructive tone) that
  replaced every `window.confirm` (`src/state/toasts.ts`, `src/state/dialogs.ts`,
  `src/ui/toasts/ToastStack.tsx`, `src/ui/dialogs/`). Missing: the desktop's free toast placement
  with snapping, its context menu, and a pass against a live runtime.

## 2. Chat and terminal

- [~] **Chat transcript.** Messages, tool calls, diffs, thinking, images, bookmarks, checkpoints,
  earlier pages. `surface/` (largest folder), `chat/`, `chat_search/`. Area: `chat`. Done: messages,
  markdown, thinking, tool rows, earlier pages, follow scroll, opening or resuming a chat that the
  runtime has not started yet from its tab, tool output and inline file edit diffs (tap a tool call
  to open them, failed calls open themselves), and image mentions on user messages with thumbnails
  that open full size (`src/ui/chat/`). Missing: checklists, bookmarks, checkpoints and rewind,
  search.
- [~] **Composer.** Text, mentions, attachments (`/upload` then the path), queueing, interrupt, model,
  effort, permission mode, slash commands. `surface/composer*`, `surface/mentions*`, `model_picker/`.
  Done: the desktop's classic composer (`src/ui/chat/composer/`): field with send/stop, permission
  mode, run-on chooser, model menu (harness rail with every harness found here while the chat is
  fresh, so picking another harness's model moves the chat to it as the desktop does: close, node
  harness, open, set model; search, sections, badges, favorites and default marks for admins), effort with its meter, context ring, `@` file mentions and `/` skills from the
  chat's commands, attachments uploaded into the group folder, queued list with cancel; popovers on
  wide screens, bottom sheets on phones. ACP chats get the agent's own mode picker, its remaining
  config options as pills and its thought level on the effort meter (`src/ui/chat/composer/acp.ts`),
  and images attach from the picker or a paste with previews that can be removed. Missing: the
  effort slider popover (a list here), extended thinking, the Tray composer design.
- [~] **Asks, questions and plans.** `ask/`, `surface/answer*`, `surface/choice.rs`. Areas: `chat`,
  `bus` (`answer_ask`). Done: permission, questions, plan approval, ACP options, denying with a
  message and plan feedback (`src/ui/chat/AskCard.tsx`). Missing: the desktop's exact wording
  everywhere else.
- [x] **Workers.** `workers/`, `agent_bus/` (lead and members). Done: the composer's Orchestrator
  toggle that starts a lead, worker cards inline in the lead's transcript with live activity, state,
  tokens and spend, opening or reopening a worker in its own tab, stopping a worker and removing its
  worktree after the desktop's confirmations, the lead's stop prompt when it closes with workers
  running, and the delegation inbox and toggle for asks this browser answers
  (`src/state/workers.ts`, `src/state/delegations.ts`, `src/state/commands/workers.ts`,
  `src/ui/workers/`).
- [~] **Terminal.** Emulator fed by `watchTerminal`, keys and resize back, search, selection, links.
  `terminal_body*`, `terminal_actions.rs`, `live_terminal.rs`, `input.rs`. Area: `terminal`. Done:
  ghostty-web emulator fed by `watchTerminal`, keys and grid size back, the runtime emulator's own
  query replies discarded, theme from `--krad-ansi-0..15`, and an extra-keys row on phones (Esc,
  Tab, sticky Ctrl, arrows, Ctrl+C) (`src/ui/terminal/`). Missing: search, links and the desktop's
  terminal actions.

## 3. Git and review

- [~] **Changes tab and session changes.** `changes_tab/`, `session_changes/`, `git_actions/`.
  Areas: `git`, `changes`, `repo`. Done: the Changes section's toolbar (branch switcher with search
  and worktree opening, branch creation, session review, refresh, pull, push, fetch, pull-push,
  stage all, unstage all, stash, pop stash, tag creation, tag pushing and tag deletion), the commit
  box with its message, warning and split Commit / Commit & Push / Commit (Amend) actions, staged
  and unstaged lists in list or tree layout that collapse, collapse all, folder and file discard
  with the desktop's confirmations, per-file stage and unstage, context menus, and the HISTORY list
  with a multi-lane graph that reloads, shows author ages, branch/tag/remote labels, expands a
  commit into its files and opens each file's commit diff; every write is hidden or disabled
  without the `drive` permission. The side panel resizes on wide screens and keeps its width per
  browser. The session changes sheet reads a session's changes against its baseline, counts
  reviewed files, starts over from the current files, switches between side by side and one column,
  and accepts or reverts a whole file or one hunk, with the desktop's binary, submodule and rename
  notes (`src/ui/files/ChangesList.tsx`, `src/ui/files/ChangesDialogs.tsx`,
  `src/ui/session/SessionChangesSheet.tsx`, `src/state/changes.ts`, `src/state/history.ts`,
  `src/state/branches.ts`, `src/state/changeTree.ts`, `src/state/graph.ts`,
  `src/state/panelWidth.ts`, `src/state/commands/git.ts`, `src/state/commands/changes.ts`,
  `src/state/commands/repo.ts`). Missing: a pass against a live runtime (step 4); no known
  behaviour gaps.
- [~] **Diffs and history.** `review_view/`, `code_viewer/`; use `@pierre/diffs` styled with tokens
  and highlighted with the Shiki theme from `AGENTS.md`. Done: a file's working-tree diff and a
  commit's diff open as `(changes)` and `(shortsha)` file tabs with a side-by-side or single-column
  toggle, a working-tree gutter action that reverts one changed block after the desktop's
  confirmation (read, rebuild the file and replace it, warning when the file moved on), a
  fold-unchanged-lines toggle, line counts and the desktop's empty and failure states, using
  `@pierre/diffs` with the runtime Shiki theme and token-driven colours, scrolling on wide screens
  and wrapping on phones; the side panel's commit history opens the files of a commit and then
  their diffs (`src/ui/files/FileDiffView.tsx`, `src/ui/files/useCommitHistory.ts`,
  `src/state/diff.ts`, `src/state/revert.ts`, `src/ui/highlight/diffsTheme.ts`). Missing: the
  comment/review affordances (the review item is out of scope) and a pass against a live runtime
  (step 4).
- [x] **Code review (GitHub, GitLab).** `review_view/`, `cloud/` sign-in parts. Areas: `review`,
  `code_host`. Done: the Review screen from the top bar and palette (`src/ui/review/`): host probing
  and sign-in with device codes, the merge request list with filters, sort and search, the overview
  with description, commits, changed files and pipelines, per-file diffs with viewed marks and line
  comments, the thread with comments and review submission (approve or revoke), merging after the
  desktop's confirmation, fix-with-agent jobs, sign-out and host switching, and the review and login
  state in the reducer (`src/state/review.ts`, `src/state/commands/review.ts`).

## 4. Files and editor

- [~] **File tree.** `file_tree/`, live through `file/watch` (`folder_changed` events), file icons from
  `../../assets/file-icons`. Done: the session group's folder, expand and collapse with a lazy
  `file/list`, `file/watch` and `file/unwatch` for the root and every open folder, live
  `folder_changed` updates, recoloured file and folder icons, error and warning underlines from
  `diagnostics`, git change colours with their M/A/D/R/U/! letters and the dot on folders holding
  changes (from the group's `git_read`), the root folder row with its chevron and the reload and
  collapse-all pill, a click opening a preview tab and a double click a pinned one, in a side panel
  right of the session with the Explorer and Changes sections (Changes: staged and unstaged lists
  with line counts, the section kept per browser, the header's +/− totals), toggled by the strip's
  right panel button or Cmd+Alt+B (Ctrl+Alt+B off macOS), its open state kept per browser; a bottom
  sheet on phones, a resizable panel on wide screens, and the Changes toolbar, commit box,
  staging, discard, tree layout and commit history (`src/ui/files/FilesPanel.tsx`,
  `src/ui/files/ChangesList.tsx`, `src/state/files.ts`, `src/state/git.ts`,
  `src/state/panelWidth.ts`). Missing: drag and drop, upload, create, rename, move and delete,
  package-folder folding, the parent-folder menu and the search and new-entry header buttons.
- [~] **File viewer.** Read-only, Shiki-highlighted, with line numbers and the file's diagnostics.
  `code_viewer/`, `file_tab/` (look only). Area: `file` (`read`). Done: reading through `file/read`,
  line numbers, the language picked from the file name, grammars loaded lazily, a Shiki theme built
  at runtime from the 14 `--krad-syntax-*` properties (comments italic, headings bold, embedded code
  in the text colour), rebuilt when `/theme.css` reloads, per-line diagnostic markers and a problems
  list (`src/ui/files/FileViewer.tsx`, `src/ui/highlight/`). Files open as tabs in the session's
  strip, after its runtime tabs, with the desktop's preview semantics (a preview tab in italics is
  replaced by the next preview, a double click or opening it pinned keeps it, an open file is
  focused instead of opened twice, Pin Tab and Close Tab in its menu), and the selected tab fills
  the main area. These file tabs are kept per session in the browser (`src/state/fileTabs.ts`),
  not as runtime `File` nodes; a file the runtime already has open as a `File` node (opened on the
  desktop) is shown and focused through that node, and pinning it sends `node/pin_file`. Missing:
  editing is out by the owner's decision; no minimap, problem lens marks inside tokens, images or
  binaries.
- [x] **Problems.** `file_tab/problem_list.rs`, `activity/problems.rs` from `diagnostics` events. Done:
  the Problems section in the files panel with severity and all-files/current-file filters, error
  and warning counts on its tab, and a click opening the file at the diagnostic's line and scrolling
  to it (`src/state/problems.ts`, `src/ui/problems/`).
- [x] **Search and replace.** `side_panel/search*`. Area: `file` (`search`, `replace`). Done: the
  Search section in the files panel with query, case, whole-word and regex modes, include and
  exclude globs, results grouped by file with per-file replace and replace all after the desktop's
  confirmation, undo, and the truncated and empty states (`src/state/search.ts`,
  `src/state/commands/search.ts`, `src/ui/search/`).

## 5. Everything else

- [x] **Notifications.** Installable app (`public/manifest.webmanifest`, `public/sw.js`) and Web Push
  when an agent waits or finishes (`src/runtime/push.ts`, bell in the sidebar). The runtime sends
  them; on iPhone they need the app added to the home screen.

- [ ] **Notes.** `notes_view/` (vault tree, editor, graph, inspector). Area: `file` (vault verbs).
- [ ] **Kraddies and automations.** `kraddies/`, `automations/`, `kraddie_memory/`. Area: `kraddie`.
- [x] **Variants.** `variants/`. Area: `variant`. Done: the Variants comparison view from the top bar
  and palette (`src/ui/variants/`): run tabs, side-by-side variant columns with cheapest/fastest
  badges, live elapsed time, cost/tokens, test verdicts, diff summaries, open-terminal, retest and
  winner picking (keep worktree or apply to base), and the launch sheet for 2–4 variants
  (`src/state/variants.ts`, `src/state/commands/variants.ts`).
- [x] **Cloud sessions and runners.** `cloud/`. Areas: `cloud`, `runner`. Done: the Cloud view from
  the top bar and palette (`src/ui/cloud/`), runner cards with status, reconnect/remove, sign-ins,
  Claude OAuth token management, add-runner form, hosted sessions, group-head cloud session launch,
  send-to-cloud, push/open PR/bring home actions, and the uncommitted-changes patch sheet
  (`src/state/cloud.ts`, `src/state/cloudRunners.ts`, `src/state/cloudNews.ts`,
  `src/state/commands/cloud.ts`).
- [x] **Usage and harness health.** `usage_bar/`, `harness_health/`. Areas: `usage`, `health`.
  Done: the plan usage bar with per-harness meters, warning/limit tones, reset countdowns, tooltips
  and refresh (`src/ui/usage/`, `src/state/usage.ts`, `src/state/usageModel.ts`), and the Agent CLIs
  health view and first-run onboarding sheet with version/issue details, copyable install commands
  and re-checks (`src/ui/health/`, `src/state/health.ts`, `src/state/commands/usage.ts`,
  `src/state/commands/health.ts`).
- [x] **Archive.** `archive/`. Done: the group Archive sheet from the top bar, sidebar group header
  and command palette (`src/ui/archive/`), with live search, closed sessions and closed chats, chat
  counts and ages, reopen and delete-for-good actions gated by `drive` (`src/state/archive.ts`,
  `src/state/commands/archive.ts`).
- [ ] **Settings.** `settings_view/` (largest screen): appearance and theme tuning (reload
  `/theme.css` after saving), harnesses, models, MCP, ACP, webhooks, code hosts, runners, extensions,
  skills. Area: `settings` (needs `admin`).

Not reachable from a browser yet, because the runtime does not run them: extension programs and
their machine views, servers that need a toolchain handoff (Python, Java), and terminals the desktop
launches itself. Show them as unavailable with the desktop's wording.
