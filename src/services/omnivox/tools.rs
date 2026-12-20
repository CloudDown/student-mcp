//! Native descriptions and routing for the gateway and mobile endpoints.
use super::{files, optional_course_id, reads, require_course_id, writes, OmnivoxClient};
use serde_json::{json, Value};

pub fn tools() -> Vec<Value> {
    let mut tools = vec![
        json!({"name":"omnivox_status","description":"Check the connected Omnivox / Léa account."}),
        json!({"name":"omnivox_my_courses","description":"List the connected student's Omnivox / Léa courses for the current term. course_id values are strings (e.g. 2434K5EM.1011), not integers."}),
        json!({"name":"omnivox_schedule","description":"Get the connected student's static weekly Omnivox timetable. A timetable is not an absence notice; search MIO for a professor's leave."}),
        json!({"name":"omnivox_course_documents","description":"List Léa documents for one Omnivox course. Use IdDocCoursDocument as file_id with omnivox_file to read a document or obtain a user-openable PDF link in links.download; do not share internal file URLs.","inputSchema":{"type":"object","properties":{"course_id":{"type":"string","description":"String course id from omnivox_my_courses, e.g. 2434K5EM.1011."}},"required":["course_id"]}}),
        json!({"name":"omnivox_assignments","description":"List Omnivox assignments. Omit course_id for a summary of every course. Prefer omnivox_deadlines for due work.","inputSchema":{"type":"object","properties":{"course_id":{"type":"string","description":"String course id from omnivox_my_courses."}}}}),
        json!({"name":"omnivox_grades","description":"Get Omnivox grades. Omit course_id for a summary of every course. Direct mobile per-evaluation numeric grades, points and weights use fixed-point x100 (8840 = 88.40); null and 2147483647/-2147483648 mean no value, not a grade.","inputSchema":{"type":"object","properties":{"course_id":{"type":"string","description":"String course id from omnivox_my_courses."}}}}),
        json!({"name":"omnivox_calendar","description":"College calendar page: holidays and posted dates. Optional range is supported only via the MCP gateway; omit it for a direct college login. A calendar event is not an absence notice; search MIO for a professor's leave. Prefer omnivox_deadlines for assignment due work.","inputSchema":{"type":"object","properties":{"range":{"type":"string","enum":["today","week","month","all"]}}}}),
        json!({"name":"omnivox_deadlines","description":"Upcoming Léa assignment due dates, sorted by time. Prefer this for due work. Pass course_ids to limit the scan.","inputSchema":{"type":"object","properties":{"days":{"type":"integer","minimum":1,"maximum":365,"description":"How many days ahead to look (default 60)."},"course_ids":{"type":"array","items":{"type":"string","description":"String course id from omnivox_my_courses, e.g. 2434K5EM.1011."}}}}}),
    ];
    for tool in &mut tools {
        let name = tool["name"].as_str().unwrap_or("");
        if matches!(
            name,
            "omnivox_my_courses"
                | "omnivox_course_documents"
                | "omnivox_assignments"
                | "omnivox_grades"
                | "omnivox_schedule"
        ) {
            if tool.get("inputSchema").is_none() {
                tool["inputSchema"] = json!({"type":"object","properties":{}});
            }
            tool["inputSchema"]["properties"]["term"] = reads::term_schema();
        }
    }
    tools.extend(reads::tools());
    tools.push(files::tool());
    for tool in &mut tools {
        tool["annotations"] = json!({"readOnlyHint":true});
    }
    tools.extend(writes::tools());
    tools
}

pub fn dispatch(client: &OmnivoxClient, name: &str, args: &Value) -> Result<Value, String> {
    if let Some(result) = writes::dispatch(client, name, args) {
        return result;
    }
    if name == "omnivox_file" {
        return files::read(client, args, &crate::delivery::FileQuery::from_args(args)?);
    }
    if let Some((path, mut body)) = reads::request(name, args)? {
        // Several mobile endpoints do not interpret an empty term as current.
        // Resolve the actual server-selected term instead of guessing its cycle.
        if path != "LeaCommun/GetDefaultModel" {
            for key in ["AnSession", "anSession"] {
                if body.get(key).and_then(Value::as_str) == Some("") {
                    body[key] = json!(client.resolve_term("")?);
                }
            }
        }
        let value = reads::compact(name, client.mobl(path, body)?);
        return if name == "omnivox_mio_search" {
            reads::search_page(value, args)
        } else if name == "omnivox_terms" {
            Ok(
                json!({"current_term":OmnivoxClient::current_term(&value)?,"available_terms":value.get("AnSessionDisponible")}),
            )
        } else {
            Ok(value)
        };
    }
    let result = match name {
        "omnivox_status" => client.status(),
        "omnivox_my_courses" => client.courses(),
        "omnivox_course_documents" => client.documents(&require_course_id(args)?),
        "omnivox_assignments" => client.assignments(optional_course_id(args)?.as_deref()),
        "omnivox_grades" => client.grades(optional_course_id(args)?.as_deref()),
        "omnivox_final_grades" => client.final_grades(),
        "omnivox_schedule" => client.schedule(),
        "omnivox_calendar" => client.calendar(optional_range(args)?.as_deref()),
        "omnivox_deadlines" => {
            let days = args.get("days").and_then(Value::as_i64).unwrap_or(60);
            client.deadlines(days, optional_course_ids(args)?)
        }
        _ => Err("Unknown Omnivox tool.".into()),
    };
    result.map(|value| reads::compact(name, value))
}

fn optional_course_ids(args: &Value) -> Result<Option<Vec<String>>, String> {
    let Some(value) = args.get("course_ids") else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(items) = value.as_array() else {
        return Err("Provide course_ids as an array of course_id strings.".into());
    };
    if items.is_empty() {
        return Ok(None);
    }
    let mut ids = Vec::with_capacity(items.len());
    for item in items {
        let id = item
            .as_str()
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| "Provide course_ids as an array of course_id strings.".to_string())?;
        if id.len() > 64 || id.contains(['/', '\\', ' ', '?', '#', '&', ':']) || id.contains("..") {
            return Err("Provide a valid Omnivox course_id.".into());
        }
        ids.push(id.to_string());
    }
    Ok(Some(ids))
}

fn optional_range(args: &Value) -> Result<Option<String>, String> {
    let Some(value) = args.get("range") else {
        return Ok(None);
    };
    let Some(range) = value.as_str() else {
        return Err("Provide range as today, week, month or all.".into());
    };
    if !matches!(range, "today" | "week" | "month" | "all") {
        return Err("Provide range as today, week, month or all.".into());
    }
    Ok(Some(range.to_string()))
}
