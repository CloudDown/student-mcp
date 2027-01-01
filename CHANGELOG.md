# Changelog

Notable changes, newest first. Downloads for each release are on the
[releases page](https://github.com/CloudDown/student-mcp/releases).

## Unreleased

- **EcoleDirecte and Pronote (read-only).** Both French services can be added
  from the platform picker with their own icons and browser sign-in. EcoleDirecte
  uses its central address; Pronote accepts the school's `/pronote/` address.
  Read-only tools cover homework, timetable and grades. Only the private browser
  profile or session snapshot is stored; reconnect if the school expires it.
  File downloads are not included yet.
- **Guided first setup.** After your first school sign-in, choose a web or
  installed assistant, follow its setup guide and try a question about your
  assignments. Confirm the result to open the dashboard, or choose **Set up
  later** and resume from the same step. **Set up later** is also available on
  the first-run school search, opening the dashboard so you can connect or
  configure later. Existing accounts keep their dashboard.
- **Quicker local setup.** Local app detection loads in the background when the
  page opens, so choosing **On this computer** shows detected apps without a
  scan animation. The assistant choice screen keeps **Set up later** but no
  longer offers **Add another account**.
- **Only known school portals in search.** School suggestions come from the
  verified service list, so every result has a known platform and address. The
  wider institution directory stays in the dataset for future mappings, but its
  unmapped schools are no longer offered; use **Other school** to pick a platform
  and enter an address.
- **student-mcp.win public relay.** Public links now default to the project
  relay (`relay.student-mcp.win:2222`) and derive stable per-user hostnames
  under `student-mcp.win`. Existing tunnel keys are reused; relay host, port
  and domain remain configurable in `gateway` settings.
- **Sign in by school name.** Search within a platform or keep the school
  selected on the home screen. Unlisted schools can still use a site address.
  Manual sign-in is a text link below the main button where supported.
- **Edit sign-in only for manual accounts.** Browser sign-in accounts hide the
  credential button; manual accounts keep it to update their saved details.
- **Search-first first run.** An empty home shows only school search; a
  **Other school** button with a plus icon appears inside results when no
  school matches and leads to the platform picker and address field. Services,
  link settings and assistant setup appear after the first account is
  connected.

- **Cleaner settings URL output.** Starting the local interface prints only its
  setup URL; browser diagnostics stay out of the terminal, and the installer
  reports the same copy-ready link.

- **Personal instructions.** Open the notebook beside Settings to set instructions
  for all accounts. Student MCP appends them to its initial instructions inside a clearly
  delimited student-authored block. Fixed rules, account isolation and required
  confirmations take precedence; no MCP tool can modify the text and it never
  reaches the logs.
- **Cleaner link settings and guide dismissal.** Each link switch, Copy button
  and URL sit together without status dots. Hiding Milo’s guide stays hidden
  when the setup stage changes.
- **T3 Code and visible scan feedback.** Local assistant detection and setup now
  include T3 Code, and Scan again keeps its spinner visible long enough to read.
- **Shared UI foundations.** One light/dark token palette, one back-button shape,
  shared page titles and icons, and verified dead CSS/JS removed.

## 0.9.0 — 2026-12-27

- **Milo guide and school account setup.** The website now has refreshed
  branding and a guided tour. School sign-in groups status and actions with each
  account, shows school names, and keeps assistant setup usable on short screens.

- **Legacy Linux installer icon.** The fallback icon now matches the refreshed
  branding, so older downloaded binaries still create the correct desktop launcher.

- **Canvas deadlines and course memory.** `canvas_deadlines` now follows every
  page of Canvas's upcoming-events feed and applies `courseids` to calendar
  events too. `canvas_file` attaches studied documents to the course given by
  `courseid`/`course_id` in local study memory while reusing older entries.

- **Moodle manual fallback.** When a school's `/admin/tool/mobile/launch.php`
  answers 404 or 410, browser sign-in switches directly to the manual password
  form with the school address filled in, without opening a browser window.

- **Remember course methods and cite studied PDFs.** The private per-account
  study index now lets the assistant search previously opened course documents
  and save a method, notation, example or criterion only against a delivered
  page. Quotes marked explicit must match the page text; observations remain
  distinct from requirements, and source changes invalidate stale evidence.

- **Use installed browsers for school sign-in.** Persistent profiles can now
  use installed Chromium browsers through CDP, Firefox/LibreWolf through BiDi,
  or Safari on macOS through safaridriver. No browser is downloaded or installed.
  Safari is visible and supports Brightspace and Canvas; Moodle and Omnivox
  require Chromium or Firefox. Browser discovery also recognizes additional
  assistant install locations.

- **Update bundled SQLite.** Rusqlite now uses the patched SQLite release to
  address the recent local database advisory.

## 0.8.8 — 2026-12-19

- **macOS startup fix.** The menu-bar icon is created after AppKit finishes
  launching on the main thread. Release checks now launch and stop the
  installed app on Apple Silicon and Intel Macs.

## 0.8.7 — 2026-12-17

- **Adaptive document limits controlled through the assistant.** Document
  downloads and Office conversion now use automatic profiles derived from
  available memory, with conservative 24 MiB defaults when memory cannot be
  detected. `student_resources` lets the assistant inspect these values or
  propose bounded changes to document size, cache budget and concurrent file
  reads. Proposals are valid for five minutes, change nothing until confirmed
  by a separate call after explicit student approval, and never expose accounts
  or credentials. There is no new settings page in the local interface.
  Originals are checked before cache admission, preparation is serialized per
  document, derived content is evicted before IDs, and a failed preparation is
  retried with the current limits.

- **Stable, smaller MCP tool catalogue.** `student_courses`, `student_deadlines`,
  `student_grades` and `student_file` now replace the four per-platform copies
  in `tools/list`; the original tool names stay callable with their original
  arguments. A configured service keeps its tools listed after its account is
  disabled, so toggling Moodle or Omnivox no longer changes the client
  catalogue; calls return an explicit disabled-service error. The read-only
  `student_call` gateway remains accepted for clients that cache `tools/list`
  but is no longer advertised. Obsolete `tools.advanced`,
  `tools.allow_changes` and `allow_write` settings are ignored on load and
  removed on save; write approval belongs to the AI client.

- **Proof screenshots.** `student_screenshot` captures the authenticated web
  interface as a PNG image block (`service`, optional `page`, `selector`,
  `full_page`, `account_id`). It uses the account's saved browser profile,
  stays on the account origin, refuses sign-in/MFA pages, verifies the requested
  page is open and crops the main content by default. No image is written to
  the logs or repository. Moodle keeps only an API token, so Moodle screenshots
  are unavailable.

- **Omnivox final grades, Cote R and official documents.**
  `omnivox_final_grades` reads the final-grade page: per-course grades and
  remarks, session Cote R and the global Cote R (read-only, not an official
  transcript). `omnivox_file kind=college_document` downloads a document from
  `omnivox_college_documents` by `IDDocument`; upload/acknowledgement forms are
  refused and never opened. MIO is now documented and routed as the source for
  a professor's absence or leave, not Léa announcements, the calendar or the
  timetable.

- **Lighter Omnivox responses and wider benchmarks.** Course lists, documents,
  MIO previews, calendars and services are compacted without dropping IDs or
  useful fields, cutting about 43% of the Omnivox benchmark tokens. The
  Brightspace deadlines tool merges calendar, assignments and quizzes, keeps
  same-title assignments distinct, and reports `partial`/`errors` when a source
  fails (failing outright if all do). The Moodle benchmark covers the remaining
  read tools and Omnivox reads now receive the selected term.

- **Interface and website.** A help menu (Help / Report a problem) sits beside
  the version, translated in FR/ES/EN and keyboard accessible. The school
  directory is corrected: Concordia moves to Moodle, several Canvas portals use
  `*.instructure.com`, updated addresses for Athabasca, McMaster, Caen and
  others, and the invalid Trent entry is removed. Canvas follows institutional
  SSO when `/login/canvas` returns 404. A service can be toggled while a job is
  running. A new static product website lives in `website/`.

- **Native tray fixes.** On Windows the tray now runs its own Win32 message
  loop so clicks and the Open/Quit menu work and the thread stops cleanly; on
  macOS the tray icon follows the menu-bar appearance.

- **Internal structure.** MCP routing, school workflows and browser sessions
  are split into focused modules, shared bounded downloads are reused, and the
  Chromium profile, SSO, mobile bridge and screenshot paths are isolated. The
  MCP contract is unchanged.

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
