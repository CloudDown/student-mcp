//! Primary Canvas workflows; additional fixed API routes live in student_tools.
use super::{student_tools, CanvasClient, Page};
use crate::arguments::{json_i64, optional_i64_list, require_integer};
use serde_json::{json, Value};

pub fn tools() -> Vec<Value> {
    let course = json!({"type":"integer","minimum":1});
    let mut tools = vec![
        json!({"name":"canvas_status","description":"Check the connected Canvas account.","annotations":{"readOnlyHint":true}}),
        json!({"name":"canvas_my_courses","description":"List the student's active Canvas courses.","annotations":{"readOnlyHint":true}}),
        json!({"name":"canvas_announcements","description":"Recent course announcements with full message HTML (Canvas defaults to the last two weeks). Pass courseid to limit to one course. Older announcements can be read by topicid with canvas_discussion.","inputSchema":{"type":"object","properties":{"courseid":course}},"annotations":{"readOnlyHint":true}}),
        json!({"name":"canvas_assignments","description":"Assignments, full instructions, own submission summary and due dates for a Canvas course. Use canvas_assignment for the rubric and canvas_assignment_status for feedback/history. Prefer canvas_deadlines for a cross-course due list.","inputSchema":{"type":"object","properties":{"courseid":course},"required":["courseid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"canvas_grades","description":"Visible grades for the connected student in a Canvas course.","inputSchema":{"type":"object","properties":{"courseid":course},"required":["courseid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"canvas_files","description":"Files in a Canvas course. Pass file id to canvas_file to read a document or obtain a user-openable PDF link in links.download; do not share internal file URLs.","inputSchema":{"type":"object","properties":{"courseid":course},"required":["courseid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"canvas_file","description":"Use fileid from canvas_files; pass courseid when known to attach local study notes to that course. Off-site files must be opened on the school site.","inputSchema":{"type":"object","properties":{"fileid":{"type":"integer","minimum":1},"courseid":{"type":"integer","minimum":1,"description":"Course id from canvas_files when known, to organize local study memory."},"format":{"type":"string","enum":["file","text","images"]},"find":{"type":"string"},"page_from":{"type":"integer","minimum":1},"page_to":{"type":"integer","minimum":1}},"required":["fileid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"canvas_calendar","description":"Upcoming Canvas calendar events for the student. Prefer canvas_deadlines for due work.","annotations":{"readOnlyHint":true}}),
        json!({"name":"canvas_deadlines","description":"Upcoming due work from assignments, Classic Quizzes and the Canvas upcoming-events feed, sorted by date. Prefer this for due work.","inputSchema":{"type":"object","properties":{"days":{"type":"integer","minimum":1,"maximum":365,"description":"How many days ahead to look (default 60)."},"courseids":{"type":"array","items":{"type":"integer","minimum":1}}}},"annotations":{"readOnlyHint":true}}),
    ];
    for tool in &mut tools {
        if matches!(
            tool["name"].as_str(),
            Some(
                "canvas_my_courses"
                    | "canvas_announcements"
                    | "canvas_assignments"
                    | "canvas_grades"
                    | "canvas_files"
                    | "canvas_calendar"
            )
        ) {
            if tool.get("inputSchema").is_none() {
                tool["inputSchema"] = json!({"type":"object","properties":{}});
            }
            student_tools::add_paging(tool);
        }
    }
    tools.extend(student_tools::tools());
    tools
}

pub(crate) fn dispatch(client: &CanvasClient, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "canvas_status" => client.whoami(),
        "canvas_my_courses" => client.courses_page(&Page::from_args(args)?),
        "canvas_announcements" => {
            let courseid = match args.get("courseid") {
                None | Some(Value::Null) => None,
                _ => Some(require_integer(args, "courseid")?),
            };
            client.announcements(courseid, &Page::from_args(args)?)
        }
        "canvas_assignments" => {
            client.assignments(require_integer(args, "courseid")?, &Page::from_args(args)?)
        }
        "canvas_grades" => {
            client.grades(require_integer(args, "courseid")?, &Page::from_args(args)?)
        }
        "canvas_files" => client.files(require_integer(args, "courseid")?, &Page::from_args(args)?),
        "canvas_calendar" => client.calendar(&Page::from_args(args)?),
        "canvas_deadlines" => {
            let days = args.get("days").and_then(json_i64).unwrap_or(60);
            let courseids = optional_i64_list(args.get("courseids"))?;
            client.deadlines(days, courseids)
        }
        _ => student_tools::dispatch(client, name, args),
    }
}
