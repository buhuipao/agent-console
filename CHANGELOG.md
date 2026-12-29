# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

## [0.3.10] - 2026-12-29

### Fixed

- Opening a conversation in the browser no longer starts a second Codex
  process. Sending a message reuses the running terminal as soon as Codex
  assigns the thread ID, even while the dashboard has the session open.
  The browser also keeps unsent drafts when the ID changes.
- The workspace clears the previous exit notice when an agent restarts.

## [0.3.9] - 2026-12-03

### Fixed

- Use Left and Right to move the cursor while renaming a session in the terminal
  dashboard or workspace. Long titles scroll to keep the cursor visible.
- Hidden transcripts, such as claude-mem's observer sessions and Codex app
  imports, no longer take the place of an agent's real sessions. The console
  looked only at each agent's newest 60 transcript files, hidden ones included,
  so many hidden files left real sessions out. The list still holds the 50 most
  recent sessions across all agents. With many large transcripts the console
  can take longer to start.

## [0.3.8] - 2026-11-30

### Fixed

- claude-mem's background observer sessions are hidden again. Newer claude-mem
  versions run each one in its own folder inside
  `~/.claude-mem/observer-sessions`, so each folder appeared as a separate
  workspace.

## [0.3.7] - 2026-11-20

### Changed

- The supported Codex floor is now 0.124.0, the first release that runs hooks
  by default. `doctor` reports older versions as too old.

### Fixed

- Click a web link or a printed HTTP or HTTPS address in a local agent or shell
  pane to open it in your default browser. When a saved agent reply shows only
  an underlined label, the console recovers its URL from the conversation if
  the label has a single destination.
- A new Codex session no longer appears twice, once as `session <id>` and again
  under its first prompt. Its hooks now report the thread Codex created, and the
  two rows merge. This needs Codex 0.124.0 or later with the console's hooks
  trusted. Opening the second row used to start another Codex process on the
  same thread.
- Threads that the Codex app imports from Claude Code or another agent are no
  longer listed. Each one is a copy of another agent's session. A thread you
  continue in Codex is still listed.

## [0.3.6] - 2026-10-12

### Fixed
- The Windows release build compiles again. 0.3.5 was tagged but never
  published because of this; its changes ship in 0.3.6.

## [0.3.5] - 2026-10-12

### Added
- `prune-archived --all` deletes every archived session, whatever its age, with
  the same preview and typed confirmation. It also removes the matching Codex,
  Claude, and Pi records. The preview is a table of ID, workspace, title, and
  last activity. Provider file paths are no longer listed. If Agent Console is
  still running, the command asks you to quit it first.

### Changed
- Archiving a session with `x` now moves focus to the session above it, or to
  the one below when nothing is above, instead of following it into the
  Archived group.

## [0.3.4] - 2026-09-20

### Fixed
- Archived now folds and expands with Space in both terminal session lists.
  Its folded row remains selectable, and Space or Enter expands it.
- Browser archive and restore actions work when the session's terminal group
  is folded or filtered out.

## [0.3.3] - 2026-09-18

### Added
- Add a public product website at `agent-console.buhuipao.com`, with a recorded
  demo, feature overview, install guide, FAQs, and `support@buhuipao.com` contact.
- Space folds or expands the selected workspace in the terminal session lists.
  Folded workspaces remain selectable as one row.
- `gg` and `G` jump to the first and last visible list entries.

### Fixed
- Folded workspace rows keep the same bold cyan text as expanded headings,
  including when selected.

## [0.3.2] - 2026-09-15

### Added
- `prune-archived [--days N] [--dry-run]` previews old archived sessions and
  removes their provider and console records only after an exact typed
  confirmation in a terminal. Open sessions and changes after preview prevent
  deletion; an exclusive maintenance lock keeps dashboards from restoring stale
  cache entries during cleanup.
- `hide_archived_after_days` defaults to 7; archived sessions older than the
  cutoff are hidden from unfiltered lists and remain searchable. Set it to 0
  to disable hiding. Unarchived sessions have no age cutoff.

### Fixed
- Codex titles skip `# AGENTS.md instructions for <directory>` and use the first
  text prompt. Previously cached titles are re-derived, preserving manual names.
- Claude's automatic request-interrupted markers are skipped when deriving titles.
- The focused Workspace Sessions list shows `e rename` in its footer, including
  while a session notice is displayed.

## [0.3.1] - 2026-09-15

### Maintenance
- Update the package version to 0.3.1.

## [0.3.0] - 2026-09-02

### Changed
- The web UI is redesigned around the density it always needed. The status
  counts moved into the top bar, so the app opens with one bar of chrome
  instead of two; the session list shows a one-line title over a line of
  monospace facts (status, agent, age, branch) under a one-line workspace
  header, which roughly halves a row's height and doubles what fits on screen;
  the view tabs are underlined rather than boxed; the summary is a line with a
  rule under it rather than a card; and a turn's tool calls read as a log on a
  rail instead of a stack of bordered, filled boxes competing with the reply
  beside them. Buttons share one system with a single accent -- only "New
  session" and "Send" are primary -- and every control is 32px under a pointer
  and the full 44px under a finger. The document's default type steps down with
  it: conversation prose and the board's task lines were set two steps above the
  list rows beside them, which read as a reading app rather than a console.

### Added
- Sessions can be renamed from the list itself, on both surfaces. The TUI's
  rename dialog now has a default key (`e`) and a footer hint -- it existed
  before but nothing was bound to it -- and every row in the web sidebar
  carries a Rename entry in the overflow menu beside its Archive one. In the
  TUI's own session list -- the one inside an open workspace -- `e` opens the
  same prompt on the status line, saving with Enter and clearing with an empty
  value. All of them open on the title the list is showing rather than on an
  empty field, because renaming is almost always trimming a long derived title
  down to something readable.

### Fixed
- A session driven entirely through a slash command is titled by what the user
  asked for, not by the prose a hook injected afterwards. Claude marks the
  turns it writes on the user's behalf with `isMeta`, which the title parser
  now skips, and it reads a slash command's arguments -- so `/goal ship the
  release` titles the session "ship the release" instead of "A session-scoped
  Stop hook is now active with condition: ...". Titles cached under the old
  rules are re-derived once rather than pinned forever.
- The TUI can scroll back through an agent's history again on a session whose
  output has outgrown the daemon's retained byte tail. Such a session answers a
  first poll with a checkpoint -- one screenful -- instead of replayable bytes,
  and the TUI never asked for the rows above it, so attaching to a long-running
  agent gave a terminal with nothing above the fold while the very same session
  scrolled fine in a browser, which does ask. The wheel found no history to move
  and quietly handed the event to the agent instead.

## [0.2.2] - 2026-09-01

### Added
- Pasted images in the Conversation tab render as a clickable thumbnail with a
  full-size preview overlay, instead of a bare "image (not rendered in this
  view)" placeholder. Small images (up to ~3 MB decoded) are relayed inline as
  a data URI from Claude, Codex and pi transcripts alike; larger ones still
  fall back to a placeholder chip rather than repeating a multi-megabyte
  payload on every poll of the session.

### Fixed
- The web sidebar's workspace groups now carry a folder icon, and session
  rows sit visibly indented inside their group's rail instead of flush
  against the group header.
- The session detail header's title no longer wraps to multiple lines and
  overflows its row: a flex item's default `min-width: auto` was blocking the
  ellipsis rule from ever engaging.
- A Claude reply with no tool calls is now visibly a bubble (a distinct
  background), rather than reading as bare text indistinguishable from the
  pane behind it.
- A letterboxed terminal's spare room reads as a deliberate diagonal stripe
  again; the two stripe colors had drifted close enough to each other to look
  like a flat black dead zone instead.
- The Shell and Agent TUI terminals now render in the app's own monospace
  font stack instead of silently falling back to xterm.js's default, which
  diverged from every other monospace element in the UI.
- The topbar's "Agent Console" title is a link back to the dashboard, the
  Alerts button gained an icon, and on a narrow phone screen Alerts and New
  session collapse to icon-only instead of overlapping each other.

## [0.2.1] - 2026-08-30

### Fixed
- See and answer the blocking dialogs the web UI was blind to. A "trust this
  folder", a tool permission request, an update prompt or a spend-cap notice is
  never written to a transcript, so a session stopped on one reported `idle` with
  no pending decision and every prompt sent to it was swallowed and refused after
  a ten-second wait. Cursor menus -- Claude Code 2.1.251 and pi, which carry no
  digits at all -- are now recognised alongside Codex's numbered ones, and a
  dialog drawn inside a box is recognised too. pi needs this most: it emits no
  extension events whatsoever until its trust dialog is answered, so the screen is
  the only place that dialog exists.
- Answer a cursor menu in two steps: write the arrow keys, read the highlight
  back, and press Enter only once it sits on the option that was asked for. A
  positional answer cannot be checked at parse time -- a label that wraps at the
  window width is indistinguishable from a second option -- so without the
  read-back a miscount would confirm the neighbour of what the user tapped.
- Detection is anchored rather than searched: a menu is a contiguous block of
  option lines directly above its own footer, and evidence from elsewhere on the
  screen no longer counts. An earlier attempt matched any two numbered lines plus
  any line saying "to confirm", which made a stale plan scrolled above a live
  permission dialog outrank the dialog -- answering it then wrote an inert digit
  and a live carriage return, silently approving a tool call nobody chose. Ordinary
  agent output no longer trips it either: `to continue` now needs the key named
  beside it, and `>` and `*` are a blockquote and a bullet rather than selection
  markers.

## [0.2.0] - 2026-08-30

### Added
- Support [pi](https://github.com/earendil-works/pi) as a third provider, on the
  same footing as Codex and Claude Code: its sessions are discovered from
  `~/.pi/agent/sessions` (or `PI_CODING_AGENT_DIR`), listed and grouped by
  workspace, resumed in place, summarised by pi itself, and rendered in the web
  conversation view. `AGENT_CONSOLE_PROVIDERS=pi` and `[providers] pi = [...]`
  work as they do for the other two.
- Report pi progress through a generated pi extension. pi has no hook commands --
  extensions are TypeScript loaded with `-e` -- so the console writes one into its
  state directory and forwards session, prompt, tool, and turn events to
  `agent-console hook pi`. Its child processes are detached, because
  `session_shutdown` fires while pi is exiting and a hook still in pi's process
  group is killed before it can report the session ended. A bridge that cannot be
  written costs the session its live status, not its start.
- Launch pi with `--tui-mode regular`, for the same reason Codex gets
  `--no-alt-screen` and Claude Code gets `CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN`:
  pi's experimental fullscreen mode takes the alternate screen, where neither the
  dashboard nor a browser has any history to scroll back through.
- Resume and create pi sessions through one flag. `pi --session-id <id>` reopens
  the session when the file exists and creates it with that id when it does not,
  so the console's own id stays authoritative and `--name` is only passed when the
  session is new -- a reattach must not overwrite a name set with `/name`.

### Fixed
- Walk the new-session provider field in the direction its arrow points. `< codex >`
  is drawn with an arrow on each side, and with two providers it made no difference
  which one was pressed; with three, Left has to go back.

### Known limitations
- A pi session never reports `waiting`. Codex and Claude Code raise an approval event
  the console turns into a pending decision; pi ships no permission prompts at all,
  so there is nothing to raise. A pi session blocked on its own "trust project
  folder?" dialog therefore reads as idle in the web UI -- answer it from the
  Agent TUI tab, which shows pi's own screen.
- pi status reporting needs a POSIX shell. The generated bridge spawns `sh -c`, so on
  Windows it silently reports nothing and the session runs without live status.
  Codex and Claude Code are unaffected: their own hook runners execute the command.

## [0.1.0] - 2026-08-25

### Added
- Add `agent-console web [--host H] [--port P]`, serving the sessions to a browser
  as a responsive, installable PWA with a token-guarded REST API and a websocket
  that streams the raw PTY to xterm.js.
- Serve the web UI from the dashboard itself: plain `agent-console` now starts the
  TUI and the web server in one process, on one shared `App`, so both surfaces see
  the same sessions, discovery worker and summary worker. The dashboard header and
  help panel carry the address, token included. A port already in use is reported
  there and the dashboard still opens; `--no-web` or `[web] enabled = false` turns
  the server off. `agent-console web` stays for a machine with no TUI attached.
- Authenticate the web UI with HTTP Basic when credentials are configured, via
  `--auth <user>:<password>`, `AGENT_CONSOLE_WEB_AUTH`, or `[web] auth` -- command
  line first, then environment, then config file. Credentials are compared without
  an early exit and never logged. With none configured the historical random URL
  token still applies, so the server is never unauthenticated.
- Configure the bind address and port from the config file and environment as well
  as the command line: `[web] host`/`port`, `AGENT_CONSOLE_WEB_HOST`/`_PORT`, and
  `--host`/`--port`, in that order of precedence. Hostnames resolve (`localhost`),
  and the exposure warning keys off the address actually bound, so `0.0.0.0`, `::`
  and a concrete LAN address all warn.
- Add a web `Shell` tab: login shells running in the session's working directory,
  several per session, switchable and closable, each addressable by URL. They are
  the same daemon terminals the TUI's shell panes use, so a shell opened in either
  place shows up in the other. The old `Terminal` tab is now `Agent TUI`, which is
  what it always was -- the agent's own PTY.
- Bring the TUI's dashboard-level capability to the web UI, re-cut for a browser:
  an alerts inbox in the header (with a real system notification, so an installed
  PWA can tell you a session needs you), a debounced session search, whole-machine
  status counts that double as filters, rename, summary retry, shell output copy
  and "send to agent", a `#/doctor` diagnostics page, and a full-screen toggle for
  the terminal panes with a draggable session-list split.
- Surface a refused write instead of swallowing it: when another surface holds a
  session's input lease, the composer, the decision buttons and both terminal
  sockets now explain who holds it and offer to take it over, then retry.

### Fixed
- Scroll back through a session's earlier output in the web terminal itself -- a wheel on a
  desktop, a drag on a phone. Attaching used to hand the browser a checkpoint, which is one
  screenful, so xterm.js started with an empty scrollback and everything printed before the
  tab opened was simply not there. The first poll of a socket now answers with the rows above
  the screen as well as the screen, taken from one parser at one instant so the two cannot
  overlap or leave a gap, and the browser writes them into its own scrollback ahead of the
  checkpoint. Both the Agent TUI and Shell tabs.
- Let a web terminal actually be scrolled while its agent is printing. xterm renders into a
  real scrolling element and reassigns its scroll position on every write, so a wheel's
  smooth scroll and a finger's momentum were cancelled ten times a second: the Agent TUI tab
  crawled on a desktop and would not move at all on a phone, while the Shell tab -- usually
  sitting at a prompt, printing nothing -- looked fine. Scrolling off the tail now holds the
  arriving output instead of writing it, in order, and releases it when you come back to the
  bottom or press "Jump to latest".
- Keep Claude Code out of the alternate screen, which is what a session's earlier output was
  disappearing into. A program on the alternate screen has no scrollback at all, so the Agent
  TUI tab opened on the current screen with nothing above it and there was nothing to swipe
  back through on a phone; in the dashboard, Claude also turned mouse reporting on there, so
  every wheel notch was handed to the agent to answer instead of scrolling the buffer the
  console already keeps -- which is why scrolling a Claude session felt slow and a Codex one
  did not. Codex has been asked for this with `--no-alt-screen` all along; Claude Code's
  switch is an environment variable, so a spawn can now carry environment as well as
  arguments. An explicit `CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN` of your own is left alone.
- Size a session's PTY to the smallest window looking at it, instead of to whichever one
  attached last. Opening the same session on a phone squashed the desktop it was already
  open on into a narrow column -- and, because resizing a PTY reflows its scrollback, mangled
  the history the desktop was in the middle of reading, which is why the two were reported
  together. Every attached window is now counted as a viewer -- each browser socket, and the
  dashboard's own workspace -- and the terminal is sized to the element-wise minimum of them;
  a window leaving gives the size back. A window with room to spare letterboxes the unused
  area rather than stretching or re-wrapping the agent's output into it, and names the size
  it is showing. A socket that dies without closing cleanly stops counting when its task
  drops, and a viewer whose whole process was killed is forgotten by pid.
- Report a PTY daemon left running by an older build. The daemon owns every running agent's
  terminal, so nothing restarts it behind your back, and its wire format tolerates a version
  gap field by field -- which meant an upgrade degraded in silence: an older daemon answers
  polls without the rows above the screen, so browser terminals opened with no history and
  nothing said why. `agent-console doctor` now asks it for its protocol version and says so.
- Keep the web API answering while the TUI has a session open. A workspace frame used to
  hold the shared `App` lock for as long as the workspace was up, so `/api/*` timed out for
  the entire time anyone was actually using the console. Frames are now stepped, and the part
  of a frame that costs anything -- polling the PTY daemon, parsing output, painting the
  screen -- runs behind that session's own lock instead of the `App`'s. Under an agent
  flooding output, `/api/sessions` goes from mostly 503 to a sub-millisecond median.
- Refuse cross-origin websocket handshakes. `/ws/*` is a full PTY control channel and a
  browser replays cached HTTP Basic credentials on a handshake another page started, so the
  upgrade now requires `Origin` to match `Host`. Clients that send no `Origin` at all --
  curl, websockets libraries, native apps, none of which carry ambient credentials -- are
  unaffected and still have to pass the credential check.

## [0.0.16] - 2026-08-07

### Added
- Add a `make install` target for atomic source-checkout installs.

### Fixed
- Exclude Codex and Claude Code subagents from session discovery and tracking.
- Skip injected `AGENTS.md` instructions when choosing a Codex session title.
- Persist the first real prompt so refreshes and restarts never retitle a session.
- Derive Codex goal-session titles from the embedded user objective instead of the internal context wrapper.
- Ignore image-only placeholders and use accompanying or subsequent text for Codex and Claude session titles.
- Keep Workspace input and rendering responsive while session discovery or Codex metadata reads are slow.
- Preserve terminal text selections while paging through Codex, Claude, and shell scrollback.

## [0.0.15] - 2026-08-07

### Fixed
- Keep Workspace shortcut hints visible on their own footer row while an alert is active.
- Clear alerts when their session recovers or the user opens the affected agent.
- Preserve first-prompt session titles after transcripts grow beyond the bounded head/tail discovery windows.

## [0.0.14] - 2026-08-04

### Fixed
- Fix `claude --resume` failing with "No conversation found" for sessions that entered a git worktree mid-run. Resume now walks up from `session.cwd` to find the ancestor directory matching the session's project root, instead of passing the worktree path to `claude --resume`.

## [0.0.13] - 2026-07-31

### Fixed
- Skip auto-spawning a new shell when toggling focus with no shells open; cycles back to sessions view instead

### CI
- Publish to crates.io from the release workflow

## [0.0.12] - 2026-07-29

### Features
- Select discovery providers with `AGENT_CONSOLE_PROVIDERS` environment variable

### Fixed
- Stop claiming provider keys and mistitling sessions

### Docs
- Lead the README with a recorded demo

### Chore
- Add dual license and crate metadata

## [0.0.11] - 2026-07-27

_(Release preparation — internal cleanup)_

## [0.0.9] - 2026-07-21

### Fixed
- Install signed macOS builds atomically

## [0.0.8] - 2026-07-21

### Fixed
- Align terminal selection with scrollback

## [0.0.7] - 2026-07-20

### CI
- Staple notarized macOS disk images

## [0.0.6] - 2026-07-20

### CI
- Sign macOS builds and harden session resume

## [0.0.5] - 2026-07-19

_(Release preparation)_

## [0.0.4] - 2026-07-19

_(Release preparation)_

## [0.0.3] - 2026-07-18

### CI
- Simplify provider commands

## [0.0.2] - 2026-07-18

### CI
- Add multi-platform release packaging
- Add non-publishing package dry runs

## [0.0.1] - 2026-07-18

Initial release — Agent Console dashboard for Codex and Claude Code sessions.
