//! Aggregate assignments, quizzes and calendar events with explicit coverage.
use super::{courseids_payload, plain_text, unix_now, MoodleClient};
use serde_json::{json, Value};

impl MoodleClient {
    /// Upcoming deadlines from assignments, quizzes and the Moodle calendar/action feed.
    pub fn deadlines(
        &self,
        days: i64,
        courseids: Option<Vec<i64>>,
        include_expired: bool,
    ) -> Result<Value, String> {
        let days = days.clamp(1, 365);
        let now = unix_now();
        let start = if include_expired {
            now.saturating_sub(days * 86_400)
        } else {
            now
        };
        let until = now + days * 86_400;
        let filter = courseids_payload(courseids.as_deref());
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        let mut read_source = |function: &str, args: &Value, field: &str| match self
            .call(function, args)
        {
            Ok(value) if value.get(field).is_some_and(Value::is_array) => {
                if let Some(items) = value["warnings"].as_array().filter(|w| !w.is_empty()) {
                    warnings.push(json!({"source":function,"count":items.len(),
                            "note":"Moodle reported warnings. Some activities may be inaccessible."}));
                }
                value
            }
            outcome => {
                let message = outcome
                    .err()
                    .unwrap_or_else(|| format!("Missing {field} array."));
                errors.push(json!({"source": function, "error": message}));
                json!({})
            }
        };
        let assignments = read_source("mod_assign_get_assignments", &filter, "courses");
        let quizzes = read_source("mod_quiz_get_quizzes_by_courses", &filter, "quizzes");
        let calendar = read_source(
            "core_calendar_get_calendar_upcoming_view",
            &json!({}),
            "events",
        );
        // Bound work, but expose the cursor whenever the result is incomplete.
        let mut action_events = Vec::new();
        let mut cursor = 0;
        let mut next_action_id = None;
        for page in 0..10 {
            let actions = read_source(
                "core_calendar_get_action_events_by_timesort",
                &json!({"timesortfrom": start,
                    "timesortto": until, "limitnum": 50, "aftereventid": cursor}),
                "events",
            );
            let Some(events) = actions.get("events").and_then(Value::as_array) else {
                next_action_id = Some(cursor);
                break;
            };
            action_events.extend(events.iter().cloned());
            if events.len() < 50 {
                break;
            }
            let next = events.last().and_then(|event| event["id"].as_i64());
            match next {
                Some(id) if id > 0 && id != cursor => {
                    cursor = id;
                    if page == 9 {
                        next_action_id = Some(cursor);
                    }
                }
                _ => {
                    next_action_id = Some(cursor);
                    break;
                }
            }
        }
        if errors.len() == 4 && action_events.is_empty() {
            return Err(format!("All deadline sources failed: {}", json!(errors)));
        }

        let mut items = Vec::new();
        let mut seen = std::collections::HashSet::new();
        // A site-wide event has no course. It belongs only in an unfiltered feed.
        let course_filter = courseids
            .filter(|ids| !ids.is_empty())
            .map(|ids| ids.into_iter().collect::<std::collections::HashSet<_>>());
        let in_scope = |id: Option<i64>| {
            course_filter
                .as_ref()
                .is_none_or(|ids| id.is_some_and(|id| ids.contains(&id)))
        };

        for course in assignments
            .get("courses")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
        {
            let course_id = course.get("id").and_then(Value::as_i64);
            if !in_scope(course_id) {
                continue;
            }
            let shortname = course
                .get("shortname")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            for assignment in course
                .get("assignments")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
            {
                let due = assignment
                    .get("duedate")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                if due <= 0 || due < start || due > until {
                    continue;
                }
                let id = assignment.get("id").and_then(Value::as_i64).unwrap_or(0);
                let key = format!("assign:{id}");
                if !seen.insert(key.clone()) {
                    continue;
                }
                items.push(json!({
                    "kind": "assignment",
                    "id": id,
                    "name": assignment.get("name"),
                    "courseid": course_id,
                    "course": shortname,
                    "time": due,
                    "opens": assignment.get("allowsubmissionsfromdate"),
                    "cmid": assignment.get("cmid"),
                }));
            }
        }

        for quiz in quizzes
            .get("quizzes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
        {
            let course_id = quiz.get("course").and_then(Value::as_i64);
            if !in_scope(course_id) {
                continue;
            }
            let close = quiz.get("timeclose").and_then(Value::as_i64).unwrap_or(0);
            let open = quiz.get("timeopen").and_then(Value::as_i64).unwrap_or(0);
            let time = if close > 0 {
                close
            } else if open >= now && open <= until {
                open
            } else {
                0
            };
            if time <= 0 || time < start || time > until {
                continue;
            }
            let id = quiz.get("id").and_then(Value::as_i64).unwrap_or(0);
            let key = format!("quiz:{id}");
            if !seen.insert(key) {
                continue;
            }
            items.push(json!({
                "kind": "quiz",
                "id": id,
                "name": quiz.get("name"),
                "courseid": course_id,
                "time": time,
                "opens": open,
                "closes": close,
                "timelimit": quiz.get("timelimit"),
                "cmid": quiz.get("coursemodule"),
            }));
        }

        for event in calendar
            .get("events")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .chain(action_events)
        {
            let time = event
                .get("timesort")
                .or_else(|| event.get("timestart"))
                .and_then(Value::as_i64)
                .unwrap_or(0);
            if time <= 0 || time < start || time > until {
                continue;
            }
            let course_id = event
                .get("course")
                .and_then(|course| course.get("id"))
                .and_then(Value::as_i64)
                .or_else(|| event["courseid"].as_i64());
            if !in_scope(course_id) {
                continue;
            }
            let event_id = event.get("id").and_then(Value::as_i64).unwrap_or(0);
            let module = event
                .get("modulename")
                .and_then(Value::as_str)
                .unwrap_or("event");
            let event_type = event.get("eventtype").and_then(Value::as_str).unwrap_or("");
            if event_type == "auth_outage" {
                continue;
            }
            let instance = event.get("instance").and_then(Value::as_i64).unwrap_or(0);
            if instance > 0
                && ((module == "assign" && seen.contains(&format!("assign:{instance}")))
                    || (module == "quiz" && seen.contains(&format!("quiz:{instance}"))))
            {
                continue;
            }
            let key = format!("event:{module}:{event_id}:{time}");
            if !seen.insert(key) {
                continue;
            }
            let course_name = event
                .get("course")
                .and_then(|course| {
                    course
                        .get("shortname")
                        .or_else(|| course.get("fullname"))
                        .and_then(Value::as_str)
                })
                .map(str::to_string);
            items.push(json!({
                "kind": event.get("eventtype").cloned().unwrap_or_else(|| json!("event")),
                "id": event_id,
                "name": plain_text(event.get("name").and_then(Value::as_str).unwrap_or("")),
                "courseid": course_id,
                "course": course_name,
                "time": time,
                "module": module,
                "action": event.get("action").and_then(|action| action.get("name")),
                "url": event.get("action").and_then(|action| action.get("url")).or_else(|| event.get("url")),
            }));
        }

        items.sort_by(|left, right| {
            let left_time = left.get("time").and_then(Value::as_i64).unwrap_or(0);
            let right_time = right.get("time").and_then(Value::as_i64).unwrap_or(0);
            left_time.cmp(&right_time)
        });
        Ok(json!({
            "from": start,
            "until": until,
            "windowStart": start,
            "windowEnd": until,
            "includeExpired": include_expired,
            "days": days,
            "partial": !errors.is_empty() || !warnings.is_empty() || next_action_id.is_some(),
            "errors": errors,
            "warnings": warnings,
            "actionEventsNextAfterEventId": next_action_id,
            "coverage": "Assignments and quizzes plus the upcoming calendar view and paged action events. The upcoming view is limited by the school's calendar settings.",
            "count": items.len(),
            "deadlines": items
        }))
    }
}
