# Screens

Every desktop screen to replicate, in build order: the first ones make the web usable remotely, the
later ones complete the replica. Source folders are under
`../../crates/krad-ui/src/environment_shell/` unless written otherwise. Tick a box only when the
screen passes step 4 of the loop in `../AGENTS.md`. `[~]` marks a screen that exists in a first
version: finish what its line says is missing.

## 1. Shell

- [x] **Pairing and connection.** Pair with a code, show connection state (connecting, waiting to
  retry, refused, open), forget this browser. Done: the pairing screen with the desktop's hint
  (Settings → Krad Connect → Pair a browser), an 8-character normalized code field that
  auto-pairs from `#pair=` once, inline pairing errors, Pair / Pairing… / Try again, Clear and Forget
  this browser, and the connection pill with connecting, connected, reconnecting with its countdown,
  disconnected and refused states and their details, shown in the top bar only while not connected
  (`src/ui/pairing/Pairing.tsx`,
  `src/ui/pairing/pairingState.ts`, `src/ui/shell/TopBar.tsx`, `src/ui/App.tsx`); forget this browser
  in the "This browser" menu at the foot of the sidebar (`forgetPairing`), with a confirmation; and the pairing
  screen's access note listing what this browser may do, with a per-state connection note, and an
  unpaired state that says Not paired instead of claiming a connection. Verified against a live
  runtime at desktop (1440×900) and phone (390×844): the retry countdown, and the revoked, denied
  and unpaired states. Desktop counterpart: Settings → Krad Connect.
  `src/runtime/http.ts`, `client.onStatus`.
- [x] **Window frame, backdrop, top bar.** `crates/krad-rune/src/shell/header.rs`,
  `shell/content/views.rs`, `ui/theme/`. Done: a flat backdrop with the runtime's window material and
  tint, panels of radius 10 without shadows, and the 44px header on the backdrop: sidebar toggle, all
  sessions while the sidebar is hidden, search, the "Change view" menu (every view, with its shortcut,
  and the usage bar's switch), the tabs of a single-pane session, the workspace picker with its host,
  settings and the attention bell with its dot (`src/ui/shell/TopBar.tsx`, `ViewMenu.tsx`,
  `WorkspacePicker.tsx`, `workspaces.ts`, `Backdrop.tsx`, `windowMaterial.ts`, `src/styles/chrome.css`).
  The desktop's own glyphs are copied from its source into `src/ui/primitives/glyphs.ts`. The sidebar
  collapse is kept per browser (`src/state/shellPrefs.ts`), and so is a backdrop image chosen in the
  "This browser" menu (`src/state/backdropImage.ts`, `src/ui/shell/useBackdropImage.ts`). Out: the
  titlebar buttons and the ADE/Editor switch (there is no editor in the web). Not followed yet: the
  icon set chosen in the settings; the shell always draws Krad's own set.
- [x] **Sidebar.** `crates/krad-rune/src/shell/sidebar.rs`, `sidebar/`, `shell/content/`. Areas:
  `environments`, `session`, `group`, `attention`. Done: Home, search and new session, projects that
  fold (kept per browser) with their count and most urgent dot, sessions on tree lines with workers
  under their lead (`src/state/sessionTree.ts`), one dot per session (waiting, failed, unread), cloud
  sessions merged in, a resizable width, rename, close, mute and appearance of a session, compact
  density from the runtime settings, Kraddie sessions under their Kraddie, session menus by right
  click, long press or the phone's "..." button, and the "This browser" menu (notifications, agent
  requests, compact view, backdrop image, forget) (`src/ui/sidebar/`). The attention inbox docks
  beside the session on wide screens and is a sheet on the phone
  (`src/ui/sidebar/AttentionInbox.tsx`, `src/state/attention.ts`).
- [x] **Panes and tabs.** The session header (project badge, title, "..." menu, side panel toggle;
  `src/ui/session/SessionHeader.tsx`), session panes, tab strip (in the top bar while a wide session has
  one pane, above each pane otherwise), splitting, focus, drag to reorder. `session_pane/`,
  `layout.rs`, `surface.rs`, `crates/krad-domain/src/layout/persisted_layout/` (from the repo root) for its types. Tabs are runtime state (`node` area); pane
  arrangement is per browser (keep it in `localStorage`). Done: the tab strip with focus, a new chat
  (harness-agnostic: its model picks the harness), a new terminal with a chosen harness, close and rename a tab,
  tab menus by right click, long press or the phone's "..." button, horizontal and vertical splits
  with pane focus and close, drag to reorder tabs inside a pane or onto another pane's strip, menu
  reordering for touch, draggable divider ratios, and the per-browser pane arrangement
  (`src/state/panes.ts`, `src/ui/session/PaneSplit.tsx`, `usePanes.ts`).
  Verified against a live runtime at desktop and phone. The desktop side-by-side check is still to
  do.
- [x] **Command palette.** `palette/`, `../components`, key bindings in `../keymap.rs`. Done: the
  palette with fuzzy search across twelve commands, sessions in every environment and the open tabs
  of the selected session, sectioned results with their shortcut hints and icons, arrow/Enter/Escape
  navigation with a scroll-into-view active row, and the global key map (⌘K or ⌘⇧P palette, ⇧⌘O quick
  open, ⌘T new session, ⌘⇧J next attention, ⌥⌘B files panel, ⌃⌘S sidebar, ⌘, settings, and the
  Ctrl+Alt chords for Notes, Kraddies, Review, Cloud, Variants and Archive, plus Alt+1…9 tab slots)
  (`src/state/keymap.ts`, `src/state/palette.ts`, `src/ui/palette/`, `src/ui/shell/useGlobalShortcuts.ts`,
  `src/styles/palette.css`); the desktop's remaining bindings (⌘⇧I attention inbox, ⇧⌘F find in files,
  ⌃⌘B toggle activity, ⌘\\ split pane, ⌘N new chat, ⌘+ / ⌘− / ⌘0 text zoom, and ⌘[ / ⌘] back and
  forward history), all exposed in the palette; a filesystem quick open (⇧⌘O) that indexes the
  group's folder through `file/index` and opens the picked file as a preview tab (⌘/Alt+Enter pins
  it), section scoping with `>` commands, `@` sessions and `?` files, and recent items kept per
  browser. Verified against a live runtime at desktop and phone.
- [x] **Toasts and dialogs.** `toasts/`, `dialog_parts/`, `name_dialogs/`, `context_menu/`. Done:
  the four toast levels with the runtime's lifetime, a pause while pointed at or focused, a close
  button, an action button, dedup and a cap of five, runtime problems and failed commands as errors,
  and Promise-based confirmation and prompt dialogs (Escape cancels, Enter confirms, backdrop click
  cancels, destructive tone) that replaced every `window.confirm` (`src/state/toasts.ts`,
  `src/state/dialogs.ts`, `src/ui/toasts/ToastStack.tsx`, `src/ui/dialogs/`). Free placement is
  implemented too: drag by the grip, snapping to the edges and midlines, ⌥/Alt to drop freely, Done
  and Reset, kept per browser and falling back to the runtime's placement
  (`src/state/toastPlacement.ts`). The desktop's toast context menu is built too: right click or the
  phone's "..." button offers Copy message, Dismiss, Dismiss all, Move notifications and Reset
  placement (`src/state/toasts.ts`, `src/ui/toasts/ToastMenu.tsx`). Verified against a live runtime
  at desktop and phone.

## 2. Chat and terminal

- [x] **Chat transcript.** Messages, tool calls, diffs, thinking, images, bookmarks, checkpoints,
  earlier pages. `surface/` (largest folder), `chat/`, `chat_search/`. Area: `chat`. Done: messages,
  markdown, thinking, tool rows and grouped calls, checklists with their done count and Show all,
  earlier pages, follow scroll, opening or resuming a chat that the runtime has not started yet from
  its tab, tool output and inline file edit diffs (tap a tool call to open them, failed calls open
  themselves), image mentions on user messages with thumbnails that open full size, message bookmarks
  kept per browser with a jump menu, transcript search with snippets and older/newer matches that
  reads messages and their tool calls' names, summaries, output and failures, and
  rewind from a user message with the conversation-only or conversation-and-files choice after the
  desktop's confirmation (`src/ui/chat/`, `src/ui/chat/transcript/`, `src/state/chatBookmarks.ts`).
  Verified against a live runtime with a signed-in harness, including the live assistant streaming
  pass; send, render and error paths pass.
- [x] **Composer.** Text, mentions, attachments (`/upload` then the path), queueing, interrupt, model,
  effort, permission mode, slash commands. `surface/composer*`, `surface/mentions*`, `model_picker/`.
  Done: the desktop's classic composer (`src/ui/chat/composer/`): field with send/stop, permission
  mode, run-on chooser, model menu (harness rail with every harness found here while the chat is
  fresh, so picking another harness's model moves the chat to it as the desktop does: close, node
  harness, open, set model; search, sections, badges, favorites and default marks for admins), the
  effort slider popover with its meter, an extended-thinking toggle, context ring, `@` file mentions
  and `/` skills from the chat's commands, attachments uploaded into the group folder, queued list
  with cancel; popovers on wide screens, bottom sheets on phones. ACP chats get the agent's own mode
  picker, its remaining config options as pills and its thought level on the effort meter
  (`src/ui/chat/composer/acp.ts`), and images attach from the picker or a paste with previews that can
  be removed. The beta Tray composer from Settings → Beta is built too (`Composer.tsx`). Verified
  against a live runtime at desktop and phone.
- [x] **Asks, questions and plans.** `ask/`, `surface/answer*`, `surface/choice.rs`. Areas: `chat`,
  `bus` (`answer_ask`). Done: permission, questions, plan approval, ACP options, denying with a
  message and plan feedback (`src/ui/chat/ask/AskCard.tsx`), with the desktop's wording: a question
  per tool kind, the ACP option order, the note hint, denied text, Other labels and the reason,
  answer, feedback and plan placeholders (`src/ui/chat/ask/askWording.ts`). Verified against a live
  runtime with a signed-in harness, including the live ask pass.
- [x] **Workers.** `workers/`, `agent_bus/` (lead and members). Done: the composer's Subagents
  button with the panel it opens (a sheet on phones): running and finished subagents with their
  harness, model, state, time and last line, each opening its conversation to read, answer, steer or
  stop it (`src/ui/workers/subagents.ts`, `src/state/turns.ts`). A chat becomes a lead by calling
  `agent_spawn`; nothing in the web makes one by hand. Also worker cards inline in the lead's transcript with live activity, state,
  tokens and spend, opening or reopening a worker in its own tab, stopping a worker and removing its
  worktree after the desktop's confirmations, the lead's stop prompt when it closes with workers
  running, and the delegation inbox and toggle for asks this browser answers
  (`src/state/workers.ts`, `src/state/delegations.ts`, `src/state/commands/workers.ts`,
  `src/ui/workers/`).
- [x] **Terminal.** Emulator fed by `watchTerminal`, keys and resize back, search, selection, links.
  `terminal_body*`, `terminal_actions.rs`, `live_terminal.rs`, `input.rs`. Area: `terminal`. Done:
  ghostty-web emulator fed by `watchTerminal`, keys and grid size back, the runtime emulator's own
  query replies discarded, theme from `--krad-ansi-0..15`, 20k scrollback, refit on resize and on
  reconnect; search with ⌘F, match case, regex and older/newer matches, with every match highlighted
  in the buffer and the active one marked; file links (`path:line[:col]`) that
  open a pinned tab at their line and http(s) links that open in a new tab; copy selection and paste
  from the toolbar; clear, scroll to bottom, zoom and interrupt; a context menu with copy, paste,
  search, select all, clear and scroll to bottom; a client-side copy mode from the context menu with its
  cursor, anchor, movement keys, copy and exit; and an extra-keys row on phones (Esc,
  Tab, sticky Ctrl, arrows, Ctrl+C) (`src/ui/terminal/`). Verified against a live runtime at desktop
  and phone.

## 3. Git and review

- [x] **Changes tab and session changes.** `changes_tab/`, `session_changes/`, `git_actions/`.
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
  `src/state/commands/repo.ts`). Verified against a live runtime at desktop and phone; no known
  behaviour gaps.
- [x] **Diffs and history.** `review_view/`, `code_viewer/`; use `@pierre/diffs` styled with tokens
  and highlighted with the Shiki theme from `AGENTS.md`. Done: a file's working-tree diff and a
  commit's diff open as `(changes)` and `(shortsha)` file tabs with a side-by-side or single-column
  toggle, a working-tree gutter action that reverts one changed block after the desktop's
  confirmation (read, rebuild the file and replace it, warning when the file moved on), a
  fold-unchanged-lines toggle, line counts and the desktop's empty and failure states, using
  `@pierre/diffs` with the runtime Shiki theme and token-driven colours, scrolling on wide screens
  and wrapping on phones; the side panel's commit history opens the files of a commit and then
  their diffs (`src/ui/files/FileDiffView.tsx`, `src/ui/files/useCommitHistory.ts`,
  `src/state/diff.ts`, `src/state/revert.ts`, `src/ui/highlight/diffsTheme.ts`). Review comments
  live in the Code review screen. Verified against a live runtime at desktop and phone.
- [x] **Code review (GitHub, GitLab).** `review_view/`, `cloud/` sign-in parts. Areas: `review`,
  `code_host`. Done: the Review screen from the top bar and palette (`src/ui/review/`): host probing
  and sign-in with device codes, the merge request list with filters, sort and search, the overview
  with description, commits, changed files and pipelines, per-file diffs with viewed marks and line
  comments, the thread with comments and review submission (approve or revoke), merging after the
  desktop's confirmation, fix-with-agent jobs, sign-out and host switching, and the review and login
  state in the reducer (`src/state/review.ts`, `src/state/commands/review.ts`).

## 4. Files and editor

- [x] **File tree.** `file_tree/`, live through `file/watch` (`folder_changed` events), file icons from
  `../../assets/file-icons`. Done: the session group's folder, expand and collapse with a lazy
  `file/list`, `file/watch` and `file/unwatch` for the root and every open folder, live
  `folder_changed` updates, recoloured file and folder icons, error and warning underlines from
  `diagnostics`, git change colours with their M/A/D/R/U/! letters and the dot on folders holding
  changes (from the group's `git_read`), the root folder row with its chevron and the reload and
  collapse-all pill, a click opening a preview tab and a double click a pinned one, in a side panel
  right of the session with the Explorer, Changes, Search and Problems sections and their count
  badges (Changes: staged and unstaged lists with line counts, the section kept per browser, the
  header's +/− totals), toggled by the strip's right panel button or Cmd+Alt+B (Ctrl+Alt+B off macOS),
  its open state kept per browser; a bottom sheet on phones, a resizable panel on wide screens, and
  the Changes toolbar, commit box, staging, discard, tree layout and commit history
  (`src/ui/files/FilesPanel.tsx`, `src/ui/files/ChangesList.tsx`, `src/state/files.ts`,
  `src/state/git.ts`, `src/state/panelWidth.ts`). The tree's header has a parent-folder menu, search,
  new file, new folder, upload, reload and collapse all; rows have a menu (new file, new folder,
  rename, move, copy path, delete) with dialogs and the desktop's confirmations; files and folders
  drag onto folders to move, dropped OS files upload, and chains under `src/**/{java,kotlin,scala,groovy}`
  fold into one package row (`src/ui/files/useFileActions.ts`, `treeRows.ts`); multi-select with
  Ctrl/Cmd click and Shift ranges, cut, copy and paste with a paste plan that refuses a folder into
  itself and names copies, and Delete on the selection (`src/ui/files/selection.ts`,
  `src/ui/files/clipboard.ts`); and uploads show a progress bar with the file's name and percentage
  (`src/ui/files/uploadProgress.ts`, `src/ui/files/UploadProgressBar.tsx`). Phones move files with
  the Move dialog instead of touch drag and drop. Verified against a live runtime at desktop and
  phone.
- [x] **File viewer.** Read-only, Shiki-highlighted, with line numbers and the file's diagnostics.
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
  desktop) is shown and focused through that node, and pinning it sends `node/pin_file`. Done too:
  a minimap with per-line diagnostic marks that scrolls the code when tapped, error and warning
  spans drawn inside the highlighted tokens, SVG rendered inline, other image formats with the
  notice that the desktop app shows them, and binary and oversized-file notices (`src/ui/files/minimap.ts`,
  `src/ui/files/diagnosticSpans.ts`, `src/ui/files/fileKind.ts`). Verified against a live runtime at
  desktop and phone. Editing is out by the owner's decision.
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

- [x] **Notes.** `notes_view/` (vault tree, editor, graph, inspector). Area: `file` (vault verbs).
  Done: the group's vault at `docs/notes` from the top bar, palette (⌃⌥N) or sidebar, with a tree of
  folders and notes (expand/collapse, attachments, tags filter), an inline-renamed and deletable
  tree, a search over titles, stems and aliases, and New note, New folder, Collapse all, Graph and
  Reload tools, all gated by `drive` (`src/ui/notes/VaultTree.tsx`, `src/state/notes.ts`); tabs with
  dirty dots and a Graph pseudo-tab; Source, Reading and Split modes (Split hidden on phones) with a
  markdown format toolbar, an 8 MiB attachment picker, autosave after a short debounce and Save with
  Saving…/Saved/Unsaved states; wiki `[[links]]`, relative links and heading jumps, creating a note
  from an unresolved wiki link, and an attachment click opening its preview (images inline, other
  files as text with a note when only the start is shown)
  (`src/ui/notes/NoteAttachmentPreview.tsx`, `src/state/noteMedia.ts`);
  the desktop's editing shortcuts (bold, italic, link, code, save) and find-in-note with match
  stepping (`src/state/noteFind.ts`); checking notes in the tree to move them together or dragging
  them onto a folder, refusing a folder moved into itself (`src/state/noteMove.ts`, `VaultTree.tsx`);
  a force-directed graph of the whole vault with drag, wheel zoom and reset, and a local graph
  around the open note at 1–5 hops (`NoteGraph.tsx`); and an inspector with Outline, Links,
  Backlinks, Tags and Properties tabs (`NotesView.tsx`, `NoteEditor.tsx`,
  `NoteInspector.tsx`, `useNotesVault.ts`, `useNoteDrafts.ts`, `src/state/noteSyntax.ts`,
  `src/state/commands/notes.ts`). Verified against a live runtime at desktop and phone, with wiki
  `[[links]]` confirmed end to end.
- [x] **Kraddies and automations.** `kraddies/`, `automations/`, `kraddie_memory/`. Area: `kraddie`.
  Done: the Kraddies screen from the top bar, palette (⌃⌥K) or sidebar, with a Den of cards (avatar,
  awake switch, mood, routine and run counts, recent runs, wake, edit, delete), a profile (facts,
  routines with their switches and Run it now, a logbook, Open chat, Memory, Edit, Reset conversation
  and Delete) and a Hatch/Edit form for name, agent, model, environment, repository, compass,
  keepsakes and awake state (`src/ui/kraddies/KraddiesView.tsx`, `KraddieProfile.tsx`,
  `KraddieEditor.tsx`); an Automations board with tallies, search and cards (switch, cue, last and
  next run, Run it now with a steering prompt, run history, delete) over a Compose form for owner,
  brief, clock or event cues, harness, model, working copy, conversation continuity, catch-up and
  on-duty state (`AutomationsBoard.tsx`, `AutomationEditor.tsx`); and the Memory tab with the
  compass, keepsakes (200 lines), chat digests with edit and forget, and per-Kraddie memory sharing
  (`KraddieMemoryView.tsx`, `src/state/kraddies.ts`, `src/state/commands/kraddies.ts`). Every
  mutation needs `drive`. Done too: Kraddie design editing (body style, palette colours with add
  and remove, layers, mood animations), the activity heatmap over the chosen metric, stopping a
  running routine, run transcripts, import and export of a `.kraddie` file, and "use these notes"
  (`src/ui/kraddies/KraddieEditor.tsx`, `KraddieHeatmap.tsx`, `KraddieTranscript.tsx`,
  `KraddieTransfer.tsx`, `src/state/kraddieFile.ts`, `src/state/kraddieHeatmap.ts`,
  `src/state/kraddieNotes.ts`, `src/state/kraddieRuns.ts`). Verified against a live runtime for the
  Den, the profile, Memory, the Automations board and its forms; routine runs need a signed-in
  harness.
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
- [x] **Settings.** `settings_view/` (largest screen): appearance and theme tuning (reload
  `/theme.css` after saving), harnesses, models, MCP, ACP, webhooks, code hosts, runners, extensions,
  skills. Area: `settings` (needs `admin`). Done: the screen from the top bar, palette or ⌘, with a
  searchable, grouped nav (App, Agents, Workspace) and all seventeen sections: General, Appearance &
  Theme Tuning (appearance, light and dark themes, accent, surfaces, diff colours, interface scale and
  font, sidebar density, file icon colours, window material and tint), Chat & Composer, Terminal
  fonts, Harnesses & Models, Gateway (key save, check and forget, context windows), MCP, ACP, Skills,
  Webhooks (add, remove, send a test), Code Hosts (GitHub and GitLab sign-in states and GitLab
  host/client id), Cloud Runners (add, reconnect, remove), Extensions & Toolchains (installed
  extensions, language servers, activation, Java engine, voice), Notifications & Toasts (attention
  toggles, quiet hours, per-event notify/sound/badge rules, toast lifetime and position), Spending &
  Plan Usage, Worktrees & Archive, and Beta (Tray composer and model picker)
  (`src/ui/settings/`, `src/state/settingsSections.ts`, `src/state/settings.ts`). Dirty tracking over
  a canonical diff, Save and Discard, a read-only banner and disabled fieldset without `admin`, theme
  reload only when appearance keys changed, webhook diffs followed by `events/use_webhooks`, and the
  nav's arrow navigation and auto-selection of the first match (`SettingsView.tsx`,
  `src/state/commands/settings.ts`, `src/runtime/http.ts`). Phones get a scrolling pill nav and a
  pinned save bar from `src/styles/settings.css`. Leaving the screen with unsaved changes asks
  before discarding them, wherever the navigation comes from (top bar, palette, shortcuts, a session
  or a file) (`src/ui/settings/useSettingsGuard.ts`, `src/state/settings.ts`). Verified against a
  live runtime across all seventeen sections at desktop and phone, with desktop-only items shown as
  unavailable in the desktop's wording. Installing, updating or removing extensions and their
  machine views, and toolchain handoffs, remain desktop-only.

Not reachable from a browser yet, because the runtime does not run them: extension programs and
their machine views, servers that need a toolchain handoff (Python, Java), and terminals the desktop
launches itself. Show them as unavailable with the desktop's wording.
