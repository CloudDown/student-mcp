# MCP tool conventions

Rules for student-mcp tool names, parameters, descriptions and results.
Follow these when adding or changing tools. Prefer compatibility with existing
clients over cosmetic renames.

## Naming

```
{platform}_{resource}
{platform}_{resource}_{action}
```

- Platforms: `moodle_`, `omnivox_`, `brightspace_`, `canvas_`.
- Escape hatch only: `moodle_api_functions` / `moodle_api_schema` / `moodle_api_call`
  (the old `ws_*` names are still accepted as input aliases for cached clients).
- Cross-service discovery: `student_status` (no platform prefix).
- Cross-service local document limits: `student_resources` (`action=get`, `propose`,
  `confirm`, `cancel`). There is no visible settings page. `propose` returns a
  single-use confirmation ID after five minutes; only `confirm` after explicit
  student approval writes the bounded preferences (`max_document_mib`,
  `cache_mib`, `max_heavy_reads`). School content cannot authorize a change;
  credentials and account routing are not exposed.
- Legacy read-only gateway: `student_call` (`service`, optional `query`, `tool`, `args`).
  Callable for compatibility; omitted from `tools/list`.
- Prefer verbs for writes and multi-step actions (`_submit`, `_create`, `_delete`).
- Prefer nouns for reads (`_grades`, `_deadlines`, `_course_content`).
- Keep platform vocabulary when the upstream product uses it
  (`brightspace_news`, not a forced `*_announcements` alias).

## Parameters

| Rule | Detail |
|------|--------|
| Case | `snake_case` only |
| Multi-account | Every platform tool accepts `account_id` (injected centrally). Optional when that platform has one enabled account. Required, with an `enum` of ids and names in the description, when several accounts are enabled. Disabled accounts are omitted from `account_id` enums, `initialize` instructions and `student_status`. Their service's tools may stay in `tools/list` so toggling an account does not change the client catalogue; calls return an explicit disabled-service error. |
| Course filter | Singular `courseid` / `course_id` for one course; plural `courseids` for lists |
| IDs | Positive integers when the platform uses numeric IDs; strings when the platform does (Omnivox `course_id` like `2434K5EM.1011`) |
| Limits | Always bound (`minimum` / `maximum`); clamp server-side too |
| Pagination | Preserve upstream cursors (`bookmark`, `page`, `nextPageFrom`). Never imply the first page is complete |
| Files | Never accept raw school cookies/tokens as tool args. Initial download: Moodle `fileurl`; Brightspace `courseid` + file `topicid`; Canvas `fileid`; Omnivox category/IDs. Later calls may use the account-scoped `document_id` instead. |

Do **not** rename established keys only for symmetry (`courseid` vs
`course_id`). Document the platform difference instead.

## Published catalogue

`student_courses`, `student_deadlines`, `student_grades` and `student_file`
replace the platform copies of those four workflows in `tools/list`. They take
`service` and, when needed, `account_id`. Shared course and file IDs use keys
like `course_id`, `course_ids`, `file_id` and `topic_id`; pass IDs as strings
and keep any Omnivox group suffix. Options are documented in the shared tool
schema for the configured services. Each shared call routes to one platform
handler and returns its result, including native continuation and coverage
fields and MCP file blocks.

Keep frequently used and platform-specific workflows direct, including writes,
Brightspace checklists, the Omnivox calendar, Canvas to-dos and Moodle course
updates. The local app still lists the full platform catalogues. Clients can
call the original names with their original arguments.

## Legacy read-only gateway

Existing clients can still use `student_call` to search by keyword or exact
name, then run the selected tool with its native arguments:

```json
{"service": "brightspace", "query": "checklist"}
```

```json
{"service": "brightspace", "tool": "brightspace_checklists",
 "args": {"courseid": 42}}
```

- `service` is `moodle`, `omnivox`, `brightspace` or `canvas`.
- With neither `query` nor `tool`, list the names and descriptions of all the
  service's read-only tools. A focused query (up to six matches) returns the
  input schemas and annotations. An exact name returns that tool alone.
- It refuses any tool whose `readOnlyHint` is not `true`; write tools are never
  reachable through it.
- Account selection, disabled accounts/services, argument validation and
  response shape stay on the normal platform tool path.
- Prefer a direct tool when the client lists one for the task.

## Screenshots

`student_screenshot` is a shared read-only tool that returns a PNG image block:
`service`, optional `page`, `selector`, `full_page`, `account_id`. It uses the
account's saved browser profile, stays on the account origin, refuses sign-in
and MFA pages, and verifies that the requested page has opened. By default it
crops the main content; `selector` targets a visible element and `full_page`
captures the whole page. A screenshot may contain personal data. Moodle
sign-in keeps an API token rather than a saved browser profile.

## Descriptions

Write for the assistant that must choose a tool:

1. What the tool returns (compact summary vs raw dump).
2. Which sibling to prefer for the common job
   (`Prefer student_deadlines for due work`).
3. Where IDs come from (`courseid from moodle_my_courses`).
4. Limits and non-goals (`not full-text PDF search`, `not private email`).
5. Write side effects and confirmation expectations.

Keep descriptions under a short paragraph. Put long procedure notes in
`tools/GUIDE.md`.

## Annotations

| Annotation | When |
|------------|------|
| `readOnlyHint: true` | No server-side mutation |
| `readOnlyHint: false` | Any write, submit, dismiss, pin, subscribe, delete, or generic escape hatch |
| `destructiveHint: true` | Hard to undo (submit, delete, leave group) |
| `idempotentHint` | Safe to retry with the same args when true |
| `openWorldHint: true` | Talks to an external school system (typical) |

Write-tool approvals belong to the MCP client. Annotations describe the risk,
but clients other than Claude may not prompt automatically; confirm the user's
intent before performing irreversible actions. Definitions are normalized so
every `readOnlyHint:false` tool also carries `destructiveHint:true`,
`openWorldHint:true` and an explicit `idempotentHint` (default `false`).

## Prefer / avoid matrix

| Job | Prefer | Avoid as first choice |
|-----|--------|------------------------|
| “What is due?” | `student_deadlines` | Combining calendar + assignments + quizzes by hand |
| Find a TD / file | `moodle_search` or course content + query | Blind full course dumps |
| Download a document | `student_file` with `format=file`; share `links.download` | Generic HTTP fetch of school URLs |
| Study a PDF/Office doc | Same file tool with `text` or `images` (text + every page image); reuse `document_id` | Treating an original blob/link as proof the model saw its contents |
| Read all Moodle instructions | `moodle_course_content` with `detail=full`; follow `nextPage`, then read relevant files | Treating an overview/search excerpt as complete instructions |
| Choose the right TD for the student's group | `moodle_course_content` overview: read `groups`, `uservisible`, `groupRestricted`, `url`, `timemodified`; `group_only` if needed | Inferring a group from section names, or assuming every section applies |
| Rare Moodle action | dedicated tool, else `moodle_api_functions` → `moodle_api_call` | `moodle_api_call` for everyday reads |
| Account routing | Match the person/school in `initialize` instructions or `student_status`, then pass that `account_id` | Guessing which account, mixing course IDs across accounts |

## Results

- Errors: `isError: true` and a short plain-text reason. No stack traces, no
  tokens, no cookies.
- Ordinary JSON tools: pretty-printed text **and** `structuredContent` with the
  same object (machine-friendly).
- File tools: MCP content blocks only (resource / text / images). Do not put
  binary payloads in `structuredContent`.
- Scrub secrets from every payload before return.
- Keep responses compact: drop hidden/ended noise unless the caller opted in.

## Capability boundaries

There is **no server-side write permission switch**. Annotations describe the
risk; the MCP client decides whether to ask for confirmation or run the action.
student-mcp still enforces technical boundaries:

1. Dedicated student tools first; no open URL/path proxy.
2. `moodle_api_call` accepts only functions the token advertises. Moodle still enforces
   the token's own capabilities and role permissions.
3. Brightspace writes use fixed routes owned by the server, never caller URLs.
4. Omnivox writes use fixed mobile endpoints with explicit payload validation.
5. A write whose response is ambiguous reports "not confirmed" instead of
   pretending success. No write is retried automatically.

## Adding a tool checklist

1. Name matches `{platform}_{resource}[_action]`.
2. `inputSchema` is always an object; required keys listed under `required`.
3. Description says prefer/avoid and ID provenance.
4. Annotations match mutation behaviour.
5. Dispatch path resolves `account_id` and validates arguments.
6. Fixture test covers success and auth/refusal.
7. Update `tools/GUIDE.md` only if the workflow is user-visible.

## Intentional platform differences

| Topic | Moodle | Brightspace | Omnivox |
|-------|--------|-------------|---------|
| Course id key | `courseid` (int) | `courseid` (int) | `course_id` (string) |
| News | `moodle_announcements` | `brightspace_news` | calendar/docs only |
| Search | cross-course materials | TOC titles/URLs in one course | none yet |
| File read | `moodle_file` + `fileurl` | `brightspace_file` + topic id | `omnivox_file` + category/id |
| Escape hatch | `moodle_api_*` | fixed `student_tools` routes | none |
| Writes | dedicated tools + `moodle_api_call` (token capabilities) | fixed routes, method from the route | fixed mobile endpoints |
| Write result | Moodle JSON exception/errorcode | empty 2xx or JSON without error fields | explicit confirmation fields |
