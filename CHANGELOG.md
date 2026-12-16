# Changelog

Notable changes, newest first. Downloads for each release are on the
[releases page](https://github.com/CloudDown/student-mcp/releases).

## Unreleased

- **Adaptive document limits controlled through the assistant.** Document
  downloads and Office conversion now use automatic profiles derived from
  available memory, with conservative 24 MiB defaults when memory cannot be
  detected. `student_resources` lets the assistant inspect these values or
  propose bounded changes to document size, cache budget and concurrent file
  reads. Proposals are valid for five minutes, change nothing until confirmed
  by a separate call after explicit student approval, and never expose accounts
  or credentials. There is no new settings page in the local interface.

## 0.8.6 — 2026-11-21

- **More local assistants.** Automatic setup now covers Hermes Agent / Desktop,
  Google Antigravity, Command Code, Kilo Code CLI, Kimi Code CLI, OpenClaw, Ori
  (OpenRouter), MiniMax Code, DeepSeek Harness, Muse Code and Freebuff, and
  Cursor and Kiro also handle their CLI configuration. Hermes and DeepSeek
  Harness use native YAML, edited in place without reserializing the file. Each
  client keeps its own MCP key spelling (`mcp.servers`, `mcp_servers`, `mcp`),
  detects `KIMI_CODE_HOME`, `ORI_MCP_CONFIG` and MiniMax locations, and refuses
  ambiguous or included configurations (OpenClaw `$include`, Muse without
  `schema_version: 1` or with two MCP keys, YAML duplicates and merge keys)
  instead of guessing. The setup still merges only `student-mcp`, keeps other
  servers and backs the file up.

- **Setup videos play through.** Each recorded step plays once and the guide
  advances to the next part with a short cross-fade, rather than looping the
  same clip. Reduced motion keeps the clip paused with manual controls, and the
  enlarged view can still be opened by keyboard.

- **The interface language is remembered.** Choosing a language is saved in the
  settings file, so a restart on a new port—where the previous page origin and
  its `localStorage` are gone—keeps the same language. A failed save shows an
  error instead of silently reverting.

- **Brightspace and Omnivox benchmark.** `benchmark/run.py` can now grade a
  private, independently verified reference file against read-only tool
  responses for these two portals (enrolments, documents, pages, deadlines and
  grades), with shared checks, offline regression tests and example references.
  No result is committed and no school data is written.

## 0.8.5 — 2026-11-16

- **XDG file locations.** Settings moved to `~/.config/student-mcp/config.json`
  (`$XDG_CONFIG_HOME` is honoured), the private index, browser profiles and file
  links to `~/.local/share/student-mcp/`, and both logs to
  `~/.local/state/student-mcp/`. Windows uses `%APPDATA%` and `%LOCALAPPDATA%`.
  On first start the old `~/.student-mcp.*` files are moved into place once, and an
  existing destination is never overwritten. `STUDENT_MCP_CONFIG_FILE` still selects
  one explicit config file and keeps every side file in that directory.

- **Clearer escape-hatch names.** The three low-level Moodle tools now follow the
  same `moodle_*` naming as every other tool: `moodle_api_call` (was `ws_call`),
  `moodle_api_functions` (was `ws_discover`) and `moodle_api_schema` (was
  `ws_schema`). The parameter is `function` instead of `name`, which collided with
  the tool name. The old tool names and the old `name` argument are still accepted,
  so a conversation whose client cached the previous tool list keeps working. The
  descriptions now state when to prefer a dedicated tool, what `moodle_api_schema`
  does and does not know, and that `moodle_api_call` can change school data.

- **File links survive restarts.** Temporary `/s/...` links are saved in the
  private data folder (`~/.local/share/student-mcp/links/` by default on Linux
  and macOS; `%LOCALAPPDATA%\student-mcp\links\` on Windows) and restored at
  startup. Restarting or updating no longer breaks a link before its deadline.
  Expired, orphaned, symlinked or oversized entries are removed instead of
  served; the 128-link / 24 MiB bounds still apply.

- **Assistant setup videos.** The web setup guide now shows recorded menu, server
  configuration and first-chat steps for ChatGPT, Claude, Gemini and Grok, with
  previous/next controls, reduced-motion support and an enlarged video view.

## 0.8.4 — 2026-11-12

- **Assignment id tolerance.** `moodle_assignment_status` accepts a course module
  id (`cmid`) as well as the assignment instance id. If Moodle rejects the value as
  `invalidrecord`, the server resolves it with
  `core_course_get_course_module`. Non-assignment modules and unknown ids now get
  a clear explanation instead of the raw Moodle error. The parameter description
  states which id to use.
- **Query with full course detail.** `moodle_course_content detail=full` accepts
  `query` and returns the complete text of the matching activities/sections in
  the same call, with pagination. No second call is required.
- **Configurable file-link lifetime.** Temporary `/s/...` links now last 24 hours
  by default. Set `link_ttl_hours` in the config (1–168) to change it; responses
  report `expiresInSeconds`/`expiresInMinutes`.
- **Local activity log.** `~/.student-mcp.activity.log` records MCP tool names,
  argument keys, timings, payload sizes, Moodle Web Service calls and file
  deliveries without content, file bytes or tokens. `student-mcp logs [--mcp]
  [--follow]` prints it. `~/.student-mcp.mcp.log` still records inbound requests.
- **Lighter assignment status.** `moodle_assignments` queries submission status
  only for open assignments and those due within 14 days by default, with a
  3-minute cache and a 10-second budget. `full_status=true` requests every status.
  `statusesMissing` lists omitted entries and how to obtain them.

## 0.8.3 — 2026-11-12

### Added

- **Subsections.** `moodle_course_content` nests `mod_subsection` (Moodle 4.3+)
  delegated sections under their parent activity, and search/detail/read traverse
  them instead of returning an empty section.
- **Real group filtering.** `group_only` now uses Moodle's own `uservisible` and
  availability group/grouping conditions, via the student's Moodle groups. Group
  names are no longer used to guess membership.
- **Section on resources.** `moodle_resources` includes each resource's
  `sectionid` and section name, including activities inside a subsection.
- **Expired deadlines.** `moodle_deadlines include_expired=true` returns items
  already due inside the same day window.
- **PDF search notice.** Search coverage says explicitly that PDF contents are
  not searched and no PDF text cache is consulted.

### Changed

- **Grade weights.** `moodle_grades` falls back to the Moodle user report table
  when grade items omit weights, reports `weightsSource`, and states when Moodle
  provides no weights instead of returning unexplained nulls.
- **Assignment status.** `moodle_assignments` fills `submissionStatus` (bounded
  to 60 status checks); `moodle_assignment_status` derives a coherent `status`,
  `timeSubmitted` (only for submitted attempts), `canSubmit` and
  `canSubmitReason` from Moodle's booleans.
- `moodle_course_content` accepts `sectionid` in overview mode.
- A bulk `courseids` argument is no longer reported as a missing `courseid`.

### Notes

- `ws_call` remains the only write tool.
- Group filtering reports what Moodle marks visible; it never infers access from
  section names.

## 0.8.2 — 2026-11-12

Continuous numbering with the earlier 0.8.x releases. The `v1.2.0` tag and
release were withdrawn: this is 0.8.2, and `0.8.1` and older tags are unchanged.

### Added

- **Bounded course navigation.** `moodle_course_content` (`detail=overview`)
  returns at most 6 sections per page, 8 activities per section and 6 files per
  activity, with `nextPage`, `moduleCount`/`fileCount` and explicit `truncated`
  flags instead of silently dropping entries.
- **Direct section links.** Every section exposes a Moodle
  `course/view.php?id=…&section=…` URL so an assistant can point back to the
  course page.
- **Groups in course views.** The student's groups and the course groups are
  included, and sections or activities whose names plainly contain a group label
  are marked with `group` and `yourGroup`. `group_only=true` hides sections
  labelled for another group; unmarked sections stay visible.
- **File modification times.** Overview files carry `timemodified` when Moodle
  reports it.
- **Grade weights.** `moodle_grades` reports `weightraw` and `weightformatted`
  for each grade item plus Moodle's own course total. When the gradebook returns
  no weights, `weightsAvailable=false` and the response explains that the
  weighted total is unavailable rather than estimating one.
- **Local MCP request log.** Incoming requests are appended to
  `~/.student-mcp.mcp.log` (mode 0600, rotated at 1 MiB) with the time, method,
  redacted path, status and user-agent. Headers, bodies and connector tokens are
  never written.

### Changed

- Original-file share links now expire after **30 minutes** instead of three
  hours. The 128-file / 24 MiB store bounds and inline fallback are unchanged.

### Notes

- Group labels are navigation hints, not proof of an access restriction.
- Overviews and search hits remain navigation, not a complete reading of your
  instructions or attachments.

## 0.8.1 — 2026-11-11

- `moodle_course_content detail=full` reads complete instruction text in
  paginated blocks; media and linked resources are reported, not fetched.
- Clean-install fixes for the Linux installer and document handling.

## 0.8.0 — 2026-11-11

- Named account profiles, per-account assistant enable switches and a reworked
  account management screen.
- Connector instructions list enabled accounts and route `account_id` per
  platform.
- Extracted web UI assets (`index.html`, `app.css`, `app.js`).

## 0.7.0 — 2026-11-11

- Document study windows for PDFs (4 rendered pages per call) and Office/HTML
  text blocks, with `coverage` describing exactly what was delivered.
- Private per-account course index (15-minute freshness) for search and course
  overviews.
