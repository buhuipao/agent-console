# Agent Console implementation specification

Status: implementation contract for Agent Console 0.2.1.

Scope is the whole application: discovery, events and status, managed PTYs,
summaries, the terminal dashboard (sections 12 and 13), and the web server
(section 17). Domain terms are defined in [CONTEXT.md](CONTEXT.md), and accepted
architecture decisions live under `docs/adr/`.

This document is intentionally explicit so an implementation agent can execute
it without making product decisions. If code and this document disagree, this
document wins.

## 1. Goal

Build one local terminal application that can:

1. Discover recent persisted Codex, Claude Code, and pi sessions.
2. Show each session's provider, working directory, task summary, activity,
   status, and decisions that need the user.
3. Resume a persisted session in the provider's native terminal UI.
4. Keep sessions launched by Agent Console alive while the user moves between
   the dashboard, agent terminal, and a same-directory shell terminal.
5. Copy recent shell output, or stage it for insertion into the agent's next
   input without submitting that input automatically.
6. Continuously refresh a structured summary without modifying the coding
   conversation.

## 2. Hard boundary

Agent Console cannot attach to the PTY of an arbitrary process that was started
in another Terminal tab. Such a session is discoverable through its persisted
transcript, but entering it starts the provider's supported resume command.

A process is live-attachable only if Agent Console launched it and owns its PTY.

Never open the same provider session concurrently when Agent Console already
knows that its managed child is alive.

## 3. Supported environment

- Windows 10+, macOS, and Unix-like terminals.
- `codex`, `claude`, and/or `pi` available on `PATH`.
- Rust stable with edition 2024.
- No tmux dependency.
- Clipboard integration uses `pbcopy` on macOS, `clip.exe` on Windows, and
  `wl-copy`, `xclip`, or `xsel` on Linux. Clipboard failure is shown in the
  dashboard and never crashes the app.
- Unix uses the detached PTY daemon. Windows uses process-local ConPTY and does
  not promise PTY survival after Agent Console exits.
- `AGENT_CONSOLE_PTY_MODE=local` forces the Windows behavior on Unix: PTYs are
  owned by the running process and die with it. For debugging a daemon fault,
  not for daily use.

## 4. Commands

The binary supports these modes:

```text
agent-console                 Open the dashboard, serving the web UI too.
agent-console web             Serve the web UI alone, with no dashboard.
agent-console hook PROVIDER   Read one hook JSON object from stdin.
agent-console doctor          Check provider binaries and data paths.
```

The dashboard and `web` take `--host`, `--port`, and `--auth USER:PASS`; the
dashboard also takes `--no-web` to open without serving. Each reads
`AGENT_CONSOLE_WEB_HOST`, `_PORT`, `_AUTH`, and `_ENABLED`, then `[web]` in the
config file, in that order of precedence. `--help` and `--version` print and
exit.

The `hook` mode appends one normalized event to the application's event inbox.
It must finish quickly and must not invoke an LLM.

## 5. Data locations

Resolve the application state directory in this order:

1. `AGENT_CONSOLE_STATE_DIR`, when set.
2. `$XDG_STATE_HOME/agent-console`, when set.
3. `$HOME/.local/state/agent-console`.

Files:

```text
state.db                    SQLite session cache, metadata, event cursors/index.
state.json                  One-time legacy migration input only.
maintenance.lock            Shared by dashboards; exclusive during confirmed cleanup.
events/<provider>-<id>.jsonl[.1]  Two bounded hook/event generations.
events/codex-<console id>.link  Thread a new Codex session's hook reported.
summary-schema.json         Schema passed to non-interactive summarizers.
pi-hooks.mts                Generated pi extension bridging its events to `hook pi`.
pty-daemon.sock             Unix only; the detached PTY daemon's control socket.
agent-console.log           Current diagnostics; three rotated generations.
```

SQLite cache replacement is transactional and uses WAL mode. Import a valid
legacy JSON cache once into SQLite. A malformed legacy cache is ignored with a
visible warning and migration is not marked complete until a clean exit.

Hook ingestion appends complete JSONL records and rotates at 256 KiB, retaining
one prior generation. Store a byte offset and prefix fingerprint per source in
SQLite. Index only newly appended complete records; when the source shrinks or
its retained prefix changes, delete that source's indexed rows and rebuild it.
Status reduction and summaries read normalized events from this index.

The state directory and event directory use Unix mode `0700`; state, schema,
event, link, database, diagnostics, and daemon socket files use `0600`. Each event
inbox keeps two 256 KiB generations. Diagnostics rotate at 256 KiB
and retain three prior generations. A panic is recorded before the normal panic
handler runs, while a scope guard always restores raw mode and the alternate
screen during unwinding.

### 5.1 Provider command configuration

Read optional provider commands from `~/.config/agent-console/config.toml`, or
from the path in `AGENT_CONSOLE_CONFIG` when set:

```toml
[providers]
codex = ["proxychains4", "codex"]
claude = ["env", "HTTPS_PROXY=http://127.0.0.1:7890", "claude"]
pi = ["env", "DEEPSEEK_API_KEY=sk-...", "pi"]
```

There is one optional command per provider and no provider-profile layer.
Wrappers, environment launchers, proxies, aliases, and fixed arguments all
belong directly in that provider's argv array. Other runtime settings use
independent tables in the same file:

```toml

[summary]
min_interval_seconds = 30
failure_backoff_seconds = 30
circuit_failures = 3
circuit_cooldown_seconds = 300

[keys.dashboard]
help = ["?"]

[keys.workspace]
focus = ["ctrl-\\"]
dashboard = ["ctrl-q"]
```

For a multi-element value, treat it as an argv array without shell evaluation.
The first element is the executable; remaining elements precede Agent Console's
dynamic provider arguments. For a single safe command name, use it directly if
it resolves to an executable on `PATH`; otherwise invoke it through
`$SHELL -ic '<name> "$@"'` so an interactive-shell alias or function can receive the
dynamic arguments. An absent entry defaults to the provider executable on
`PATH`. An empty array or malformed TOML is a startup error that names the
invalid field. Use the same configured command for native sessions, isolated
same-provider summaries, and `doctor` checks.

Key maps replace defaults action by action. Reject unknown actions, unsupported
key labels, empty action arrays, and duplicate effective sequences before the
TUI starts. Workspace printable-key actions are active only in `FOCUS SESSIONS`;
the same bytes in agent/shell focus are forwarded. Focus, Dashboard, alert, and
new-Shell chords are global. Next-Shell and close-Shell chords are active only
in Shell focus and are forwarded in Agent focus. A chord that stays reachable
while a child owns the focus must avoid the keys Codex and Claude Code bind for
themselves; `ctrl-\`, `ctrl-^`, and `ctrl-q` are the only free ones, so `alert`
and `live_tail` ship unbound and rely on Session-list `a` and ordinary child
input. The input router and all
displayed control hints use the same resolved binding map. The `help` action
opens a three-column panel that lists all effective Dashboard and direct
Workspace bindings, fixed and configurable Session-list controls,
child-viewport controls, and mouse gestures using user-facing action names.
Context footers show the relevant high-frequency subset rather than repeating
the whole panel. Every modal shows its edit/commit/cancel behavior in place;
the configured Help key and `Esc` both close Help. `Esc` closes another modal
but is never a Workspace command while a child has focus.

## 6. Session identity

Use this stable key:

```text
<provider>:<provider-session-id>
```

`provider` is exactly `codex`, `claude`, or `pi`.

Each session record contains:

```text
key
provider
provider_session_id
name
cwd
branch (optional)
transcript_path
transcript_modified_at
status
summary
recent_activity
pending_decisions
pending_shell_injection (optional)
summary_through_fingerprint
summary_updated_at
managed_terminal_state
user_alias (optional)
archived
```

## 7. Discovery

Every provider contributes one adapter: its transcript root, the filter that
recognizes its transcripts, the parser that turns one transcript into a
session, and any provider-specific enrichment. Discovery iterates that table;
it must not branch on the provider anywhere else. Adding, repointing, or
retiring a provider is one table entry.

Provider transcript layouts are undocumented and change with provider releases,
so the table is narrowable at runtime. `AGENT_CONSOLE_PROVIDERS` holds a
comma-separated, case-insensitive allow list of provider labels:

```sh
AGENT_CONSOLE_PROVIDERS=codex agent-console
```

Omitted providers are not scanned, not summarized, and not reported by
`doctor`. An unset, empty, or unrecognized value enables every provider and
records the reason in diagnostics: a typo must never produce a silently empty
dashboard.

### 7.1 Codex

Scan `$CODEX_HOME/sessions`, or `~/.codex/sessions` when `CODEX_HOME` is unset,
for `rollout-*.jsonl` files. Sort by modification time descending and read
transcripts until 50 sessions are found; an ignored transcript does not count
toward the 50. Reuse parsed results while file metadata is unchanged.

Read the first `session_meta.payload` for the transcript's own `id`; fork
transcripts may contain a later copy of the parent's metadata. Read `cwd` from
metadata and turn context. Identify a fork subagent from
`thread_source = "subagent"` or `source.subagent` and exclude it from Sessions,
status tracking, and summary generation. Also exclude a thread that the Codex
app imported from another agent, such as Claude Code. It is a copy of another
agent's session, and every turn id in it starts with `external-import-turn-`.
When a turn with another id appears, the thread was continued in Codex, and it
is listed like any other session. Stream complete records until the
first real user prompt is found, then use only a bounded tail for recent user,
agent, tool, and completion records. The transcript format is an observation
fallback, not a write interface.

When the newest `$CODEX_HOME/state_<version>.sqlite` is readable, enrich the
session with the provider's name, extracted title, first user message, and
preview from its `threads` row. Database enrichment is read-only and optional;
an absent database or incompatible schema must not hide transcript sessions.

Resume command:

```text
codex resume -C <cwd> <provider-session-id>
```

New command:

```text
AGENT_CONSOLE_NEW_SESSION_ID=<console id> codex -C <cwd>
```

Codex chooses its own thread id, and current releases write the transcript only
after the first prompt. Until then the session is listed under the console id.
Codex passes its environment to hooks, so each `SessionStart` hook of that
process for a thread with a transcript writes the thread it is on now to
`events/codex-<console id>.link`: its first thread, or the one `/new`, `/clear`,
or `/resume` moved it to. An ephemeral fork such as `/side` reports a null
transcript and writes nothing. Spawned subagents report `SubagentStart` instead.
When discovery finds the linked transcript, the console moves the terminal,
its shells and the input lease to the thread ID before it publishes the change.
A browser can use that ID while the terminal dashboard is still open. An exited
agent at the destination can be replaced. A live one keeps its terminal and
the link stays available for another attempt. The console removes the link
after the move succeeds. Protocol 4 moves the agent, shells and lease in one
request. With an older daemon the console checks that the destination is empty
before moving the agent and shells separately. A spawned agent never
inherits `AGENT_CONSOLE_NEW_SESSION_ID` from the console's own environment.

This depends on three Codex rules:

- Codex trusts each hook by a hash of its definition. The hook command stays the
  same for every session, so the console id travels in the environment. The
  command contains the console binary's path, so Codex asks for trust again
  after the binary moves.
- The `-c hooks.*` overrides also keep Codex on its embedded app server, so the
  hooks run in the process the console started and see its environment.
- Codex runs hooks by default from 0.124.0, the supported floor. With an older
  Codex, or before the hooks are trusted, a new Codex session stays listed
  twice: under its console id and under its transcript.

If a dashboard closes before the move, the next request to run the thread
checks the daemon for a live terminal with the matching hook link. It reuses
that terminal when available. A link alone cannot identify a running process.
Later hooks may leave unused links in the events directory.

### 7.2 Claude Code

Scan `~/.claude/projects` recursively for top-level UUID `.jsonl` transcript
files. Ignore transcripts below `subagents/`, `agent-*` files, and transcripts
whose records have `isSidechain = true`; exclude them from Sessions, status
tracking, and summary generation. Sort by modification time descending and read
transcripts until 50 sessions are found; an ignored transcript does not count
toward the 50. Reuse parsed results while file metadata is unchanged.

Ignore claude-mem's internal observer sessions, whose first recorded cwd is
`~/.claude-mem/observer-sessions` or a folder inside it; they summarize another
primary session and are not user workspaces.

Stream complete records to reject any sidechain marker and recover the first
real user prompt. Read `sessionId`, `cwd`, `gitBranch`, provider/AI/custom
titles, latest prompts, conversation summaries, tags, PR/MR links, user
messages, assistant messages, and tool results from the bounded transcript
head and tail.

Resume command:

```text
claude --resume <provider-session-id>
```

Run it with process cwd set to the session cwd.

New command:

```text
claude --session-id <new UUID> --name <directory name>
```

Run it with process cwd set to the selected cwd.

### 7.3 pi

Scan `$PI_CODING_AGENT_DIR/sessions`, or `~/.pi/agent/sessions` when the variable
is unset, for `<ISO stamp>_<uuid>.jsonl` transcripts. The stamp is what tells a pi
transcript apart from a Claude one, whose stem is the bare uuid. Sort by
modification time descending and read transcripts until 50 sessions are found; an
ignored transcript does not count toward the 50. Reuse parsed results while file
metadata is unchanged.

Read the session id and `cwd` from the first `session` header line and the display
name from the newest `session_info` entry. pi stores a conversation tree, and
`/tree` can move the leaf back onto an earlier branch; read the file in write order
rather than walking the branch, as the Codex and Claude readers do with their own
transcripts. Take user prompts, assistant text, `toolCall` names, `toolResult`
text, `bashExecution` commands, and compaction and branch summaries as activity. An
assistant message with `stopReason = "error"` marks the session failed and its
`errorMessage` is the activity line.

Resume and new command are the same, because `--session-id` reopens the session
when the file exists and creates it with that id when it does not:

```text
pi --tui-mode regular --session-id <provider-session-id> -e <hook extension>
```

A new session additionally passes `--name <directory name>`. A resume must not, or
it overwrites a name the user set with `/name`. Run it with process cwd set to the
session cwd.

pi has no hook commands. The console writes a pi extension into its state
directory and passes it with `-e`; the extension forwards `session_start`,
`before_agent_start`, `tool_execution_start`, `tool_execution_end`, `user_bash`,
`agent_settled`, and `session_shutdown` to `agent-console hook pi` as the same JSON
hook payload the other providers send. Its child processes are detached:
`session_shutdown` fires while pi is exiting, and a child still in pi's process
group is killed before it can report the session ended. An extension that cannot be
written is recorded in diagnostics and the session starts without it.

### 7.4 Refresh

- Perform discovery on startup.
- Discover at most the 50 most recently modified sessions. Retain managed
  sessions for the current process lifetime. By default, hide archived sessions
  after seven days without transcript activity. `hide_archived_after_days` in
  `config.toml` changes the cutoff; `0` disables it. A search can find hidden
  archived sessions so they can be restored. Unarchived sessions have no age cutoff.
- Refresh transcript metadata every two seconds.
- Preserve selection by stable session key.
- Refresh is automatic; there is no manual refresh key.
- Never start an LLM summary merely because an old session was discovered for
  the first time. Summarize the selected session and sessions whose transcript
  changes after startup.

## 8. Normalized events and deterministic status

Normalized event kinds:

```text
session_started
user_message
agent_message
tool_started
tool_completed
approval_requested
user_input_requested
turn_completed
turn_failed
session_ended
```

Status precedence, highest first:

1. `waiting`: an unresolved approval or user-input request exists.
2. `working`: the managed child is alive and a turn/tool is active.
3. `failed`: the most recent turn failed.
4. `idle`: none of the above.

Transcript modification time alone may mark an unmanaged session as
`recently active`, but it must not claim that the process is attachable.

Approval text and identifiers come directly from provider events. An LLM may
shorten the wording but must not invent decisions or mark them resolved.

## 9. Managed PTYs

Use `portable-pty` to launch agent and shell children. Each selected session can
own one agent terminal and multiple shell terminals:

```text
agent PTY: codex, claude, or pi native TUI
shell PTYs: zero or more $SHELL -l children, each with cwd set to the session cwd
```

The output pump starts immediately and continues while the dashboard is shown.
It stores:

- a VT100 screen snapshot for restoring the visible terminal;
- a bounded plain-text tail for dashboard activity and shell capture;
- child exit status.

Entering a workspace:

1. Reuse the application's alternate screen. Session navigation must never
   reveal or redraw the Dashboard as an intermediate frame.
2. Keep the session list visible on the left. A two-line summary immediately
   below its heading continuously shows working, waiting, idle, and failed
   totals using the Dashboard status colors. Its `Cdx`, `Cla`, and `Pi` labels use
   the same provider colors as the Dashboard, padded to a common width so the
   columns beside them line up.
3. Render the agent PTY in the upper-right pane.
   Launch Codex with `--no-alt-screen` and pi with `--tui-mode regular` so their
   transcripts become retained pane history instead of an application-private
   alternate-screen page.
4. Render up to three shell PTYs side by side in the lower-right pane and all
   shell identities in a list at the far right.
5. Resize each visible child PTY to its pane.
6. Forward raw stdin only to the focused agent or shell. When the session list
   has focus, Up/Down or `j`/`k` changes the selected session and immediately
   rebinds the right side to its latest transcript preview and retained shells
   without starting a provider. That preview carries the title, workspace path,
   branch, the first user prompt, the rolling summary's task/current action/next
   step/first blocker, any stale-summary reason, and the recent transcript. The
   summary lives here rather than in the title, so periodic resummarizing changes
   what the session is doing now without changing what it is. The selected item owns the focus highlight;
   expanded group headings and the `SESSIONS` heading are labels, while folded
   groups remain selectable.
   Enter explicitly starts/resumes and focuses its agent.
7. `Ctrl-\` cycles Agent -> Shell -> Sessions -> Agent, creating the first
   shell when needed. `Ctrl-Q` returns to the Dashboard. `Ctrl-^` adds a Shell
   directly from Agent
   or Shell focus. In Shell focus, `Ctrl-N` selects the next Shell and `Ctrl-X`
   closes it immediately. `Ctrl-N` and
   `Ctrl-X` are forwarded in Agent focus. `Ctrl-O`, `Ctrl-]`, `Shift-End`,
   `Ctrl-T`, `Ctrl-Enter`, `Esc`,
   printable input, unrelated Ctrl keys, Alt keys, and function keys remain
   child input. Modified-key reporting is enabled only while the Agent has
   focus, allowing nested providers to distinguish `Ctrl-Enter` from Enter
   without changing interactive Shell input.
8. Session-list focus is navigation, not a separate command mode. Up/Down or
   `j`/`k` selects sessions or folded groups. Space folds or expands the
   selected workspace or Archived group; `gg`/`G` selects the first/last list row.
   A folded group takes one selectable row and its hidden sessions are skipped.
   Enter expands a folded group or activates the selected Agent; `/` searches
   sessions live; `a` jumps to the next unread alert; `?` opens the effective
   Workspace key-binding panel; `n` opens a new-session dialog using the
   selected workspace; `s` creates a Shell;
   `m` maximizes and focuses the previously selected Shell; `h` starts/resumes,
   maximizes, and focuses the selected Agent. Returning to Session-list focus
   restores the regular Agent/Shell split; `+`/`_`
   resize the shell area; `y` copies its current command block; digits select a
   numbered shell; and `x`
   archives/restores the selected session.
9. Returning to Dashboard forces one redraw; switching sessions inside the
   Workspace does not leave the alternate screen.

Each agent and shell has an independent viewport. `Shift-PageUp` and
`Shift-PageDown` move it through retained history and the pane title displays
the current `SCROLL +N` offset. Ordinary
child input first returns the focused pane to the live tail. A full-screen
agent that enables mouse reporting receives its native clicks. Its native
wheel receives events only at the live tail when no retained outer history can
move; otherwise the wheel scrolls Agent Console's independent viewport. An
ordinary outer drag is reserved for Agent Console selection and copies on
release; no separate copy shortcut is required. The terminal's mouse-reporting
bypass modifier (for example, Option in iTerm2) remains available for
terminal-native text selection followed by the terminal's normal copy command.
A full-screen agent without mouse reporting receives alternate-screen cursor
scroll events, matching terminal-emulator behavior used by Claude Code.

Each outer viewport retains up to 2,000 rows independently of the 128 KiB raw
daemon replay tail. When a Codex-style partial scroll region has outgrown that
raw tail, the daemon checkpoint also carries its retained formatted rows so a
new TUI can reconnect without losing the available viewport history.

The detached PTY daemon owns managed agent and shell children. TUI exit or
crash detaches without terminating them; a later TUI reconnects by stable
session identity and restores retained output. If a client falls behind the
bounded raw-output tail, the daemon sends an authoritative VT screen
checkpoint instead of replaying bytes from the middle of an ANSI control
sequence. Crossing the raw-output bound never terminates or restarts a child;
only an explicit close action terminates a shell.

The persisted managed transcript fingerprint records the transcript version
last associated with a Console-owned Agent. If discovery observes a different
fingerprint, Session preview always shows the new transcript. A live
daemon-owned Agent is authoritative: Dashboard Enter, Workspace Enter, and
direct Agent focus reattach that PTY without restarting it or treating its own
new transcript output as an external conflict. If no live PTY remains,
activation resumes the provider from current history.

## 10. Shell capture and injection

The shell capture is the latest non-empty plain-text output, capped at 200
lines and 16 KiB.

- `s`: create another shell PTY and enter the session workspace.
- the configurable `copy` action sends the shell capture to the platform
  clipboard command.
- the configurable `stage` action stages this exact text for the selected
  agent terminal:

```text

Shell output from <cwd>:
<shell-output>
...
</shell-output>

```

When the user next enters the agent terminal, send the staged text as bracketed
paste after the native UI is ready. Do not send Enter. Clear the staged value
only after a successful PTY write.

## 11. Continuous summary

### 11.1 Separation

Never ask the active coding session to summarize itself. Run an isolated,
non-persistent summarizer process. The coding process must continue if summary
generation fails.

The backend is always `same-provider`:

- Codex session uses `codex exec`.
- Claude session uses `claude --print`.

The environment variable `AGENT_CONSOLE_SUMMARIZER` may be `same-provider` or
`off`. Any other value falls back to `same-provider`. Cross-provider summaries
are forbidden.

### 11.2 Triggering

- Queue the selected session after startup if it has no cached summary.
- Queue a session two seconds after its transcript or normalized event inbox
  changes.
- Coalesce repeated changes for the same session.
- Do not run more than one summarizer process at a time.
- Use a FIFO queue and rotate temporarily ineligible entries so one session or
  provider cannot starve another.
- Do not refresh the same session more often than the configured
  `min_interval_seconds` while it is changing.
- Back off a failing session exponentially from `failure_backoff_seconds`,
  capped after six doublings.
- After `circuit_failures` consecutive failures, stop that provider for
  `circuit_cooldown_seconds`; the other provider remains eligible.
- Manual retry clears that session's throttle/backoff and its provider circuit,
  then inserts the session at the front of the queue.
- Always allow a final refresh after a turn completes.

### 11.3 Input

The prompt contains only:

1. The JSON output contract.
2. The previous structured summary, if any.
3. New normalized events/recent transcript records after the saved
   fingerprint.

Cap prompt input at 48 KiB. Remove terminal control sequences. Do not include
environment variables. Replace common credential assignments and bearer tokens
with `[REDACTED]`.

### 11.4 Output schema

```json
{
  "task": "short task description",
  "status": "working|waiting|idle|failed",
  "progress": ["completed fact"],
  "current_action": "what is happening now",
  "next_step": "likely next concrete action",
  "needs_user": [
    {"id": "provider event id", "question": "decision text"}
  ],
  "blockers": ["current blocker"]
}
```

Model-returned `status` and `needs_user` are advisory. The deterministic reducer
overwrites them before display.

### 11.5 Provider commands

Codex summary command uses an empty neutral working directory:

```text
codex exec --ephemeral --sandbox read-only --ignore-user-config
  --skip-git-repo-check --output-schema <schema-file> <prompt>
```

Claude summary command uses an empty neutral working directory:

```text
claude --safe-mode --print --tools "" --no-session-persistence
  --output-format json --json-schema <schema-json> <prompt>
```

pi summary command uses an empty neutral working directory. It has no schema
flag, so the schema rides in the system prompt and the answer is recovered from
the last stdout line that parses as a JSON object:

```text
pi --print --no-session --no-tools --no-extensions --no-skills
  --no-prompt-templates --no-context-files --no-approve
  --append-system-prompt <schema instruction> <prompt>
```

Pass the prompt as the final argument and give the summarizer no stdin. A
configured Provider Command may wrap the provider in a terminal automation tool
that hands the child a PTY, and a PTY stdin never delivers a piped prompt, so a
stdin prompt fails or hangs for every such user. Drain stdout and stderr
concurrently while the child runs; a wrapper merges the provider's own chrome
into both, and either one can exceed its pipe buffer.

Recover the summary from the last line of the captured stream that is a JSON
object, after removing ANSI sequences. A wrapper also surfaces provider banners,
warnings, token counts, and cursor escapes, so the stream is not JSON on its own.
Save the previous summary on timeout, non-zero exit, missing JSON, or schema
mismatch. Display the error as `summary stale: <short reason>` and record it in
the rotating diagnostics log, because most sessions never reach a status that
shows the error on screen.

## 12. Dashboard interaction

```text
Up/Down or j/k   Select a session
Space            Fold / expand the selected workspace or Archived group
gg / G           Select the first / last list row
Enter            Open workspace focused on the selected agent
s                Add shell and open workspace focused on it
n                Open new-session dialog
a                Jump to the next unread waiting/failed alert
r                Retry the selected session's summary, clearing backoff
/                Search sessions by metadata, provider, workspace, or status
e                Rename the selected session
x                Archive the selected session, or restore an archived one
?                 Open the effective key-binding panel
q or Esc         Quit (Esc closes a dialog first)
Ctrl-\ / Ctrl-Q  Focus cycle / Dashboard (all Workspace modes)
Ctrl-^            Add and focus a Shell (Agent or Shell focus)
Ctrl-N/X         Next / close Shell (Shell focus only; forwarded in Agent)
j/k or Up/Down   Select session (FOCUS SESSIONS only)
Space            Fold / expand group (FOCUS SESSIONS only)
gg / G           First / last list row (FOCUS SESSIONS only)
/                 Search sessions (FOCUS SESSIONS only)
e                Rename session (FOCUS SESSIONS only)
a                Jump to next unread alert (FOCUS SESSIONS only)
?                 Open Workspace key-binding panel (FOCUS SESSIONS only)
n/s              New session / add Shell (FOCUS SESSIONS only)
1..9             Select shell (FOCUS SESSIONS only)
m                Maximize and focus last-selected Shell (FOCUS SESSIONS only)
h                Maximize and focus selected Agent (FOCUS SESSIONS only)
+/_              Resize shell area (FOCUS SESSIONS only)
y/x              Copy command block / archive session (FOCUS SESSIONS only)
```

There is no command menu. Press `t` only as the contextual response to a
session-lease conflict that offers force takeover. Discovery is automatic.
Manual refresh, pinning, per-session summary
enable/disable, and separate provider/status/workspace cycling filters are not
part of the interaction model. Live search covers those metadata dimensions.

Folding is shared by the Dashboard and Workspace session lists for the life of
the console. Expanded group headings remain labels; a folded workspace or
Archived group is one navigation target. Workspace headings stay bold cyan
when folded; selected folded rows use a dark background to keep the cyan text
readable.
Space or Enter expands it. Session actions such as
rename or archive require an expanded session. Archived sessions stay in the
separate Archived group, which folds independently of the active workspaces.
Selecting any archived session and pressing Space folds the whole Archived
group. Search and refresh preserve its fold state; an alert expands the group
containing its session. List jumps follow the current search and fold state;
empty lists ignore them. `gg` accepts consecutive presses or one input batch;
another key cancels a pending `g`. Agent, Shell, and dialog input is unchanged.

Each shell has a user-visible name. Shells that exit remain as panes with their
exit status until explicitly closed. The Workspace records a capture boundary
whenever Enter submits input to a shell; copy/stage operations use output after
that boundary, with the bounded raw tail as the pre-command fallback.

A notification is created only when a background session transitions into
`waiting` or `failed`; repeated refreshes do not duplicate it. The alert shows
the session task and pending decision or failure reason.

The left list is grouped by exact workspace path. Each session row shows its
provider, status/age, and title. The title is the session's first text prompt,
excluding provider-injected setup records such as `# AGENTS.md instructions`
and `# AGENTS.md instructions for <directory>`, and falls back to branch or a
short session ID. Titles cached under older parsing rules are re-derived once,
preserving user aliases and archive state. It never follows the latest
prompt or the rolling summary, so a session keeps one stable identity for its
whole life, including discovery refreshes and application restarts; slash
commands or shell echoes cannot rename it. The right side begins with a
full-width selected-session focus
panel: full title, `NEEDS YOU`/`BLOCKER`/`NOW`/`LAST` priority, next step, and
full workspace context. Below it is an adaptive session-card grid with no more
than three cards per row. Card titles stay short (provider/status/age/shells),
while a bright body `TASK` row carries the identity. The priority row always
has deterministic fallback text, including failed sessions without a generated
blocker. Red/yellow/green borders retain failed/waiting/working meaning. The
selected card keeps a background and marker so selection remains visible when
the grid scrolls.

Search matches user alias, provider session name, generated title, first and
latest user prompts, conversation summary, Claude tag and PR/MR metadata,
workspace name, full cwd, branch, provider session ID, provider, status, and
active/archived state. Search is available from Dashboard and from the focused
Workspace Sessions list. It filters the session list after every typed
character or Backspace; the search UI explicitly labels live filtering, Enter
fixing the current query without remounting the Workspace, and Esc restoring
the query and selection from before search opened. The Dashboard session list
responds to the mouse wheel. In Workspace, the mouse wheel scrolls the
independent agent or shell viewport under the pointer using either SGR or
legacy X10 mouse input.
Aliases and archive state are persistent user metadata. Archive moves a
session into one dimmed `Archived` group after all active workspace groups.
Visible archived sessions remain selectable while their group is expanded,
and `x` restores them to their workspace group. Archiving with `x` moves
focus to the session above it, or to the session below when nothing is above, so
focus stays near where it was instead of following the session into Archived. Search includes old archived
sessions hidden by the configured age cutoff. The alias always takes display
precedence over generated summary text.
Browser archive and restore actions address sessions by key, independently of
terminal folding and search. They preserve the terminal's current selection
unless it must move to a visible row.

`agent-console prune-archived [--days N | --all] [--dry-run]` explicitly deletes archived
sessions older than N days (default 7, independent of the display cutoff), or every
archived session with `--all`, on
macOS and Linux. Preview a table of sessions (ID, workspace, title, last activity) first;
deletion requires a terminal and the exact typed phrase `DELETE <count> ARCHIVED
SESSIONS`. An empty or different response cancels. There is no unattended
confirmation flag. Cleanup holds an exclusive maintenance lock, so dashboards
and web servers must be closed. Open managed sessions are skipped and an open
external provider process prevents deletion. Recheck archive membership,
activity and file fingerprints after confirmation. Remove the selected provider
transcripts and Claude session artifacts, matching rows in Codex's versioned
state/history/goals/queue/memories databases, provider history/index entries,
and console cache, legacy cache and event records. Shared file edits use a lock,
check for intervening writes and replace atomically; SQLite edits are transactional
per database. Errors stop cleanup; already completed removals are reported.

Each card compactly shows task, priority detail, workspace/branch, next
step, status, activity age, and open-shell count. Selection changes update both
the focus panel and highlighted overview card in the same frame.

The footer uses readable textual keycaps such as `[Enter]`; never render
dark-on-dark filled rectangles.

## 13. New-session dialog

The dialog has two fields in focus order:

1. provider: cycle with Right or `l` and back with Left or `h`, values `codex`,
   `claude`, and `pi`;
2. workspace: editable text, initialized to the dashboard startup directory.

Shift-Tab is the sole field-switching key and toggles between provider and
workspace. Focusing workspace selects the whole initial value. The first typed
or pasted character replaces it; Backspace/Delete clears it. Store a
Unicode-scalar caret position. Left/Right moves one character, Home/End jumps
to the start or end, typed input inserts at the caret, Backspace removes the
preceding character, and Delete removes the following character. Render a
visible caret and a horizontally cropped long path with ellipses while keeping
the caret in view.
While editing, enumerate matching filesystem directories only. Up/Down changes
the candidate. Tab accepts the selected candidate with a trailing separator
and keeps the workspace field active for child-directory completion. Tab has no
field-switching behavior. Right remains a caret key. Preserve a leading `~/` in
displayed completions. Enter validates that cwd is a directory, creates the
provider session, closes the dialog, selects the session, and immediately
enters its native terminal.
Validation errors stay in the dialog. Guidance on the last row changes with
the active field/completion state and always exposes field movement, editing or
completion, Enter, and Esc. The search and alias dialogs similarly expose live
filter/apply and cancel behavior.

### 13.1 Blocking provider dialogs

A dialog is never written to a transcript, so a session stopped on one is
indistinguishable from an idle one unless the visible screen is read.

Report a blocking prompt only for a *contiguous block of option lines directly
above its own footer*: at most two blank lines may separate the block from the
footer, and the block ends at the first blank line above it. Evidence gathered
from anywhere else on the screen does not count. Anchoring is load-bearing --
without it a stale numbered list scrolled above a live dialog outranks the dialog,
and answering then confirms whatever the agent has highlighted.

A footer names the key to press: `to confirm`, `to select`, `to cancel`, or
`to continue` when the same line also says `press` or `enter`. `to continue`
alone is ordinary prose.

Two shapes, tried in this order:

- **Numbered** (Codex): each line carries its own digit. Answer by writing that
  digit and a carriage return.
- **Cursor** (Claude Code 2.1.251+, pi): no digits; exactly one line carries a
  selection marker and the siblings align at its label column. Number them by
  position and report which is marked. A line at any other position continues the
  option above it — pi wraps an option's path onto its own line at a *shallower*
  indent, so indentation cannot distinguish a wrap from a sibling.

Selection markers are `❯`, `›`, and `→` only. A numbered option may additionally
carry `>` or `*`, because there the digit does the work; treating those as cursor
markers turns a markdown bullet list into a menu.

Strip a box border from both ends of a line before parsing, so a framed dialog
parses like a bare one.

Answer a cursor menu in two steps: write the arrow keys, read the screen back,
and write the carriage return only once the marked label equals the requested one.
Give up after three seconds without confirming. A positional answer cannot be
verified at parse time — a label that wraps at the viewport width looks exactly
like a sibling option — so the read-back is what prevents confirming the wrong row.

A dialog that is reported also blocks `/prompt`, which reports the question rather
than typing into it.

pi emits no extension events at all while its trust dialog is up, so for pi the
screen is the only place a blocking dialog exists.

## 14. Failure behavior

- Missing one provider: show its doctor error; continue with the others.
- Missing transcript directory: treat as zero sessions.
- Missing cwd: show session as unavailable; Enter reports an error.
- Child spawn failure: return to dashboard with an error banner.
- Summarizer failure: keep old summary and mark it stale.
- Malformed transcript line: skip the line.
- All background thread failures are converted to visible messages; no panic in
  the terminal cleanup path.

On the first managed Codex launch, Codex may show its built-in hook trust page.
The user reviews the generated `agent-console hook codex` commands and
chooses `Trust all and continue`. This is an official safety step, not a
manual configuration-file edit. Codex asks again after the console binary
moves, because the hook command contains its path. Until trusted, transcript
discovery continues to work, but live Codex approval events are unavailable, and
a new Codex session is listed twice: under its console id and under its
transcript.

## 15. Verification

Automated tests must cover:

1. Codex, Claude, and pi transcript discovery from fixtures.
2. Stable identity and refresh preserving selection.
3. Deterministic status precedence.
4. Summary rolling prompt, redaction, output validation, and status override.
5. Summary backend command construction.
6. PTY process output capture, input, detach-independent lifetime, and exit.
7. Shell capture bounds and staged bracketed paste.
8. State persistence round trip and malformed-state recovery.
9. Ratatui rendering at 80x24 and 160x50 without panic.
10. Doctor behavior with fake and missing provider binaries, supported-version
    policy, resume/hook/summary help contracts, clipboard, state permissions,
    hook ingress/index, and daemon health.
11. A provider contract matrix at every supported floor and current real local
    `--version`/`--help` smoke checks without model invocation.
12. A published macOS archive is extracted onto a fresh inode, signature
    verified, quarantined, launched, and exercised through the documented
    atomic install/upgrade path. Directly overwriting an already launched
    signed inode is unsupported because macOS can retain its old signature
    cache and kill the replacement.
13. Web settings precedence, both authentication modes and their constant-time
    comparison, cross-origin websocket refusal, asset content types and cache
    policy, route wiring behind the credential and App-lock checks, transcript
    paging with cursor recovery, and blocking-dialog parsing with the two-step
    cursor answer.
14. Workspace and Archived folding, navigation through folded rows, and
    split/batched `gg` and `G`, including child input and modified keys. Run
    `cargo build --locked` and `expect tests/e2e/session_list_controls.exp` for
    the terminal regression.

Manual smoke test:

1. Start the dashboard in a real terminal.
2. Confirm real recent Codex/Claude/pi sessions appear.
3. Resume one session and return with `Ctrl-Q`.
4. Add multiple shells, switch focus, run `pwd`, close one, and return.
5. Copy and stage output from the selected shell.
6. Re-enter the agent and confirm staged text is present but not submitted.
7. Confirm summary refresh does not add a message to the coding conversation.

## 16. Completion criteria

The implementation is complete only when all automated tests pass, `cargo fmt
--check` and `cargo clippy -- -D warnings` pass, both installed providers pass
`doctor`, and the dashboard smoke test can start and exit without corrupting the
terminal.

## 17. Web server

The dashboard and the browser are two surfaces over one `App`. Everything in
sections 6 to 11 is shared; this section is the surface.

### 17.1 Process models

Two, differing only in who advances the runtime:

- **Embedded.** The dashboard binds and serves on its own `App`, on a thread of
  its own. It starts no ticker: the dashboard already ticks. Binding happens on
  the caller's thread before the terminal is taken over, so a port conflict is
  an ordinary error the dashboard reports and carries on from.
- **`agent-console web`.** This process owns the only `App`, and a 100 ms tick
  thread mirroring the TUI event loop drives discovery, event polling, and
  summaries. Selected-session notification suppression is off: this process has
  no screen, so suppressing for `selected` would drop alerts nobody saw.

One `App` behind one mutex. A request never blocks on it for longer than
400 ms, retrying every 20 ms; past that it answers `503` and names the remedy
(return the workspace to the dashboard, or run `agent-console web` as its own
process). A poisoned mutex is `500`. Blocking instead would park one worker per
request and wedge the server, static shell included, while a dashboard holds a
workspace attached.

### 17.2 Binding and exposure

`host` resolves through `ToSocketAddrs`, so `localhost` is as valid as a
literal; when a name resolves to both families the IPv4 address wins, because
IPv6-only binding would refuse the `http://127.0.0.1:<port>` the console prints.
Defaults are `127.0.0.1:7878`.

A non-loopback bind warns on stderr and is reported to the dashboard as
`exposed`, which shows it on screen: the terminal is taken over immediately and
the stderr line scrolls away. There is no built-in TLS. Anything past the
credential check has full PTY access, so a non-loopback deployment belongs
behind a trusted TLS reverse proxy.

### 17.3 Authentication

Chosen once at startup, never mixed. The server is never unauthenticated.

- **Basic**, whenever credentials resolve from `--auth`,
  `AGENT_CONSOLE_WEB_AUTH`, or `[web] auth`. The browser draws its own
  credential prompt, so the app ships no login form. A `401` carries
  `WWW-Authenticate: Basic`.
- **Token**, otherwise: a per-process UUID, accepted from `?token=`, an
  `Authorization: Bearer` header, or a `token` cookie.

Secrets compare byte-for-byte with no early exit, and both halves of a Basic
credential are always compared, so a wrong user answers no faster than a wrong
password. Length is compared first and is not constant time, which leaks the
length of the expected secret rather than its content.

A Basic-authenticated response sets `agent-console-session`, a per-process
secret, `Path=/; HttpOnly; SameSite=Strict` and deliberately not `Secure`
because there is no TLS to require. The `WebSocket` constructor cannot set an
`Authorization` header, so the handshake depends on the browser sending
something; the cookie is what makes that this code's decision rather than the
browser's. It is issued only to a request that already proved the password, and
only when it did not already present the cookie.

`GET /api/health` and the static shell are the only unauthenticated routes: the
page has to load before it can tell the user which mode it is looking at.

### 17.4 Cross-origin refusal

`/ws/*` is a PTY control channel, and a browser attaches cached Basic
credentials to a handshake another page started. Credentials therefore answer
the wrong question on their own, and the handshake is additionally checked for
being same-origin.

Compare `Origin` against `Host`, case-insensitively, never against the
configured bind address: one server answers to several names, and a page's
`Origin` is the authority it puts in `Host`. Strip `http://` or `https://` only;
the scheme is excluded so a TLS-terminating proxy still matches. The port is
included, because a different port is a different origin.

A handshake with **no** `Origin` proceeds. RFC 6455 requires a browser to send
one, so its absence means curl or a native client, neither of which carries
ambient credentials. `null` and any non-HTTP origin are refused with `403`.

The check is a layer, not a line in the handler, so it decides before any
extractor runs.

### 17.5 Static shell

The whole PWA — HTML, CSS, JS, `manifest.webmanifest`, service worker, icons,
vendored xterm.js — is embedded in the binary. An unknown path falls back to
`index.html` so the shell always loads. `.webmanifest` is served as
`application/manifest+json`.

Shell files are `no-cache`: a rebuilt binary changes their bytes but not their
URLs, so a cached copy would outlive an upgrade and the service worker would
refresh itself out of it. Only `vendor/` and `icons/`, which change when their
pinned version does, are cached (`max-age=3600`).

### 17.6 HTTP surface

Every route below requires the active credential and the App-lock check, in
that order, except `/api/health`. The two `/ws/` routes additionally pass the
origin check of section 17.4.

```text
GET    /api/health                                  public; {ok, version, auth}
GET    /api/sessions?q=                             workspaces, counts, unread
POST   /api/sessions                                {agent, cwd} -> session
POST   /api/sessions/{key}/archive                  toggle archived
DELETE /api/sessions/{key}                          terminate agent; 204
GET    /api/sessions/{key}/messages?after|before&limit
POST   /api/sessions/{key}/prompt                   {text}
POST   /api/sessions/{key}/interrupt
GET    /api/sessions/{key}/prompt-status            {accepts_input, prompt}
POST   /api/sessions/{key}/answer                   {option}
PUT    /api/sessions/{key}/alias                    rename
POST   /api/sessions/{key}/summary/retry            re-queue at the front
POST   /api/sessions/{key}/lease                    {force} -> {granted, holder}
GET    /api/sessions/{key}/shells                   adopts others' shells too
POST   /api/sessions/{key}/shells                   new shell in the session cwd
DELETE /api/sessions/{key}/shells/{id}              204
GET    /api/sessions/{key}/shells/{id}/capture      retained output, as text
POST   /api/sessions/{key}/shells/{id}/stage        paste it into the composer
GET    /api/notifications                           pure read
POST   /api/notifications/read-all
POST   /api/notifications/{id}/read
GET    /api/doctor                                  the doctor report as JSON
GET    /api/fs/complete?path=                       directory completion
GET    /ws/sessions/{key}                           agent PTY
GET    /ws/sessions/{key}/shells/{id}               shell PTY
```

A server has several clients at once, so every TUI binding that acts on "the
selected session" is re-cut here as a route that names its own key, and every
modal that rewrites shared state is re-cut as a per-request argument. Search is
`?q=`, using the TUI's matching rules and none of its state. Creating a session
restores `app.dialog` and archiving restores `app.selected` afterwards, so a
browser never moves a dashboard's cursor or opens a modal on its screen.

Alerts are data rather than a mode. `GET` changes nothing, entries keep their
place and their stable `id` after being read, and the shared read flag moves
only through the explicit, idempotent mark-read routes — so one client polling
cannot swallow an alert for the others, while acknowledging in the browser still
clears the TUI badge.

`GET /api/doctor` runs on a blocking task, spawns provider binaries, and answers
`200` even when checks fail: a failing check is the payload. Only being unable
to run the checks at all is `500`.

### 17.7 Session list

After a Codex session gets its permanent ID, the session list includes its
`previous_key` for this server process. An open browser follows the new ID
without adding a history entry. Messages and terminal input already in flight
under the old ID reach the same session.

Sessions are grouped by exact working directory, workspaces ordered by their
most recently active session and sessions within one by recency. The four status
counts are computed over every session rather than the filtered subset:
filtering narrows one client's view, and the counts answer what is happening on
the machine. The normalized query is echoed so a client can tell a stale
response from a current one.

### 17.8 Conversation

Transcripts are append-only JSONL and routinely hundreds of megabytes, so no
page parses from byte 0. Each page carries an opaque cursor at both edges
(`v1.<byte offset>`), and a follow-up seeks straight to one and parses a bounded
window: 2 MiB normally, 16 MiB on the retry a single multi-megabyte base64 line
forces. A forward cursor more than 16 MiB behind falls back to a tail window.

`after` and `before` select opposite directions and are rejected together
(`400`). Neither reads the tail, because the bottom of a conversation is what
anyone wants first. Messages are always ordered oldest to newest whichever
direction the page was read in. `limit` defaults to 50 and clamps to 1..=500.
`has_more` is set only when `limit` cut the page short, never merely because the
file ends mid-line, which would spin a client looping on it. An unparseable or
stale cursor falls back to the tail rather than failing. A session with no
transcript is an empty page, not an error.

A message is `{id, role, ts, blocks}` with `role` one of `user`, `assistant`,
`system`, and each block tagged by `type`: `text`, `thinking`, `tool_use`,
`tool_result`, `image`. Injected instruction payloads are stripped, a typed
slash command is rendered as the user would recognise it, and a message left
with no blocks is dropped. Tool commands and tool output cap at 2 000
characters, conversation prose at 20 000, each marking the cut and reporting the
original size — the browser never has to defend itself against a 50 MB field.

### 17.9 Terminal websockets

A socket is a raw byte relay. No vt100 parsing happens server-side, and reads go
through `poll_raw` with the socket's own offset — never `sync()`, which would
advance the parser and offset the TUI and every other reader render from.

Handshake `?cols=`/`?rows=` default to 80x24. Server frames:

```text
binary                                    raw PTY bytes
{"type":"size","cols":C,"rows":R}         before any output, and on every change
{"type":"scrollback","text":"..."}        first poll only; rows above the screen
{"type":"exit","detail":"..."}            the process is gone; the socket closes
{"type":"lease_denied","detail":"..."}    a write was refused; once per change
```

Client frames are keystrokes as binary, or text that is
`{"type":"resize","cols":C,"rows":R}` when it parses as one and keystrokes
otherwise.

Every socket is registered as a viewer for exactly as long as it is open, and
the PTY runs at the smallest viewport of all of them, so a phone joining a
desktop never squashes the desktop and the browser letterboxes the columns the
PTY is not using instead of reflowing the agent's output. Deregistration is a
`Drop`, because a socket that dies without a close frame leaves by an error
path, and a viewer nobody removes would pin the terminal to that window's size
forever.

Scrollback is a text frame rather than more bytes: the receiver pads it out to
its own viewport height before the checkpoint repaints over it, and only the
browser knows that height.

Polling is every 50 ms. A tick lost to the dashboard holding the App lock is
skipped and resumes from the same offset; the first-poll snapshot flag stays set
until a poll gets through, so a busy tick does not cost the connection its
scrollback. A write waits up to 300 ms instead, because a keystroke has nowhere
to go — and stays short, because queueing keystrokes for minutes would replay
them into a terminal long after whoever typed them gave up.

### 17.10 Driving an agent without a terminal

The web UI renders no PTY, but the agents underneath it speak only PTY. Reading
the screen is done through this layer's own `vt100` parser per session, fed from
`poll_raw` with its own offset and retaining no scrollback. Reusing the
terminal's parser would corrupt what the TUI and the socket render and make the
read race them; an earlier revision did exactly that and produced a screen
signal that flapped.

Opening Conversation reads the transcript and checks for a blocking dialog.
`GET /prompt-status` only reads a running terminal. For a known session without
a running terminal it reports `accepts_input: false` and `prompt: null`.
Sending a prompt or opening Agent TUI connects to the session's terminal and
can start the agent if needed.

A prompt is a bracketed paste followed by a separate carriage return.

1. Wait up to 20 s, polling every 50 ms, for bracketed paste to be on with no
   dialog detected (section 13.1).
2. Write the paste, which carries no carriage return of its own.
3. Look for a distinctive 24-character slice of the prompt on screen, eight
   times at 400 ms. Re-send the paste up to three times, and only while no trace
   of the text is on screen.
4. Re-read the screen immediately before Enter. Any dialog now up means the
   prompt is not ours to submit.

Splitting paste from submit is load-bearing: a carriage return riding along with
the paste is delivered whether or not the agent was ready, and answers whatever
dialog happens to be up. Sending them together is how a "trust this folder"
prompt was silently accepted and the prompt discarded. A prompt that never
appears is `409` naming the Terminal tab, rather than a silent duplicate.

An interrupt is `ESC`. Shell capture reads the retained output through
`poll_raw` and decodes it with the same `pty::plain_text` the TUI uses, so both
surfaces produce the same text without sharing mutable state. Staging pastes
immediately rather than setting `pending_shell_injection`, because a browser has
no later "enter the agent" moment for a staged string to be consumed at.

Failures map to status codes a frontend can act on without reading prose:

```text
404  no such session or shell
409  starting up, blocked on a dialog, empty capture, or a missing cwd
423  another surface holds the input lease
500  the terminal failed
```

### 17.11 Input lease

The embedded server shares its dashboard's input lease. A separate web server
needs permission to take over while another console holds the lease.
`POST /api/sessions/{key}/lease` is the takeover, on its own.

A denial is `200`, not an error: asking is legitimate and the answer — the
holder's pid, instance id, and start time — is the payload. The frontend posts
`force: false`, and on `granted: false` offers a button posting `force: true`.

The claim is never released. The daemon treats a lease as stale once its owner
has not revalidated for half a second and the web server never revalidates, so a
TUI takes the session back by opening it: no forcing, no cleanup call, and no
way for a closed browser tab to lock a session out.
