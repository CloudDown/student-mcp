//! Primary Brightspace workflows; additional fixed API routes live in student_tools.
use super::{student_tools, submission_bytes, BrightspaceClient};
use crate::arguments::{json_i64, optional_i64_list, require_integer};
use serde_json::{json, Value};

pub fn tools() -> Vec<Value> {
    let course = json!({"type":"integer","minimum":1});
    let mut tools = vec![
        json!({"name":"brightspace_status","description":"Check the connected Brightspace / myCourses account.","annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_my_courses","description":"List one page of the connected student's Brightspace courses. Use PagingInfo.Bookmark when HasMoreItems is true.","inputSchema":{"type":"object","properties":{"bookmark":{"type":"string"}}},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_course_content","description":"Table of contents and resources for a Brightspace course. Pass a file topic's Id (not a module Id) as topicid to brightspace_file to read its document or get a user-openable PDF link in links.download; do not share internal file URLs.","inputSchema":{"type":"object","properties":{"courseid":course},"required":["courseid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_file","description":"Use courseid and file topicid from brightspace_course_content; external URLs are not downloaded.","inputSchema":{"type":"object","properties":{"courseid":course,"topicid":{"type":"integer","minimum":1},"format":{"type":"string","enum":["file","text","images"]},"find":{"type":"string"},"page_from":{"type":"integer","minimum":1},"page_to":{"type":"integer","minimum":1}},"required":["courseid","topicid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_grades","description":"Visible grade values for the connected student in a Brightspace course.","inputSchema":{"type":"object","properties":{"courseid":course},"required":["courseid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_assignments","description":"Dropbox / assignment folders for a course, including DueDate when set. Prefer brightspace_deadlines for a cross-course due list.","inputSchema":{"type":"object","properties":{"courseid":course},"required":["courseid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_assignment_status","description":"One dropbox folder plus the connected student's submissions and feedback.","inputSchema":{"type":"object","properties":{"courseid":course,"folderid":{"type":"integer","minimum":1}},"required":["courseid","folderid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_assignment_submit","description":"Submit a file to a Brightspace dropbox folder (student write). Provide courseid + folderid from brightspace_assignments, and exactly one of: path (absolute file on the student-mcp host), content_base64 + filename, or text (optional filename, default submission.txt). Optional comment becomes the submission description. Confirm with the user before calling; irreversible for the course. Max 12 MB.","inputSchema":{"type":"object","properties":{"courseid":course,"folderid":{"type":"integer","minimum":1},"path":{"type":"string","description":"Absolute path to a local file on the machine running student-mcp."},"content_base64":{"type":"string","description":"Base64 file bytes when path is unavailable."},"filename":{"type":"string","description":"Required with content_base64; optional override for path/text."},"text":{"type":"string","description":"UTF-8 text body when submitting a plain-text file."},"comment":{"type":"string","description":"Optional submission comment / description."}},"required":["courseid","folderid"]},"annotations":{"readOnlyHint":false,"destructiveHint":true}}),
        json!({"name":"brightspace_quizzes","description":"Quizzes in a course, including DueDate / StartDate / EndDate when set.","inputSchema":{"type":"object","properties":{"courseid":course},"required":["courseid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_quiz_status","description":"One quiz definition plus the connected student's attempts when available.","inputSchema":{"type":"object","properties":{"courseid":course,"quizid":{"type":"integer","minimum":1}},"required":["courseid","quizid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_calendar","description":"Upcoming calendar events for the student. Optional courseid limits to one course; days defaults to 60.","inputSchema":{"type":"object","properties":{"courseid":course,"days":{"type":"integer","minimum":1,"maximum":365}}},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_deadlines","description":"Upcoming due work from assignments, quizzes and calendar DueDate events, sorted by date. Check partial/errors for missing sources.","inputSchema":{"type":"object","properties":{"days":{"type":"integer","minimum":1,"maximum":365,"description":"How many days ahead to look (default 60)."},"courseids":{"type":"array","items":{"type":"integer"}}}},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_news","description":"Course news / announcements for one Brightspace course.","inputSchema":{"type":"object","properties":{"courseid":course},"required":["courseid"]},"annotations":{"readOnlyHint":true}}),
    ];
    tools.extend(student_tools::tools());
    tools
}

pub(crate) fn dispatch(
    client: &BrightspaceClient,
    name: &str,
    args: &Value,
) -> Result<Value, String> {
    match name {
        "brightspace_status" => client.whoami(),
        "brightspace_my_courses" => {
            let bookmark = match args.get("bookmark") {
                None => None,
                Some(Value::String(value)) => Some(value.as_str()),
                _ => return Err("Provide bookmark as a string.".into()),
            };
            client.courses(bookmark)
        }
        "brightspace_course_content" => client.content(require_integer(args, "courseid")?),
        "brightspace_grades" => client.grades(require_integer(args, "courseid")?),
        "brightspace_assignments" => client.assignments(require_integer(args, "courseid")?),
        "brightspace_assignment_status" => client.assignment_status(
            require_integer(args, "courseid")?,
            require_integer(args, "folderid")?,
        ),
        "brightspace_assignment_submit" => {
            let (filename, bytes) = submission_bytes(args)?;
            let comment = args
                .get("comment")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty());
            client.submit_assignment(
                require_integer(args, "courseid")?,
                require_integer(args, "folderid")?,
                &filename,
                &bytes,
                comment,
            )
        }
        "brightspace_quizzes" => client.quizzes(require_integer(args, "courseid")?),
        "brightspace_quiz_status" => client.quiz_status(
            require_integer(args, "courseid")?,
            require_integer(args, "quizid")?,
        ),
        "brightspace_calendar" => {
            let days = args.get("days").and_then(json_i64).unwrap_or(60);
            let courseid = match args.get("courseid") {
                None | Some(Value::Null) => None,
                _ => Some(require_integer(args, "courseid")?),
            };
            client.calendar(courseid, days)
        }
        "brightspace_deadlines" => {
            let days = args.get("days").and_then(json_i64).unwrap_or(60);
            let courseids = optional_i64_list(args.get("courseids"))?;
            client.deadlines(days, courseids)
        }
        "brightspace_news" => client.news(require_integer(args, "courseid")?),
        _ => student_tools::dispatch(client, name, args),
    }
}
