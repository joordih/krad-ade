# Krad Rune

Run `cargo run -p krad-rune` from the repository root. Home opens the new-chat composer for the saved project. The sidebar lists sessions by project. When the sidebar is hidden, the grid opens a compact session switcher over the current view. Each row shows the project alongside the session title. Use the arrow keys and Enter to switch, or Escape to return. Change view switches among the other tools. Command-K on macOS or Ctrl-Shift-P on Windows and Linux opens the command palette with sessions, views and files in the selected local project. Command-E opens the editor. Choose **Toggle minimap** in the editor command palette to show or hide the minimap. Apply or discard pending Settings edits first. The gear next to the bell opens Settings. In compact windows use Change view → Settings. Command-comma on macOS or Ctrl-comma on Windows and Linux opens Settings even from the palette. Escape and Back to app return to your draft.

In a local or connected SSH session, click **+** or choose **New chat tab** in the palette to open a draft tab with the arcade. Choose an agent, model and permission mode before sending. The first send creates the chat in that session. The title bar keeps one strip of tabs with the chats of every session you open in the workspace, in the order you opened them. The strip stays the same in Home and the other views. In Editor, the title bar shows the open files instead, and the chat panel on the right keeps its own chat picker and **+**. Closing the last tab of a session removes it from the strip and leaves the session in the sidebar. Switching chats keeps the draft tab open in its session. If the tab is out of view, choose **New chat · Draft** in **Chat tabs**. Closing it keeps the draft in memory until you reopen it with **+**. Press Command-T on macOS or Ctrl-T elsewhere (Ctrl-Shift-T when the terminal has focus). Right-click **+** or choose **Compose in Home…** to prepare a message in Home.

For a saved SSH workspace, open Home or a saved chat, check the destination above the composer and choose **Connect via SSH**. After connecting, choose a provider and model in Home to start a new session. Rune requests the model list from the selected host. If the connection drops, choose **Reconnect via SSH** to return to the draft during the same app session. You can also connect directly from Editor. Expand a folder to list its contents, then select a file to preview it over SFTP. Edit and Save use the same host. Find in files searches that project on request. Source links in Notes open in the same workspace. Editor language servers run on that host too. Git badges remain local.

Type at least two characters in the command palette to search the selected project's saved notes. **Notes** lists up to eight titles, filenames or aliases. **In notes** shows up to twenty matching lines from Markdown bodies. Choose a line to open its paragraph in Read mode. The back and forward arrows remember that location. Line numbers start after the front matter. Use **Reload** in Notes after edits outside Rune.

In a local project, open **Change view → Notes → Generate docs…**. Choose a terminal agent, model, topics and sources. The destination is relative to `docs/notes`. **Keep notes I edited** asks the agent to skip generated notes marked as edited. Save any drafts first. **Generate notes** saves the source selection and starts an agent in a new terminal session in the project. Review its output and use **Reload** in Notes to pick up files written after you returned.

For SSH notes, open **Change view → Notes** and choose **Connect via SSH** if requested. Rune reads Markdown under `docs/notes` through SFTP when Notes is open. It skips symbolic links and hidden entries. Select **Edit** and **Save** to write a note. If the file changed on the host while you were editing, Rune keeps your draft and refuses to overwrite the other edit. Reconnect and reopen the same note in Edit mode to resume an unsaved draft.

With a configured Krad runner, search for **New cloud session** or **Send session to cloud** in the command palette. Choose the runner by name and verify its SSH address. Moving a session can transfer chat history. If Git has uncommitted changes, choose **Include changes**, **Leave changes here** or **Cancel**. Including changes can send untracked files. Use **Cloud transfer status** to return to a hidden prompt. Rune uses the process wire so the local runtime retains the session and its tabs.

For interactive SSH prompts in a development build, run `cargo build -p krad-app --bin krad-ade-agents` so the helper sits alongside `krad-rune`. Rune uses the existing Krad installation ID. Verify the destination and fingerprint before you choose **Trust and connect**. Escape cancels the request. Rune clears the input when the request ends or the runtime disconnects.

In an existing cloud session, open the command palette to push the branch, open a pull request or bring the branch to a local worktree. All three actions publish to origin. Check the runner, project and branch before confirming. **Hide** keeps the operation running. Search for **Cloud session status** to see its result.

Choose **New agent with a prompt…** in Workspaces or the palette, or press Command-Option-N on macOS and Ctrl-Alt-N elsewhere. Select a detected or configured local terminal agent, enter a task and optionally specify a model ID. **New worktree** suggests a branch name from the first four words of your task. **Start agent** opens a dedicated session and focuses its terminal. Cancel leaves the project and Home draft intact.

Right-click a group name in the sidebar or focus it and press Shift+F10. Choose **Remove group…** and check the folder before confirming. This removes its sessions and archived chats from the workspace. A detached variant leaves the comparison. The Git branch and files remain on disk. Agents still working are stopped. Running tests and pending recovery can prevent removal.

Choose **Toggle FPS** from the palette or press Command-Option-Shift-F on macOS and Ctrl-Alt-Shift-F elsewhere. The counter shows frames drawn by Rune per second, including animations. It samples once a second while visible and displays **<2 FPS** when idle or nearly idle. It starts hidden in each window.

Open **Usage** from the toolbar, **Change view** or the command palette. **Settings → General → Usage shortcut** controls the toolbar icon. **Limits** groups capacity rings and reset times by provider. The runtime queries the installed provider tools on the selected machine when Krad starts and every five minutes, so the panel opens with a reading. Hide the toolbar icon to query them only while the panel is open. With **All environments**, it refreshes the active machine and shows cached readings for other machines. **Cost** compares spending by provider and environment. **Tokens** breaks down input, output, cache reads and cache writes. Both include current chats and the usage Krad retains when chats close. Select **Closed chats** in the provider filter to see the retained totals. Krad stores them by project, so named provider filters include only chats with an identified provider. Select an environment or provider to narrow the results. Use **Refresh usage** for a new reading.

Choose **Check for updates** in the command palette to compare the current version with the signed release manifest. The blue arrow appears only when a newer release is available and the title bar has room. Hover or focus to see **Actualizar**. Selecting it opens the release page. Rune never downloads or installs an update automatically.

In the editor, click a file once to preview it. **Close file viewer** in the palette closes only the preview. Pinned files and drafts stay open.

Choose **Reload workspace** in the command palette or click the refresh icon above the editor tree to pick up changes on disk. Rune keeps expanded folders, tabs and drafts, refreshes the current preview and requests Git status for the selected local project when connected. A submitted file search runs again. Press Enter to submit a query you are still editing. Hidden file trees and change panels refresh when you show them.

With a local file open, choose **Select toolchain…** in the palette. Rune discovers tools for the file’s language and project folder. Search by name or path, choose **Automatic**, or select a specific tool. **Browse…** fills in a folder. **Check version** runs the version probe at the path you supplied. Select the result to save the choice in `view.json` and restart the affected language server. This picker requires the profile lock.

Choose **Toolchain activation…** in Workspaces or the command palette to override the global setting for this project. **Use Settings** inherits the global preference, which defaults to off. **On** can run scripts from the project, so use it only in trusted folders. Rune checks for toolchain markers at the project root when you start a local POSIX shell. It skips activation when you reconnect or have already typed in the terminal.

In Home or an open chat, use + inside the composer to select one or more PNG, JPEG, GIF or WebP images. Right-click that button to paste an image. Each image shows as a thumbnail above the message and as its name inside the text, at the caret. Deleting the name or pressing × on the thumbnail removes the image, and undo brings it back. The message goes out with `[Image #1: name]` where each name was, and the images in that order. Choose Add project or New workspace from the workspace menu or the command palette. Use Browse to choose a local directory, then confirm with Open folder. Browsing again starts from the selected directory. Cancelling leaves the path unchanged.

Click an attached image, or one in a sent message, to look at it in full. Click it again to zoom in on that point, drag or scroll to move around, and pinch or hold ⌘ (Ctrl on Windows and Linux) while scrolling to zoom up to eight times. `+`, `-` and `0` zoom and fit, the arrow keys move around a zoomed image or go through the images of the same message, and Esc or a click outside closes it. The image can also be copied or, when it is a file, opened in the default app. In a sent message, a lone image shows larger and in its own shape. When an answer names PNG, JPEG, GIF or WebP files of this computer, they show below it, up to eight, and open in the same viewer, also from their links. Chats that run on another machine keep the links only.

For local projects, choose **New session from a template…** or **New session from an issue…** in Workspaces or the command palette. Templates are JSON files in `.krad-ade/templates`. Issues come from the project’s connected code host. Check the agent, model, optional worktree branch, MCP selection and first message before confirming. **Start and send** sends that message with manual permissions. **Back** and **Cancel** leave the project unchanged. If a worktree was created before a later step failed, check the reported path before retrying.

Choose **Remove project…** from the workspace menu or the command palette to detach the selected local folder. Check the path before confirming. This stops the project’s agents, closes terminals and removes its sessions, archived chats and variant history from the workspace. The folder and its files stay on disk. Save or discard open edits first.

For a local Git project, choose **New worktree…** from Workspaces or the command palette. Enter a name and confirm with **Create worktree**. Krad uses your worktree settings for the branch prefix, destination, base, fetch and copying environment files. Rune opens the new project’s composer without sending a message. The action appears once Git has identified the repository.

Choose **Remove worktree…** from Workspaces or the command palette to delete a local worktree folder and close its sessions. Check the path and branch before confirming. Git keeps the branch and its commits. Move ignored files you need elsewhere first, since Git can delete them with the folder. Rune refuses removal if another project uses the worktree, the checked-out branch has changed or drafts are pending. If Git refuses removal, you can resolve the problem and retry with your chats still open.

Choose **Close workspace…** from Workspaces or the command palette. Check the name and the number of projects and sessions before confirming. This closes terminals and removes the workspace and its session history from the profile. Project files stay on disk. Cancel or press Escape to return to Workspaces. Resolve active agent requests, unsent drafts, open edits, cloud sessions and active variant runs before closing. Rune switches to the first remaining workspace or creates an empty `main` when you close the last one.

Choose Rename workspace in the workspace menu or the command palette. Enter a name on one line and press Enter. The display name changes after the runtime confirms it. Project folders, sessions and the workspace ID stay the same.

## Sessions and models

Select a passage in a conversation and choose **Cite** to append a quote to the current draft. **Ask in side chat** opens a separate draft tab in this session. It keeps the original chat and the regular **+** draft intact. Neither action sends a message. Click a file reference such as `src/lib.rs:32` or a directory such as `src/` to open it in the current project.

Click the microphone beside Send to start dictation. Click Stop to transcribe with Whisper on this computer. First use may download the selected Whisper model. Changing drafts during recording cancels capture. Transcripts go into the original draft and wait for you to send them.

To split a task between agents, ask for it in your message: say which agents or models should take part and what each one does, or leave that to the agent you are chatting with. There is no team to set up first. Open the **Subagents** panel from the side panel’s + menu, or **Open** on a subagent’s card in the chat. There you can follow each one, write to it or stop it.

Closing a chat archives it. Use the session’s **…** menu to archive a whole session, or a chat tab’s context menu or that menu to delete a local item permanently. Review the confirmation before proceeding. Archiving supports reopening through the project archive. Deleting removes the entry from Krad and stops it if it is still working. The provider may retain its own history. Deleting a session also closes the agents linked to it, and the agents linked to those, in every project of the workspace. Archiving it saves its own linked agents with it. A linked session can be archived or deleted on its own and its lead stays open.

In **Settings → General**, turn off **Arcade** and apply the change to hide the games. With Arcade on, **next game** goes through the five games, which widen with the stage in the new Home. **Orbit Flip** is a level to finish: press or hold Space to jump over spikes and blocks, press it again on a ring in the air, hold it to climb with the ship, and mind the portal that turns gravity over. The score is the percentage of the level. In **Byte Run**, jump with Space and duck with Down; bugs start to fly after a while at three heights. In **Token Trail**, moths are worth five tokens while they last and rocks appear as the snake grows.

**Settings → Beta → Home** switches the new chat screen between **Current** and **New**. The new one plays the games across the whole top of the panel, asks what to work on in the project and joins the agent, the model and the effort in one button. Click the games to play and press Escape to go back. **Model picker** decides where that button shows the effort: **Side** puts it beside the models when there is room, **Stacked** above them. Open chats keep their own pickers.

In Home, built-in ACP adapters share a provider entry with their native counterpart. The configured backend stays selected. Model menus show provider logos with the provider name on hover. Unknown providers use an initial.

To continue a chat with another agent, open the model picker of its composer and pick the agent there, or click the agent name, then choose its model. You can prepare the switch while the chat works: Send waits until its turn ends. Select **Review** to inspect the quoted messages before sharing them with the new provider. Escape closes the preview. The switch takes effect when you send your next message. Cancel keeps your draft. The tab, conversation and visible history stay in place. Click the **Context handoff** divider between turns to inspect what was shared.

Select the pencil under one of your messages to edit it and send it again: the chat continues from there and the messages after it go. Enter sends and Escape cancels. When the agent changed files after that message and can restore them, Krad asks whether to restore them too. Select the branch icon beside **Copy reply** to fork the chat into a new tab of the same session. A fork of the last reply copies the whole conversation when the agent supports it; an earlier one starts with the messages up to that reply quoted.

The new agent starts its own provider session. Its first prompt includes up to 48 recent loaded messages within a 24 KiB transcript budget. Rune excludes tool records, prior attachments and private reasoning. After a restart, Rune can reconstruct earlier turns from the quoted text if the provider returns that first prompt. Older turns outside that excerpt may be unavailable.

Select the ring in the chat header to open **Context**, a tab of the side panel next to Files changed, Terminal and Subagents. It can also be added from the panel’s + menu and closed with its ×. Selecting the ring again hides the panel. The provider supplies the token count and, when available, the window size. Rune estimates the breakdown from the loaded messages and tool results, scaling it down if it exceeds the reported total. Hover or focus a category to highlight its tile, capacity segment and table row together. Select a tile or a session row to inspect the largest available part in that category. A note explains any downward adjustment and how many earlier messages are missing from the loaded page. Select **Load earlier messages** to request one earlier page when available. Unattributed tokens stay separate. **Raw** shows the available text and lets you copy one part at a time. System prompts are unavailable in the chat feed.

In **Raw**, click the distribution bar to select a part by its estimated token position. Use the arrow keys to step through parts and Home or End to jump to the first or last part. The list follows the selection even when the row starts offscreen. Filters keep the selected part if it belongs to the new group. Once text is visible, the dialog keeps that snapshot stable for copying. Close and reopen it to see updates.

The download button in **Context** saves all loaded parts as a new UTF-8 text file. In **Raw** it saves only the current filter. The file may contain private messages and tool output. Choose a new filename to avoid overwriting existing files.

The chart keeps up to 32 distinct consecutive readings in memory per chat, including drops after compaction. **Añadido** shows positive changes between readings, starting with the first observed count. **Total** shows the window in use. **Caché** plots cumulative cache reads sampled with the panel open. The refresh button requests new chat totals. Closing the panel restores the previous side view.

Choose **Variant run** in Home to compare two to four attempts. Rune copies the prompt into an empty variant draft and keeps any existing edits. Add the same harness twice to compare its models. In a local workspace, open **Models** on a row to request that harness’s catalog. You can also type a model ID directly. Use `provider/model` for opencode or leave the field blank for the harness default. The optional instruction under each model applies only to that attempt. Rune adds it after the shared prompt. Only **Start variant run** submits the task. If the runtime declines the run, you can edit the instructions and retry. After acceptance Rune clears the prompt and instructions and keeps the model choices.

**Choose task** asks the runtime for the selected project’s scripts and targets. Choose a command to run it in each attempt’s worktree after the agent finishes. Check the command before starting, since project tasks can do more than run tests. **Skip test** removes the selection. Changing projects or starting a fresh run resets the task to **No test**.

In a local run, select **Open diff** or a file in an attempt to compare it with the branch point. Select **Back to variants** to return. Once all attempts finish, choose **Keep this one** and **Confirm & apply** to apply the winner to a clean base as uncommitted changes. The runtime keeps the attempts and their worker sessions available for **Undo**, including after restarting Rune. If you edit, stage or commit changes on the base, Rune refuses to overwrite that work. Undo also requires the recorded Git objects and the original worktrees.

Choose **Clean up…** and confirm **Close attempts** when you are ready to give up Undo. This closes the attempts and removes their groups from the workspace. Git worktrees with uncommitted work or unmerged commits are retained on disk. A pick made by another client without recovery data has no Undo action.

Choose Open project archive from the workspace menu or the command palette to search the current project’s archived sessions and individual chats. The list opens over the current view. Search by session or chat title, then press Enter on the first result or select Reopen. A detached chat returns to its original session when that session is still open. In a read-only workspace you can search the archive.

On Windows, choose **New WSL terminal (bash)** from the palette in a local session to open a terminal tab beside the current tab. Bash starts in the home folder of your default WSL distribution. The command requires a Windows project folder and an installed WSL launcher. When you reopen Rune, use the same command for a new WSL shell. **Start shell** in an idle tab starts the default local shell.

To work inside WSL on Windows, choose **New WSL workspace** from the workspace menu or the palette. Pick a distribution and type a Linux folder, such as `~/project`, or choose **Browse…**. The workspace connects by itself when you open it, and its chats, terminals, files and changes run inside the distribution. If the distribution stops, Krad reconnects, or choose **Reconnect to WSL**. The installation needs the Linux CLI under `agents/linux-x86_64` or `agents/linux-aarch64`, which release builds include.

Local and SSH sessions reopen with their terminal tabs idle. On SSH, choose **Connect via SSH**, then open the side panel and select **Terminal**. Choose **Add terminal** if the session has no shell. Remote shells start in the project root and skip local toolchain activation. Hiding the panel detaches its view and leaves the shell running. To stop it, focus the terminal and choose **Close focused terminal** from the palette.

In a local session, choose Start shell or submit a command to start a fresh shell. Rune uses the saved folder if it still exists inside the project, otherwise it uses the project root.

Pinned files return to the session tab bar. Select a file to load its code and type in it directly, or choose Open in Editor to use the full editor. Both views share your unsaved draft. Only local text files up to 1 MiB inside the project are previewed.

Pinned comparisons display the working tree against HEAD or the changes introduced by a specific commit. They load a single file when selected in a connected workspace. Open in Editor always opens the current project file. Local workers reopen as separate sessions in their own projects. Select a worker in the lead chat to follow its conversation. Restoring the group does not start the workers. Cloud sessions stay in the archive.

Search sessions in the sidebar filters saved sessions by project, session title, detail or pane name. The search stays over the current view and never starts a project file scan. Enter opens the first match. Escape dismisses the search and keeps the conversation or draft in place. Use Command-K for the broader search that includes files.

Command-N starts a new session. In an open session, click + in the window bar to open an empty chat immediately. It uses the active chat’s harness and chosen model when available and starts with manual permissions. Right-click + to choose the harness, model and permissions in Home before adding the tab to this session. Drag the edge of a tab to resize the strip. Use × to close a chat: its turn and its agent stop, and it moves to the closed chats. The clock menu lists the open tabs and the closed chats and sessions of the project. Choose a closed one to continue it with its conversation and any unsent message. Closing the last chat of a session closes the session, which reopens from the same menu. Closed chats are kept for the archive period in Settings. Terminal tabs, linked agents and chats on a cloud runner are only hidden, and the clock menu shows them again. In narrow windows the workspace name collapses to an icon to leave room for the active tab, × and +.

Right-click a chat or terminal tab, or focus it and press Shift+F10. The menu lets you close that tab, all other tabs, tabs on either side, or all tabs. Chats closed this way can be reopened from the clock menu. In a writable local session, Rename tab changes the tab title after the runtime confirms it. The session name stays the same.

Each session starts with the side panel closed. While Rune is running, it remembers the panel width, visibility, active tab and selected change per session. Returning to Files changed reads a fresh list and finds the file by path. A folded diff stays folded until you expand it. If the file leaves the list, the first remaining change opens.

In a local or connected SSH session, choose Review session changes from the session’s ⋯ menu or the command palette. This opens Files changed even if Terminal was active. Choosing the command again refreshes the list and keeps the selected path when possible.

The Files changed list groups files in a folder tree. Click a folder to fold it, or use the buttons above the list to fold or unfold every folder, switch between tree and flat list, and sort by name, reversed name, status or file type. Rune remembers the view and the order for every session. For a changed file inside the project, Open in the diff header, or the arrow on the selected row, opens it in the editor.

Use Mark reviewed beneath the selected diff to record its current changes for this session. Mark unreviewed clears those marks. If the session has no baseline yet, the first mark keeps the Git tree used to display the diff. Refresh after editing a file to see whether its changes still match the review. Review marks sync between clients of the same local runtime. Marking one file preserves the other files’ marks and leaves the working files untouched.

The command palette also lists the tab and panel actions available in the current view. In a connected local session, text size is saved per tab. Focus the terminal command or search field to resize terminal text when the chat is also visible. The message composer keeps its usual size.

| Action | macOS | Windows and Linux |
| --- | --- | --- |
| Add a chat to this session | ⌘T | Ctrl+T |
| Close the active tab | ⌘W or Ctrl+W | Ctrl+W |
| Close all tabs | ⌥⌘W | Ctrl+Alt+Shift+W |
| Select an open tab by position | ⌘1–9 | Alt+1–9 |
| Navigate back in Editor or Notes, or return from Settings | ⌃− | Alt+← |
| Navigate forward in Editor or Notes | ⌃⇧− | Alt+→ |
| Quick open | ⇧⌘O | Ctrl+Shift+N |
| Find in files | ⇧⌘F | Ctrl+Alt+F |
| Larger text | ⌥⌘= | Ctrl+Alt+= |
| Smaller text | ⌥⌘- | Ctrl+Alt+- |
| Reset text size | ⌥⌘0 | Ctrl+Alt+0 |
| Split terminal in a local session | ⌘D | Ctrl+Shift+D |
| Copy terminal selection | ⌘C | Ctrl+Shift+C |
| Paste in terminal | ⌘V | Ctrl+Shift+V |
| Find in terminal | ⌘F | Ctrl+Shift+F |
| Switch between session and editor | ⌥⌘E | Ctrl+Alt+E |
| Toggle editor utilities | ⇧⌘E | Ctrl+Shift+E |
| Open the next attention item | ⇧⌘J | Ctrl+Shift+J |
| Toggle attention inbox | ⌥⌘A | Ctrl+Alt+A |
| Toggle the sidebar | ⌃⌘S | Ctrl+Shift+B |
| Toggle Files changed / Terminal or the Notes inspector | ⌥⌘B | Ctrl+Alt+B |

With terminal focus on Windows and Linux, use Ctrl+Shift+T to add a chat. With terminal focus on every system, Ctrl+W stays with the shell. Closing editor tabs keeps unsaved drafts.

In the editor, the open files are the tabs of the title bar. Tab enters them at the selected tab. Left and Right move focus, Home and End jump to the ends, and Enter or Space opens the focused file. Activate the selected italic preview again to keep it open. Tab from the selected file reaches its close button. Selecting a file with a shortcut scrolls its whole tab into view.

In a chat, press Command-F on macOS or Ctrl-F on Windows and Linux, or choose Find in chat from the command palette. Type at least two characters. Rune shows up to 12 matches, newest first. The last word can be a prefix. Choose a result to jump to the message. In an older page, choose Latest to return to the end of the chat.

Find in chat searches the active conversation held by the runtime. When viewing a saved local ACP, Claude Code or Gateway transcript, it reads earlier pages from disk on demand, even in read-only mode. The regular command palette searches only loaded messages. Neither search requests older history from the provider.

Live chats start with the latest 48 messages. Use Show earlier messages to request up to 48 more at a time. Rune checks the runtime for older messages before asking the provider. When you switch tabs while reading earlier messages, Rune remembers your place and restores it when the page arrives. If that message is more than 96 messages from the end, Rune requests its page directly. Use Earlier and Later to move through history or Latest to return to the live conversation.

In read-only mode, saved Claude Code, ACP and Gateway chats open at the latest 24 turns. Show earlier messages reads the preceding turns from disk. A turn includes the prompt, the response and its tools. If a Gateway transcript contains a rewind, Rune reads the preceding records to determine which messages survived it.

Choose a harness, then use the adjacent model selector to pick a model. Supported harnesses also accept a custom model ID. For opencode, enter `provider/model`. In Settings → Gateway, use Check to load the configured endpoint’s catalog. Select models and press Apply to offer them in Home and chat in selection order. Changing a model in an open chat updates that tab only. Settings → Harnesses sets the defaults for new chats after Apply. An explicit choice in the composer takes precedence. Enter sends a message, Shift-Enter inserts a newline, and Stop interrupts a working turn. Acknowledgement means the runtime accepted the message. The provider can still fail.

Next to the model, **Effort** opens a slider with the levels the chosen model takes. Drag it, click a level or use the arrow keys. The level is applied when you release the slider. Home and open chats share it, and models without levels do not show it. When a chat moves to a model that does not take its level, Krad moves it to the nearest one, or clears it if the model takes none.

Show side panel opens the last tab used. Drag the divider to adjust the width. Below 520 px, Browse files opens a short scrollable list above the diff when several files changed. Selecting a file closes the list. Widening the panel restores the two columns and keeps the selected diff. Rune reads the changes index on demand and requests the diff for the selected file. The list and diff render rows around the viewport.

In a writable local session, open Terminal in the side panel or the Editor drawer. If the session has no terminal, choose Add terminal. This adds a pane to the current session and keeps the chat selected. Choose Start shell or submit the first command to launch the shell. Rune updates the shell’s rows and columns as the panel changes size. Hiding and reopening the panel reconnects to the same shell.

Choose Split terminal in the session’s ⋯ menu or command palette to start a new shell beside the active tab. The new tab follows the focused terminal, or the active tab when typing in chat. With two shells visible, focus a command field before opening the palette to choose which shell to search, rename or split. Splitting the right shell moves it to the left and opens the new one on the right. Each shell keeps its own command history and draft while you switch tabs or hide the panel. In a narrow window, hide the panel to return to the original tab.

To stop a local shell and remove its tab, focus its command field, open the command palette and choose Close focused terminal. The dialog names the terminal and focuses Cancel. Confirming discards its unfinished command. To leave a process running, hide its tab with × or fold the side panel.

Choose Keys on a running shell to send text, Tab, Shift-Tab and arrow keys directly to the process. Escape restores the command editor and its draft. Any input already sent stays in the shell. In the command editor, Tab moves focus as usual.

In the command editor, paste inserts text into the draft. In Keys mode, a single line goes to the focused shell without adding Enter. Rune asks you to review line breaks and tabs before sending. The preview marks them with ↵ and ⇥. Other control characters are removed. Cancel leaves the shell and the command draft untouched.

When the terminal is visible, use Command-F on macOS or Ctrl-Shift-F elsewhere to search its output. The first character captures the available scrollback. Enter visits the previous matching line and Shift-Enter visits the next one. Escape restores the latest output and the unfinished command. In read-only mode the search covers saved output.

### Messages

Answers, subagent transcripts, split panes and review notes share one Markdown view
(`src/ui/markdown`): headings, nested, numbered and task lists, quotes, rules, tables with column
alignment, links, strikethrough and code blocks with their language, colours and a copy button. A
table copies as Markdown and scrolls sideways when its columns do not fit. A link to a file of the
project opens it in the editor; a web link opens the browser. HTML, math and Mermaid diagrams show
as text.

Claude Code, Codex, opencode, ACP agents and the Gateway send their text in pieces. The main chat
writes them out as opencode's desktop does (`src/features/chat/stream`): the pace follows how fast
the text arrives, so uneven batches read as a steady flow, and what is left lands in 90 ms when the
turn ends. Only whole words show. A list marker, heading mark or fence waits for its first word, and
a table row waits until it is whole or no text has arrived for 180 ms.

New words fade in over 180 ms and the message grows line by line behind a 14 point soft edge, in the
main chat, the Subagents panel and split panes. New messages at the end grow in the same way. The
copy button appears once the answer is complete. While text is arriving, open bold and code marks
are closed, and a table appears once its divider row has arrived. Reduced motion shows the text as
it arrives.

### Project files

Choose **Project files** from the side panel's + menu to browse the project beside the chat, without leaving the session or touching the Editor's tabs. Select a file to read it there. **Open in Editor** takes that file to the Editor. The refresh button and changes in Git read the open folders and the file again. In a narrow panel, the list and the file take turns.

### Subagents

Ask for a subagent in the chat and name its model or harness as you would say it, for example "start a subagent with gpt 6 luna to list the crates". Claude Code, Codex, Gateway and ACP agents call Krad's `agent_spawn` tool for it. opencode chats still run the `krad-ade-agents` command, because all of them share one server. The conversation shows one row per subagent with its harness, title, latest state and time. Click the row to open it in the right panel, where you can read it, answer its requests and message it. Its conversation reads like the main chat, with tool calls folded into groups, and its composer has the same controls: images, model, effort, permission mode, dictation, `/` commands and `@` mentions. They change that subagent only. While it works, messages wait above its composer until the turn ends. A new subagent opens there by itself, unless that panel shows another tab or you closed it after the last one opened. Those still working also appear above the composer.

A subagent that has not run since Krad started shows its saved conversation. Sending it a message opens its chat again.

A chat gets these tools when it starts. Reopen Krad to give them to a chat that was already running.

### Artifacts

Ask the chat for a page, such as a dashboard, a diagram or a mockup. Claude Code, Codex, Gateway and ACP agents make it with Krad's `create_artifact` tool; the other chats, such as opencode and ACP agents on a cloud runner, save it with `krad-ade-agents artifact create`, which may ask for permission first. In the main chat, click the card in the conversation to open the page in the **Artifacts** tab of the side panel, where it can be scrolled, clicked and typed in. When the agent changes the page, the tab shows the new version. The arrows go back to earlier versions, and an earlier version stays put until you return to the latest.

A page cannot reach the internet, the computer or other artifacts, and it can load at most 128 files at once. What is typed in it is not kept: it starts again when it is reopened, when its version changes and five minutes after the tab is hidden, when the engine stops to return its memory.

Only macOS has the engine for now, and it is not downloaded yet. Build it with `artifact-engine/bundle-macos.sh` and copy `artifact-engine/dist/Krad Artifact Engine.app` into `artifact-engine` under Krad's config folder, or name its program in `KRAD_ARTIFACT_ENGINE`. The tests with the real engine are ignored unless asked for:

```sh
KRAD_ARTIFACT_ENGINE="$PWD/artifact-engine/dist/Krad Artifact Engine.app/Contents/MacOS/krad-artifact-engine" \
  cargo test -p krad-artifacts -p krad-rune artifact -- --include-ignored
```

## Extensions

Settings → Extensions lists the installed extensions and the ones in the extension index. **Install** adds one from the index, **Add** clones a git address, and **Add folder** uses a local folder in place. Installing, updating and removing are saved at once and leave your other pending edits waiting for Apply.

An extension starts out untrusted. Choose **Manage** to see its files, what its program may do and what it adds to Krad, then **Trust these files** and Apply. When its files change it needs your trust again. The same page changes its settings and secrets, updates it and removes it. Setting values go to `extension-settings.json` as you change them, and secrets go to the system keyring, or to the configuration folder when there is none. Removing an extension deletes its values, its secrets and the files Krad cloned. A local folder stays on disk.

The program of a trusted extension starts when it is first needed, or with Krad when its manifest asks for that. Its commands are in the command palette and its buttons in the title bar, which hides them when the window is narrow. Its messages and progress appear at the bottom right. A button can also open the extension's own view in a popover under it. Press the button again, press Escape or click outside to close it. An extension may bring its own shortcuts. Krad's shortcuts win over them, and the first extension keeps a shortcut that two of them want. **Manage** lists the shortcuts and says which ones do not work. It also shows whether the program is running and its latest log lines. If it failed, **Try again** starts it again, and **Install what it needs** appears when a runtime such as Node.js is missing. A program stops when you turn off, remove or stop trusting its extension, when its files change, and when you close Krad.

An extension can also add a page to the sidebar, a tab to a session's side panel, a tab beside Terminal, Problems and Activity in the editor, and tabs among a session's chats. Choose **+** in the side panel to open its views there. Krad opens the last sidebar page, side panel view and session tabs again when it starts. An extension can add entries to the menus of files, folders, tabs and projects. Right-click a file in the editor's tree to see them.

With the terminals permission, an extension can open a terminal in the session or in the editor, inside your open projects, and type only into the terminals it opened. It can ask you to confirm, choose or type something. The question shows which extension asks and goes away if its program stops. It cannot ask for a secret this way, open a file outside your open projects, or show a terminal inside its own view.

An extension can offer tools to your agents, such as listing or restarting containers. Agents get the tools of trusted extensions through the MCP server Krad gives them, and a call starts the extension's program if it is not running. Turn off **Extension tools** in Settings → Extensions and Apply to stop offering and running them. Chats on a cloud runner do not get them.

An extension can also offer machines to work in, such as Docker containers. Choose **New Docker container workspace** in the workspace menu, pick a running container and then **Add project** with the path of a folder inside it. Its chats, terminals and files live in the container, so the agent you chat with must be installed there. Krad connects when you open the workspace. If the extension is missing, disabled or not trusted, the workspace says so and offers **Reconnect**. A development build also needs the Linux command line tool from `just agents-linux`.

Languages, language servers and toolchains from extensions work too. A view shows a short note in place of a part it cannot draw. The [port plan](../../design/rune/extensions.md) lists what comes next.

## Appearance

Settings → Appearance shows four themes per page from the Krad theme library, including installed user themes. Select a theme and choose Apply. System follows the operating system’s light or dark mode. Workspace overrides take precedence. Rune uses the shared Krad palette for interface colors and syntax highlighting.

Settings → Appearance → Icons chooses the library the interface draws its icons from: Krad's own, Lucide, Phosphor, Tabler, Fluent, Remix, Codicons or Hugeicons. Each entry previews its icons, and Apply changes every window. Agent marks, file type icons and the window controls stay as they are. The drawings are in `assets/icons/libraries`, one folder per library with the licenses in `assets/icons`, and `src/ui/glyphs.rs` lists every icon. Remix comes from 4.8.0, the last release under Apache 2.0. To add an icon, put a file with the same name in every library folder and add it to the list.

With the profile unlocked for editing, open the command palette and choose Toggle dark mode to switch immediately. The runtime saves the new light or dark mode and leaves other pending preferences in Settings. To resume following the operating system, choose System in Settings → Appearance and apply it.

**Interface scale** sizes the whole interface from 80% to 150% in steps of 10. Hold ⌘ on macOS, or Ctrl on Windows and Linux, and turn the mouse wheel to change it from any view. Up makes the interface bigger. The wheel saves the new scale immediately, and the row in Settings waits for Apply. The macOS window buttons keep their size and position.

The sidebar sits on the window material. Turn on **Sidebar island** in Settings → Appearance to show it as a card like the other panels.

On macOS, Glass uses the native glass material, Blurred uses the popover material, and Mica uses the sidebar material. Windows uses Mica or Acrylic and Linux requests blur where available. Reduced transparency gives the window an opaque background.

## Notifications on macOS

Use **Settings → Krad Connect** to reach this computer from Krad on your phone or in a browser.

The phone needs Tailscale with MagicDNS and HTTPS certificates on this computer, and Tailscale on the phone. Turn on **Let your phone connect**, choose **Pair a phone** and scan the code. Krad waits up to two minutes for the certificate; turn the switch off to cancel. Until the certificate is ready, Krad saves nothing and keeps the address for this computer if it was on, so cancelling changes neither. The code works once, for ten minutes. A paired phone can read, answer and drive your agents, but it cannot pair other devices. **Remove** disconnects it at once. The address works only on your private network and while Krad is open, and Krad serves it again when it starts. A browser on this computer can use that address too.

Without Tailscale, turn on **Open Krad in a browser on this computer**. It serves Krad Web on `http://127.0.0.1:7421`, which no other device can reach. Choose **Pair a browser**, then **Open in browser** to pair your default browser at once, or type the code in another browser. Only one of the two addresses is served at a time, so turning one on replaces the other. Paired phones and browsers stay paired.

On Windows, Krad finds Tailscale on the `PATH` or in `Program Files\Tailscale`. If Windows Defender Firewall asks about Krad when you turn on **Let your phone connect**, allow private networks. If you cancelled that prompt, Windows keeps a rule that blocks Krad: remove it, or allow Krad under **Windows Security → Firewall & network protection → Allow an app through firewall**. The address for this computer only needs no firewall rule. While an agent works, Krad asks Windows not to sleep; closing the lid or choosing Sleep still puts the computer to sleep.

Use Settings → Notifications to configure permission requests, questions, finished turns, sounds and the Dock badge. Quiet hours follow the Mac’s local clock. The Quiet hours switch in the inbox saves the schedule’s enabled state immediately and keeps the configured times. Apply or discard pending Settings edits before using this shortcut. The inbox keeps pending items during quiet hours. Opening a permission request leaves it pending until someone answers.

System banners require a bundled app and notification permission. To build a local preview from the repository root, run `python3 -B design/rune/macos/bundle.py`. The script prints the executable path inside a new ad hoc signed **Krad Rune Preview.app** under the Cargo build directory. This preview has its own macOS identity and uses the same workspace profile as Krad when launched normally. For another channel, pass `--release` with `--name`, `--identifier`, `--brand` (the folder holding its `packaging/macos` icon, such as `packaging/channels/beta`) and `--output`; the app carries no install marker, so in-app updates never replace it.

To exercise the inbox with an isolated Opaque profile, pass that executable path to `python3 -B design/rune/macos/attention.py --rune "/path/to/Krad Rune Preview.app/Contents/MacOS/krad-rune"`. Scripted windows suppress system notifications, sounds and Dock updates.

## Local runtime

Rune tries to acquire Krad’s exclusive profile lock. When GPUI holds it, Rune displays saved data and allows local message drafts. Command-R reloads the profile and retries the connection. Close Rune to release its own lock before starting GPUI on the same profile. Use `--read-only` to skip the runtime. The design gallery and offscreen snapshots also skip it.

Rune presents the desktop’s split panes as a single tab strip in pane order. It reads the saved focus from `view.json` and falls back to the visible tab of the active pane, then the last chat. Guest shells from other sessions stay out of the strip.

For current profiles, workspace edits such as creating a session or adding a chat can write `state.json`. Rune keeps the provider’s resume ID after a prompt reaches the harness. Opening a chat alone does not trigger a save. Passive changes such as terminal output may be included in the next explicit edit. A legacy single-file profile stays in memory without migration. Apply saves preferences in `settings.json`. If writing fails, the preferences stay active in memory. Choose **Retry** in Settings after fixing the file or folder permissions. Rune leaves desktop window preferences in `view.json` untouched.

Opening Home sends no prompt. Providers can store conversations and perform actions when invoked.

Kraddies and Automations are deferred beyond the first Rune release. The workspace leaves their saved profiles untouched. The development gallery retains both previews.

## Editing local files

In Notes, put a Markdown image on its own line, for example `![Diagram](../images/overview.png)`. Rune reads it relative to the note when it comes into view. Images must be regular files inside the project, without symbolic links, and at most 12 MiB. Remote workspaces use the project connection. Web and data URLs are unavailable. If an image is missing, restore the file and click **Retry**.

In Notes, open **Outline** to follow a source listed in the note’s metadata. Project-relative paths open in Editor. Append `:230` or `#L230` to jump to a line. Choose **‹ Notes** or use Navigate back while the source tab is selected to return to the note. A source pointing to another note under `docs/notes` without a line number opens in the vault. Absolute paths, parent directory references and URLs stay as text.

In Notes, use the panel button beside Read and Edit to hide the inspector and give the document more space. Reopening the inspector restores the selected tab. Rune builds the graph when you open Graph and reuses the connections across notes until the vault changes.

In a local or connected SSH project, open the command palette and type a file name. Rune lists names when you start typing and ranks up to 40 matches from up to 20,000 files. Hidden paths, target and node_modules folders are skipped. Select a match to open it in Editor. Closing the palette discards pending results.

In a local or connected SSH project, use Command-Shift-F on macOS or Ctrl-Alt-F elsewhere to find text in saved files. You can also use the magnifying glass in the editor tree or choose Find in files in the command palette. Press Enter to search. Use Up and Down to move through up to 500 matching lines. Press Enter again or click a result to open the file at that line. If you submit another query during a search, Rune runs the latest submitted query when the current search finishes, provided the text still matches. Choose Files to return to the tree.

In Editor, press Command-F on macOS or Ctrl-F elsewhere to search the current file, including unsaved edits. The search matches literal text and respects case. In the search field, press Enter to move forward or Shift-Enter to move back. In a draft, the match becomes the active text selection. Continue with the arrows or Command-G (Ctrl-G elsewhere), adding Shift to go back. Escape closes the search bar.

In Editor, open a file and type. Line numbers, syntax colours and the minimap stay while you write. Tab and Shift-Tab indent and unindent the selected lines, and Enter keeps the indentation. Click or drag the minimap to scroll. In Notes, choose Edit first. Save with Save or Command-S (Ctrl-S elsewhere). In Editor, Discard restores the saved text and can be undone. In Notes, it drops the draft. Unsaved drafts survive navigation between projects until the app exits. While the app is open, each workspace and project keeps its editor tabs, preview, navigation history and drawer selection. Returning to the editor refreshes the active file from disk. Opening a specific file from the palette takes precedence. The two views share a draft when they open the same path in the same project and workspace. Successful explicit saves write to disk through the runtime. Notes refreshes links, titles and headings after saving.

Rune checks the original content before sending a write and keeps the draft on failure. The runtime cannot guarantee that another process will leave the path and content untouched between the check and the write. Symlink paths, mixed line endings and binary files are unsupported.

A file named in a chat opens in the Editor even when the message shortens its path, as in `host/src/wsl.rs` for `crates/host/src/wsl.rs`. If several files match, the command palette opens with that path so you can choose one.

The editor runs language servers on the machine that holds the project, this computer, a WSL distribution or an SSH host, when Rune owns the profile lock. If the server of the open file is missing, a bar above the code names it and offers to install it there, along with the runtime it needs. Nothing is downloaded until you choose Install. Use **Hide language server notice** to dismiss the bar until the project closes. Problems keeps the notice. Choose Quick fix beside a diagnostic or in Problems to see suggestions. Selecting a suggestion checks that the current text matches the version the server saw and applies a supported single-file edit to the draft. Save the draft to write it to disk. Ask the agent appends a diagnostic to the active chat draft and leaves sending to you.

## Context snapshots

The debug build provides offscreen fixtures that use the session view with an in-memory conversation and a local source file as the sample tool result. They skip runtime startup and profile polling. Use `--size 480x700` for the stacked layout.

```sh
cargo build -p krad-rune
target/debug/krad-rune --chrome --scene context --size 1440x900 --scale 1 --snap target/context.png
target/debug/krad-rune --chrome --scene context-raw --size 1440x900 --scale 1 --snap target/context-raw.png
target/debug/krad-rune --chrome --scene side-changes --size 1440x900 --scale 1 --snap target/side-changes.png
target/debug/krad-rune --chrome --scene side-changes-list --size 1440x900 --scale 1 --snap target/side-changes-list.png
```

## Design scenes

Run `cargo run -p krad-rune -- --scene session` to open the design gallery. Only this mode enables the scene shortcuts below. Each scene uses in-memory examples. Approving a request, running an automation or keeping a variant changes only that example. Use a 1440 × 900 content area for comparison with the [v2 export](../../design/rune/redesign/README.md). Offscreen snapshots use the controls from the reference export. Use `--chrome` to check macOS traffic light spacing.

| Key | Scene | Try |
|---|---|---|
| F1 | `session` | Toggle the rail, open the model picker, send the draft, answer the permission request and switch to Terminal. |
| F2 | `motion` | Click a token, then Play all. |
| F3 | `attention` | Filter pending requests, answer an item and reopen the inbox. |
| F4 | `review` | Resolve a thread, approve and switch between the four tabs. |
| F5 | `variants` | Keep an attempt and undo the selection. |
| F6 | `kraddie` | Switch profiles, metrics and keepsakes. |
| F7 | `automations` | Open Advisory watch and choose Run now. |
| F8 | `editor` | Collapse a folder and toggle the utilities panel. |
| F9 | `notes` | Switch between Read and Edit and change inspector tabs. |
| F10 | `settings` | Switch between Notifications, Appearance and Harnesses. |
| F11 | `new-chat` | Cycle Arcade modes and search the command palette. |

On keyboards with media keys, hold Fn for the function keys. The platform command modifier with K opens the palette, E switches work mode, N opens New chat and comma opens Settings.

## Source layout

The binary calls `krad_rune::run()`. The library wires together six modules.

- `app` owns the window, input dispatch and polling.
- `shell` coordinates navigation, sessions, the header and dialogs.
- `features` contains the live tools. The new-chat composer lives in `features/chat/start`.
- `runtime` connects the UI to the runtime, profile and command adapters.
- `ui` contains shared controls, tokens, theme, charts and motion.
- `scenes` holds the design gallery and debug context fixtures.

Keep small unit tests near the implementation. For flows that exercise private state, load the suite under `tests/flows` from its owning module with `#[cfg(test)]` and `#[path]`. Run these with `cargo test -p krad-rune --lib`. The external scene tests use the narrow `testing` API and run with `cargo test -p krad-rune --test scenes`.

## Native checks

```sh
cargo test -p krad-rune
cargo run -p krad-rune -- --scene review --scale 1 --snap target/review.png
```

## Visual checks

The [comparison script](../../design/rune/verify.cjs) uses Chromium only to render the original export with local fonts. Rune renders its own scenes with the native headless renderer. Install the two comparison tools under the ignored target directory and provide a local Chromium executable.

```sh
cargo build -p krad-rune
npm install --prefix target/rune-parity --no-audit --no-fund --ignore-scripts playwright-core@1.66.1 pngjs@7.0.0
node design/rune/verify.cjs "$CHROMIUM"
```

Inspect `target/rune-parity/inputs.json` for the platform, browser version and SHA-256 fingerprints of the executable, fonts, verifier and export runtime. Each entry in `results.json` includes the artboard file and digest, dimensions, interaction and comparison metrics. The verifier renders each state twice in both engines and parks the pointer at the top left after each click. In Motion it checks that each row changes independently and that combining the nine settled rows reproduces **Play all** pixel for pixel in each engine. Compare `reference.png` and `rune.png` with `diff.png` for visual differences. The `*-repeat.png` and `*-repeat-diff.png` files show the second capture and any differences within each engine.

The browser clock advances by the scripted delay and the verifier seeks active CSS animations to the sampled time. Rune uses its own scripted frame clock. The verifier counts every changed pixel and reports the mean of the largest absolute channel difference per pixel on a 0–255 scale. Exit code 1 means pixels differ between engines or repeats, and 2 means verification could not finish or a Motion row failed the independent playback check. The comparison includes text rasterization, shadows and moving elements. Initial and settled frames alone cannot establish matching motion between frames.

### Native changes panel timing

Build with `cargo build -p krad-rune` and run `python3 design/rune/measure_changes.py` from the workspace root on macOS. Leave the 1440 × 865 window unobstructed and avoid input. The script opens six windows in sequence, each with a temporary profile. Use `--runs 1` for one run per dataset. The optional `--binary` path must point to a build supporting `--window-script` and `--trace`. The standard release build disables these hooks.

Both repositories have a tracked file with 10,000 deletions and 10,000 additions. The larger one also has 7,076 new files. The script opens the changes panel, then scrolls the same diff with 120 wheel events over two seconds. It checks row mounts, the selected path and scroll progress. It saves logs, scripts, traces and results under a new directory in `target/rune-changes-perf/`.

Opening times start at the recorded presentation of the button press frame and end at the first file or line mount. When a timestamp is unavailable the script takes the next reported presentation. These deltas exclude input delivery. Scroll measurements cover submissions from the first through the last wheel event. Frame intervals use only reported presentations, so missing timestamps can inflate intervals. CPU time is the median per submission. Compare builds with the same display, tracing and compiler settings.

For an optimized measurement of the isolated panel, run the timing test separately.

```sh
cargo test --release -p krad-rune measure_changes_scroll -- --ignored --nocapture
```

This uses the Rune test runtime at 600 × 800 points and 2× scale. Each sample times a wheel event and one frame update. The test drives 120 updates per run, with three runs each for 1 and 7,077 paths. It reports nearest-rank percentiles, the number of file rows, pairs of frame index and file builds, and the number of syntax highlights. File discovery, Git, initial setup, window presentation and GPU timing are outside the timed interval. The test checks scrolling and row construction without enforcing a machine-specific time limit.

### Optimized macOS window measurement

Run `python3 -B design/rune/measure_window.py` from the workspace root with a local Xcode toolchain, offline Cargo dependencies, and screen recording access already granted to the calling terminal. Allow the 1440 × 865 window to stay in front and avoid input until the six runs finish. Use `--runs 1` for one run per repository size.

The script builds a temporary release executable with an AppKit test driver linked only into that executable. The driver sends clicks and 120 wheel events at a requested 60 Hz within its own window. Each repository uses a temporary profile. A separate ScreenCaptureKit observer requests 120 Hz capture of that process's window, excludes the cursor, and samples the code region. It records timestamps and pixel fingerprints without writing screenshots or video. Logs and `results.json` go into a new folder under `target/rune-changes-perf/`.

The `input` intervals measure delivery to the window. The `updates` intervals measure changes in the sampled pixels between captured frames, including a 300 ms settling period. The observer can miss changes, and its own overhead contributes to the result. Compare the two distributions to spot uneven input. These intervals include time between inputs and cannot be equated to CPU time or physical display latency.
