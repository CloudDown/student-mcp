//! Moodle tool definitions and argument mapping, including the token-scoped API escape hatch.
use super::{catalog::Catalog, MoodleClient};
use crate::arguments::{json_i64, json_positive_i64, optional_i64_list, require_integer};
use crate::config::Settings;
use serde_json::{json, Value};

pub(crate) fn tools() -> Vec<Value> {
    let refresh = json!({"type":"boolean", "description":"Fetch current school metadata instead of the private 15-minute account index."});
    vec![
        json!({ "name": "moodle_status", "description": "Check the Moodle connection and show which site and account this token belongs to.", "annotations": { "readOnlyHint": true } }),
        json!({
            "name": "moodle_my_courses",
            "description": "List enrolled courses as a compact summary (id, names, dates). Hidden and ended courses are omitted unless include_hidden is true.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "include_hidden": {"type": "boolean", "description": "Include hidden and ended courses."},
                    "refresh": refresh
                }
            },
            "annotations": {"readOnlyHint": true}
        }),
        json!({
            "name": "moodle_search",
            "description": "Find course files and instructions by metadata across up to 8 candidate courses per window. Follow continuation; partial/errors mean incomplete coverage. source=global uses Moodle search. Separate localStudyLeads may match studied PDF pages or notes, never all files. Use student_knowledge for those, moodle_course_content detail=full for instructions and student_file for pages. Never expose fileurl; share a temporary link only on request.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string"},
                    "courseid": {"type": "integer", "minimum": 1, "description": "Limit the search to one course."},
                    "page": {"type": "integer", "minimum": 0},
                    "refresh": refresh,
                    "source": {"type": "string", "enum": ["auto", "global"], "description": "auto: indexed metadata, with Moodle search fallback. global: Moodle search only; page is then the upstream page."},
                    "offset": {"type": "integer", "minimum": 0, "description": "Result offset within this page/window. Prefer the exact continuation arguments returned."}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true}
        }),
        json!({
            "name": "moodle_course_content",
            "description": "Bounded course navigation. detail=overview (default) returns up to 6 sections per page with direct section URLs, nested subsections, the student's groups, uservisible/groupRestricted flags and shortened previews, NOT complete instructions. Use group_only=true to hide what Moodle marks invisible through group restrictions. Follow nextPage for more sections; moduleCount/fileCount show omissions. detail=full returns complete description/inline text in bounded blocks; optionally select moduleid or sectionid, then follow nextPage until null. It does not read attached PDFs/Office files: use moodle_file. query filters the overview, or selects matching activities for detail=full and returns their complete text in the same call. Metadata is cached per account for 15 minutes; refresh=true fetches current content.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "courseid": {"type": "integer", "minimum": 1},
                    "query": {"type": "string", "description": "Filter the overview, or select matching activities for detail=full (returns their complete text)."},
                    "refresh": refresh,
                    "detail": {"type": "string", "enum": ["overview", "full"], "description": "overview: navigation previews, paginated. full: complete description and inline text."},
                    "moduleid": {"type": "integer", "minimum": 1, "description": "Activity id from the overview/search, for detail=full."},
                    "sectionid": {"type": "integer", "minimum": 1, "description": "Section id (not section number) for overview or detail=full."},
                    "page": {"type": "integer", "minimum": 0, "description": "0-based section page in overview, or detail block page in full. Follow nextPage."},
                    "group_only": {"type": "boolean", "description": "Overview only: hide sections/activities Moodle marks invisible through group/grouping restrictions. Uses uservisible; never infers groups from names."}
                },
                "required": ["courseid"]
            },
            "annotations": {"readOnlyHint": true}
        }),
        json!({ "name": "moodle_resources", "description": "Pages, files, URLs, folders and books with their Moodle sectionid and section name. Prefer moodle_course_content for the full week/TD tree.", "inputSchema": { "type": "object", "properties": { "courseid": { "type": "integer", "minimum": 1 } }, "required": ["courseid"] }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_file", "description": "Use fileurl from moodle_course_content or moodle_search.", "inputSchema": { "type": "object", "properties": { "fileurl": { "type": "string" }, "format": { "type": "string", "enum": ["file", "text", "images"] }, "find": { "type": "string", "description": "Phrase to find in extracted text." }, "page_from": { "type": "integer", "minimum": 1 }, "page_to": { "type": "integer", "minimum": 1 } }, "required": ["fileurl"] }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_assignments", "description": "Visible assignments with course, due date, scheduled status and current submissionStatus. By default, status is fetched only for open assignments and those due within 14 days (3-minute cache, 10-second budget); pass full_status=true for every assignment. statusesMissing explains how to get omitted ones.", "inputSchema": { "type": "object", "properties": { "courseids": { "type": "array", "items": { "type": "integer" } }, "full_status": { "type": "boolean", "description": "Fetch submission status for every assignment, not only open or due within 14 days." } } }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_assignment_status", "description": "Submission and grading status for one assignment: coherent status, timeSubmitted, canSubmit plus canSubmitReason, and uploaded files. assignid is the assignment instance id; a course module id (cmid) is accepted and resolved.", "inputSchema": { "type": "object", "properties": { "assignid": { "type": "integer", "minimum": 1, "description": "Assignment instance id (id from moodle_assignments), not a course module id. A cmid is also accepted and resolved." }, "cmid": { "type": "integer", "minimum": 1, "description": "Optional course module id (cmid from moodle_course_content) to resolve to its assignment." } }, "required": ["assignid"] }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_quizzes", "description": "List visible quizzes; optionally filter to specific course IDs.", "inputSchema": { "type": "object", "properties": { "courseids": { "type": "array", "items": { "type": "integer" } } } }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_quiz_status", "description": "Attempts, best grade, time limit and access window for one quiz. Use quizid from moodle_quizzes; it does not return the question text.", "inputSchema": { "type": "object", "properties": { "quizid": { "type": "integer", "minimum": 1 } }, "required": ["quizid"] }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_grades", "description": "Grades the student can act on. With courseid: item grades, Moodle-reported weights and course total. weightsSource says whether weights came from grade items or the user report; if Moodle reports none, weightsAvailable=false and no weight is invented.", "inputSchema": { "type": "object", "properties": { "courseid": { "type": "integer", "minimum": 1 } } }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_calendar", "description": "Get the upcoming Moodle calendar view; optionally filter to one course.", "inputSchema": { "type": "object", "properties": { "courseid": { "type": "integer", "minimum": 1 } } }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_deadlines", "description": "Upcoming deadlines from assignments, quizzes and the Moodle calendar, sorted by date. Prefer this for due work. include_expired also returns items already due inside the same day window.", "inputSchema": { "type": "object", "properties": { "days": { "type": "integer", "minimum": 1, "maximum": 365, "description": "How many days ahead to look (default 60)." }, "courseids": { "type": "array", "items": { "type": "integer" } }, "include_expired": { "type": "boolean", "description": "Include items already due from days ago through days ahead." } } }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_announcements", "description": "Recent posts from course announcement forums (news). Plain text, newest first.", "inputSchema": { "type": "object", "properties": { "courseids": { "type": "array", "items": { "type": "integer" } }, "limit": { "type": "integer", "minimum": 1, "maximum": 50 } } }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_forums", "description": "Forums in the given courses, announcement boards included. Then read a thread with moodle_forum_discussions; prefer moodle_announcements for course news.", "inputSchema": { "type": "object", "properties": { "courseids": { "type": "array", "items": { "type": "integer" } } } }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_forum_discussions", "description": "Recent discussions in one forum, newest first. Use forumid from moodle_forums, then discussionid with moodle_forum_posts to read a thread.", "inputSchema": { "type": "object", "properties": { "forumid": { "type": "integer", "minimum": 1 }, "limit": { "type": "integer", "minimum": 1, "maximum": 50 } }, "required": ["forumid"] }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_forum_posts", "description": "Read all posts in a forum discussion. Use discussionid from moodle_announcements or moodle_forum_discussions.", "inputSchema": { "type": "object", "properties": { "discussionid": { "type": "integer", "minimum": 1 } }, "required": ["discussionid"] }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_notifications", "description": "Unread notification count and recent Moodle popup notifications.", "inputSchema": { "type": "object", "properties": { "limit": { "type": "integer", "minimum": 1, "maximum": 50 } } }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_messages", "description": "Private message conversations with unread counts. Read one with moodle_conversation_messages; this is not course news or announcements.", "inputSchema": { "type": "object", "properties": { "limit": { "type": "integer", "minimum": 1, "maximum": 50 } } }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_conversation_messages", "description": "Messages inside one private conversation, oldest first. Use conversationid from moodle_messages.", "inputSchema": { "type": "object", "properties": { "conversationid": { "type": "integer", "minimum": 1 }, "limit": { "type": "integer", "minimum": 1, "maximum": 100 } }, "required": ["conversationid"] }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_completion", "description": "Activity completion for one course: what the student finished. An empty list means the course does not track completion, not that nothing was done.", "inputSchema": { "type": "object", "properties": { "courseid": { "type": "integer", "minimum": 1 } }, "required": ["courseid"] }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_api_functions", "description": "List the Moodle Web Service functions this account's token may call: exact name, one-line description, read or write. Use it only when no dedicated moodle_* tool covers the task. Then check parameters with moodle_api_schema before calling moodle_api_call.", "inputSchema": { "type": "object", "properties": { "query": { "type": "string", "description": "Words found in the function name or description, e.g. \"group members\". Empty lists the first functions." }, "limit": { "type": "integer", "minimum": 1, "maximum": 100 } } }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_api_schema", "description": "Describe one Moodle Web Service function from the bundled catalogue: parameters, required or optional, and read or write type. It describes the function, not this school: the catalogue may differ from the site's Moodle version and says nothing about token permissions. Confirm availability with moodle_api_functions.", "inputSchema": { "type": "object", "properties": { "function": { "type": "string", "description": "Exact function name, e.g. core_course_get_courses. Old clients may send it as name." } }, "required": ["function"] }, "annotations": { "readOnlyHint": true } }),
        json!({ "name": "moodle_api_call", "description": "Escape hatch: call any Moodle Web Service function by its exact name. Use the dedicated moodle_* tools first; they summarise results, paginate and check ids for you. Find a name with moodle_api_functions, inspect its parameters with moodle_api_schema. Some functions change school data: say what will change and get the user's confirmation before calling. Moodle still enforces this token's permissions.", "inputSchema": super::catalog::api_call_schema(), "annotations": { "readOnlyHint": false } }),
        json!({"name": "moodle_recent_grades", "description": "Latest dated assessment grades across enrolled current courses, newest first. Not course totals. Omitted undated grades and per-course errors are reported; dates are grading timestamps, not publication dates.",
            "inputSchema": {"type": "object", "properties": {
                "courseids": {"type": "array", "maxItems": 30, "items": {"type": "integer", "minimum": 1}},
                "limit": {"type": "integer", "minimum": 1, "maximum": 50}}},
            "annotations": {"readOnlyHint": true}}),
        json!({"name": "moodle_course_updates", "description": "Activity changes in a course since a Unix timestamp: files, configuration, grades, forum posts and other changes reported by Moodle. Returns names and links; not a complete audit log.",
            "inputSchema": {"type": "object", "properties": {
                "courseid": {"type": "integer", "minimum": 1},
                "since": {"type": "integer", "minimum": 0, "description": "Past Unix timestamp in seconds."}}, "required": ["courseid", "since"]},
            "annotations": {"readOnlyHint": true}}),
    ]
}

pub(crate) fn dispatch(settings: &Settings, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "moodle_status" => moodle_tool(settings, |config| {
            let client = MoodleClient::new(config);
            let info = client.site_info()?;
            Ok(json!({
                "sitename": info.get("sitename"),
                "username": info.get("username"),
                "userid": info.get("userid"),
                "release": info.get("release"),
                "availableFunctions": info.get("functions").and_then(Value::as_array).map(|list| list.len()).unwrap_or(0)
            }))
        }),
        "moodle_my_courses" => moodle_tool(settings, |config| {
            let include_hidden = args
                .get("include_hidden")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            indexed_moodle(settings, config, args)?.my_courses(include_hidden)
        }),
        "moodle_search" => moodle_tool(settings, |config| {
            let query = args
                .get("query")
                .and_then(Value::as_str)
                .ok_or("Provide query.")?;
            let page = nonnegative_arg(args, "page")?;
            let courseid = match args.get("courseid") {
                None | Some(Value::Null) => None,
                Some(value) => {
                    Some(json_positive_i64(value).ok_or("Provide an integer courseid > 0.")?)
                }
            };
            let global = match string_arg(args, "source", "auto")? {
                "auto" => false,
                "global" => true,
                _ => return Err("source must be auto or global.".into()),
            };
            let offset = nonnegative_arg(args, "offset")? as usize;
            let client = indexed_moodle(settings, config, args)?;
            let mut result = if !global && offset == 0 {
                client.search(query, page, courseid)
            } else {
                client.search_page(query, page, courseid, offset, global)
            }?;
            if !global && offset == 0 && page == 0 && !client.refresh && result["partial"] != true {
                let course = courseid.map(|id| id.to_string());
                if let Some(Ok(local)) = client
                    .memory
                    .as_ref()
                    .map(|memory| memory.search(query, course.as_deref(), 0))
                {
                    if local["results"]
                        .as_array()
                        .is_some_and(|rows| !rows.is_empty())
                    {
                        result["coverage"]["pdfTextNote"]=json!("Metadata results exclude PDF text. Separate localStudyLeads search only previously indexed pages and notes; use student_knowledge for more.");
                        result["localStudyLeads"] = crate::redact::scrub(local, &config.token);
                    }
                }
            }
            Ok(result)
        }),
        "moodle_course_content" => moodle_tool(settings, |config| {
            let query = args
                .get("query")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|query| !query.is_empty());
            let client = indexed_moodle(settings, config, args)?;
            let courseid = require_integer(args, "courseid")?;
            let page = nonnegative_arg(args, "page")? as usize;
            match string_arg(args, "detail", "overview")? {
                "overview" => {
                    if args.get("moduleid").is_some_and(|value| !value.is_null()) {
                        return Err("Use detail=full for moduleid.".into());
                    }
                    let sectionid = match args.get("sectionid") {
                        None | Some(Value::Null) => None,
                        _ => Some(require_integer(args, "sectionid")?),
                    };
                    let group_only = match args.get("group_only") {
                        None | Some(Value::Null) => false,
                        Some(Value::Bool(value)) => *value,
                        _ => return Err("group_only must be a boolean.".into()),
                    };
                    client.course_content(courseid, query, group_only, page, sectionid)
                }
                "full" => {
                    let optional_id = |key| match args.get(key) {
                        None | Some(Value::Null) => Ok(None),
                        _ => require_integer(args, key).map(Some),
                    };
                    let moduleid = optional_id("moduleid")?;
                    let sectionid = optional_id("sectionid")?;
                    if let Some(query) = query {
                        if moduleid.is_some() || sectionid.is_some() {
                            return Err(
                                "Use query alone with detail=full, or moduleid/sectionid, not both."
                                    .into(),
                            );
                        }
                        return client.course_detail_matching(courseid, query, page);
                    }
                    client.course_detail(courseid, moduleid, sectionid, page)
                }
                _ => Err("detail must be overview or full.".into()),
            }
        }),
        "moodle_resources" => moodle_tool(settings, |config| {
            MoodleClient::new(config).resources(require_integer(args, "courseid")?)
        }),
        "moodle_assignments" => moodle_tool(settings, |config| {
            let courses = optional_i64_list(args.get("courseids"))?;
            let full_status = match args.get("full_status") {
                None | Some(Value::Null) => false,
                Some(Value::Bool(value)) => *value,
                _ => return Err("full_status must be a boolean.".into()),
            };
            MoodleClient::new(config).assignments(courses.as_deref(), full_status)
        }),
        "moodle_assignment_status" => moodle_tool(settings, |config| {
            let assignid = require_integer(args, "assignid")?;
            let cmid = match args.get("cmid") {
                None | Some(Value::Null) => None,
                _ => Some(require_integer(args, "cmid")?),
            };
            MoodleClient::new(config).assignment_status(assignid, cmid)
        }),
        "moodle_quizzes" => moodle_tool(settings, |config| {
            let client = MoodleClient::new(config);
            client.call(
                "mod_quiz_get_quizzes_by_courses",
                &json!({ "courseids": args.get("courseids").cloned().unwrap_or(Value::Null) }),
            )
        }),
        "moodle_quiz_status" => moodle_tool(settings, |config| {
            MoodleClient::new(config).quiz_status(require_integer(args, "quizid")?)
        }),
        "moodle_grades" => moodle_tool(settings, |config| {
            let client = MoodleClient::new(config);
            match args.get("courseid") {
                None | Some(Value::Null) => client.grades_overview(),
                Some(value) => {
                    let courseid =
                        json_positive_i64(value).ok_or("Provide an integer courseid > 0.")?;
                    client.grades_for_course(courseid)
                }
            }
        }),
        "moodle_recent_grades" => moodle_tool(settings, |config| {
            let courseids = optional_i64_list(args.get("courseids"))?;
            let limit = args
                .get("limit")
                .and_then(json_i64)
                .unwrap_or(20)
                .clamp(1, 50) as usize;
            MoodleClient::new(config).recent_grades(courseids, limit)
        }),
        "moodle_course_updates" => moodle_tool(settings, |config| {
            let since = args
                .get("since")
                .and_then(json_i64)
                .ok_or("Provide since as a Unix timestamp in seconds.")?;
            MoodleClient::new(config).course_updates(require_integer(args, "courseid")?, since)
        }),
        "moodle_calendar" => moodle_tool(settings, |config| {
            let client = MoodleClient::new(config);
            let payload = match args.get("courseid") {
                None => json!({}),
                Some(value) => json!({
                    "courseid": json_positive_i64(value).ok_or("Provide an integer courseid > 0.")?
                }),
            };
            client.call("core_calendar_get_calendar_upcoming_view", &payload)
        }),
        "moodle_deadlines" => moodle_tool(settings, |config| {
            let days = args.get("days").and_then(json_i64).unwrap_or(60);
            let courseids = optional_i64_list(args.get("courseids"))?;
            let include_expired = match args.get("include_expired") {
                None | Some(Value::Null) => false,
                Some(Value::Bool(value)) => *value,
                _ => return Err("include_expired must be a boolean.".into()),
            };
            MoodleClient::new(config).deadlines(days, courseids, include_expired)
        }),
        "moodle_announcements" => moodle_tool(settings, |config| {
            let limit = args
                .get("limit")
                .and_then(json_i64)
                .unwrap_or(20)
                .clamp(1, 50) as usize;
            let courseids = optional_i64_list(args.get("courseids"))?;
            MoodleClient::new(config).announcements(courseids, limit)
        }),
        "moodle_forums" => moodle_tool(settings, |config| {
            let courseids = optional_i64_list(args.get("courseids"))?;
            MoodleClient::new(config).forums(courseids)
        }),
        "moodle_forum_discussions" => moodle_tool(settings, |config| {
            let limit = args
                .get("limit")
                .and_then(json_i64)
                .unwrap_or(20)
                .clamp(1, 50) as usize;
            MoodleClient::new(config).forum_discussions(require_integer(args, "forumid")?, limit)
        }),
        "moodle_forum_posts" => moodle_tool(settings, |config| {
            MoodleClient::new(config).forum_posts(require_integer(args, "discussionid")?)
        }),
        "moodle_notifications" => moodle_tool(settings, |config| {
            let limit = args
                .get("limit")
                .and_then(json_i64)
                .unwrap_or(20)
                .clamp(1, 50) as usize;
            MoodleClient::new(config).notifications(limit)
        }),
        "moodle_messages" => moodle_tool(settings, |config| {
            let limit = args
                .get("limit")
                .and_then(json_i64)
                .unwrap_or(20)
                .clamp(1, 50) as usize;
            MoodleClient::new(config).messages(limit)
        }),
        "moodle_conversation_messages" => moodle_tool(settings, |config| {
            let limit = args
                .get("limit")
                .and_then(json_i64)
                .unwrap_or(30)
                .clamp(1, 100) as usize;
            MoodleClient::new(config)
                .conversation_messages(require_integer(args, "conversationid")?, limit)
        }),
        "moodle_completion" => moodle_tool(settings, |config| {
            MoodleClient::new(config).completion(require_integer(args, "courseid")?)
        }),
        "moodle_api_functions" => moodle_tool(settings, |config| {
            let client = MoodleClient::new(config);
            let info = client.site_info()?;
            let available: Vec<String> = info
                .get("functions")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter_map(|fn_entry| {
                    fn_entry
                        .get("name")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .collect();
            let catalog = Catalog::load();
            let limit = args
                .get("limit")
                .and_then(json_i64)
                .unwrap_or(20)
                .clamp(1, 100) as usize;
            let query = args.get("query").and_then(Value::as_str).unwrap_or("");
            let authorized: std::collections::HashSet<&str> =
                available.iter().map(String::as_str).collect();
            let results: Vec<Value> = catalog.search(query, catalog.len()).into_iter()
                .filter(|entry| authorized.contains(entry.name.as_str()))
                .take(limit)
                .map(|entry| json!({ "name": entry.name, "description": entry.description, "write": entry.write }))
                .collect();
            Ok(json!({ "totalAvailable": available.len(), "results": results }))
        }),
        "moodle_api_schema" => moodle_tool(settings, |_config| {
            let name = args
                .get("function")
                .or_else(|| args.get("name"))
                .and_then(Value::as_str)
                .ok_or("Provide function.")?;
            let catalog = Catalog::load();
            let entry = catalog.get(name).ok_or(format!(
                "Function {name} does not exist in the Moodle catalogue."
            ))?;
            Ok(json!({
                "name": entry.name,
                "description": entry.description,
                "type": if entry.write { "write" } else { "read" },
                "parameters": entry.parameters,
                "availableOnToken": "unknown",
                "note": "Bundled catalogue metadata only; it may differ from your site's Moodle version and does not prove this token can call the function. Use moodle_api_functions for token-available names. Optional/nullable flags are included; unresolved structures have a note. Confirm writes with the user before calling.",
                "catalogRelease": catalog.release()
            }))
        }),
        "moodle_api_call" => moodle_tool(settings, |config| {
            let name = args
                .get("function")
                .or_else(|| args.get("name"))
                .and_then(Value::as_str)
                .ok_or("Provide function.")?;
            let client = MoodleClient::new(config);
            let payload = args.get("args").cloned().unwrap_or_else(|| json!({}));
            let info = client.site_info()?;
            let authorized: std::collections::HashSet<String> = info
                .get("functions")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|fn_entry| {
                    fn_entry
                        .get("name")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .collect();
            if !authorized.contains(name) {
                return Err(format!("Function {name} is not available for this token."));
            }
            client.call(name, &payload)
        }),
        other => Err(format!("Unknown tool \"{other}\".")),
    }
}

fn moodle_tool<F>(settings: &Settings, handler: F) -> Result<Value, String>
where
    F: FnOnce(&crate::config::MoodleConfig) -> Result<Value, String>,
{
    let config = settings
        .moodle()
        .ok_or("Moodle is not configured: connect it in the student-mcp window.")?;
    handler(&config)
}

fn indexed_moodle(
    settings: &Settings,
    config: &crate::config::MoodleConfig,
    args: &Value,
) -> Result<MoodleClient, String> {
    let refresh = match args.get("refresh") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        _ => return Err("refresh must be a boolean.".into()),
    };
    let id = settings
        .account_scope
        .as_ref()
        .map(|(_, id)| id.as_str())
        .unwrap_or("moodle");
    Ok(MoodleClient::new(config).with_index(id, refresh))
}

fn nonnegative_arg(args: &Value, key: &str) -> Result<i64, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(0),
        Some(value) => json_i64(value)
            .filter(|number| (0..=1_000_000).contains(number))
            .ok_or_else(|| format!("{key} must be an integer between 0 and 1000000.")),
    }
}

fn string_arg<'a>(args: &'a Value, key: &str, default: &'a str) -> Result<&'a str, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::String(value)) => Ok(value),
        _ => Err(format!("{key} must be a string.")),
    }
}
