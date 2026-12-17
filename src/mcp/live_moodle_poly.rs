use super::*;
use crate::config::{MoodleSettings, Settings};
use serde_json::json;

fn live_settings() -> Option<Settings> {
    let path = dirs_next_home()?.join(".student-mcp.json");
    let raw = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let url = value.pointer("/moodle/url")?.as_str()?.to_string();
    let token = value.pointer("/moodle/token")?.as_str()?.to_string();
    if token.is_empty() || !url.contains("polymtl") {
        return None;
    }
    Some(Settings {
        moodle: Some(MoodleSettings {
            url: Some(url),
            token: Some(token),
        }),
        ..Default::default()
    })
}

fn dirs_next_home() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(std::path::PathBuf::from)
}

fn text(result: &serde_json::Value) -> String {
    result["content"][0]["text"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

#[test]
#[ignore = "hits the real Polytechnique Moodle with the local student token"]
fn live_student_tool_matrix() {
    let Some(settings) = live_settings() else {
        eprintln!("skip: no local polymtl moodle config");
        return;
    };
    let status = dispatch_tool(&settings, "moodle_status", &json!({}));
    assert_eq!(status["isError"], false, "{status}");
    let courses = dispatch_tool(&settings, "moodle_my_courses", &json!({}));
    assert_eq!(courses["isError"], false, "{courses}");
    let courseid = serde_json::from_str::<serde_json::Value>(&text(&courses))
        .ok()
        .and_then(|value| value["courses"][0]["id"].as_i64())
        .expect("course id");

    for (name, args) in [
        ("moodle_search", json!({"query": "chimie"})),
        ("moodle_deadlines", json!({"days": 90})),
        ("moodle_notifications", json!({"limit": 5})),
        ("moodle_messages", json!({"limit": 5})),
        ("moodle_announcements", json!({"limit": 5})),
        ("moodle_forums", json!({"courseids": [courseid]})),
        ("moodle_course_content", json!({"courseid": courseid})),
        ("moodle_resources", json!({"courseid": courseid})),
        ("moodle_assignments", json!({"courseids": [courseid]})),
        ("moodle_quizzes", json!({"courseids": [courseid]})),
        ("moodle_grades", json!({})),
        ("moodle_grades", json!({"courseid": courseid})),
        ("moodle_calendar", json!({})),
        ("moodle_completion", json!({"courseid": courseid})),
        (
            "moodle_api_functions",
            json!({"query": "forum", "limit": 5}),
        ),
    ] {
        let result = dispatch_tool(&settings, name, &args);
        assert_eq!(result["isError"], false, "{name} {args} => {result}");
    }

    let quizzes = dispatch_tool(
        &settings,
        "moodle_quizzes",
        &json!({"courseids": [courseid]}),
    );
    let quizid = serde_json::from_str::<serde_json::Value>(&text(&quizzes))
        .ok()
        .and_then(|value| value["quizzes"][0]["id"].as_i64());
    if let Some(quizid) = quizid {
        let result = dispatch_tool(&settings, "moodle_quiz_status", &json!({"quizid": quizid}));
        assert_eq!(result["isError"], false, "{result}");
    }

    let assigns = dispatch_tool(&settings, "moodle_assignments", &json!({}));
    let summary = serde_json::from_str::<serde_json::Value>(&text(&assigns)).unwrap();
    assert!(summary["assignments"].is_array(), "{summary}");
    let assignid = summary["assignments"][0]["id"].as_i64();
    if let Some(assignid) = assignid {
        let result = dispatch_tool(
            &settings,
            "moodle_assignment_status",
            &json!({"assignid": assignid}),
        );
        assert_eq!(result["isError"], false, "{result}");
    }

    let forums = dispatch_tool(
        &settings,
        "moodle_forums",
        &json!({"courseids": [courseid]}),
    );
    let forumid = serde_json::from_str::<serde_json::Value>(&text(&forums))
        .ok()
        .and_then(|value| value["forums"][0]["id"].as_i64());
    if let Some(forumid) = forumid {
        let discussions = dispatch_tool(
            &settings,
            "moodle_forum_discussions",
            &json!({"forumid": forumid, "limit": 3}),
        );
        assert_eq!(discussions["isError"], false, "{discussions}");
        if let Some(discussionid) = serde_json::from_str::<serde_json::Value>(&text(&discussions))
            .ok()
            .and_then(|value| value["discussions"][0]["discussionid"].as_i64())
        {
            let posts = dispatch_tool(
                &settings,
                "moodle_forum_posts",
                &json!({"discussionid": discussionid}),
            );
            assert_eq!(posts["isError"], false, "{posts}");
        }
    }

    let messages = dispatch_tool(&settings, "moodle_messages", &json!({"limit": 3}));
    if let Some(conversationid) = serde_json::from_str::<serde_json::Value>(&text(&messages))
        .ok()
        .and_then(|value| value["conversations"][0]["id"].as_i64())
    {
        let result = dispatch_tool(
            &settings,
            "moodle_conversation_messages",
            &json!({"conversationid": conversationid, "limit": 5}),
        );
        assert_eq!(result["isError"], false, "{result}");
    }
}
