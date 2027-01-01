use super::*;
use crate::mcp::accounts::student_status;

#[test]
fn profile_names_identify_people_across_platforms_without_becoming_ids() {
    let settings: Settings = serde_json::from_value(json!({
        "moodle": {"url":"https://school.example", "token":"moodle-secret"},
        "brightspace": {"url":"https://school.example", "token":"brightspace-secret"},
        "account_names": {"moodle/moodle":"Léa", "brightspace/brightspace":"Alex"}
    }))
    .unwrap();
    let status = student_status(&settings).unwrap();
    assert_eq!(status["accounts"][0]["name"], "Léa");
    assert_eq!(status["accounts"][0]["service"], "moodle");
    assert_eq!(status["accounts"][0]["account_id"], "moodle");
    assert_eq!(status["accounts"][1]["name"], "Alex");
    assert_eq!(status["accounts"][1]["service"], "brightspace");
    assert!(!status.to_string().contains("secret"));
    // Names are discoverable metadata, never a replacement for stable account IDs.
    assert_eq!(
        dispatch_tool(
            &settings,
            "moodle_my_courses",
            &json!({"account_id":"Alex"})
        )["isError"],
        true
    );
    let mut duplicate = settings;
    duplicate
        .account_names
        .insert("brightspace/brightspace".into(), "Léa".into());
    let accounts = student_status(&duplicate).unwrap()["accounts"]
        .as_array()
        .unwrap()
        .clone();
    assert!(accounts.iter().all(|account| account["name"] == "Léa"));
    assert_ne!(accounts[0]["account_id"], accounts[1]["account_id"]);
}

#[test]
fn multiple_accounts_require_explicit_routing_and_do_not_leak_tokens() {
    let (url, worker) = crate::moodle::tests::server(vec![json!([])]);
    let settings = Settings {
        moodle: Some(MoodleSettings {
            url: Some("https://unused.example".into()),
            token: Some("first-secret".into()),
        }),
        accounts: vec![crate::config::Account {
            id: "second".into(),
            service: "moodle".into(),
            moodle: Some(MoodleSettings {
                url: Some(url),
                token: Some("second-secret".into()),
            }),
            omnivox: None,
            brightspace: None,
            canvas: None,
            ecoledirecte: None,
            pronote: None,
        }],
        ..Default::default()
    };
    let status = student_status(&settings).unwrap();
    assert_eq!(status["accounts"].as_array().unwrap().len(), 2);
    assert!(status["accounts"][0].get("allowWrite").is_none());
    assert!(!status.to_string().contains("secret"));
    for args in [
        json!({"courseid": 1}),
        json!({"courseid": 1, "account_id": "missing"}),
    ] {
        assert_eq!(
            dispatch_tool(&settings, "moodle_course_content", &args)["isError"],
            true
        );
    }
    let result = dispatch_tool(
        &settings,
        "moodle_course_content",
        &json!({"courseid": 1, "account_id": "second"}),
    );
    assert_eq!(result["isError"], false);
    let requests = worker.join().unwrap();
    assert!(requests[0].contains("wstoken=second-secret"));
    assert!(!requests[0].contains("first-secret"));
    let mut extra_only = settings;
    extra_only.moodle = None;
    assert!(tool_definitions(&extra_only)
        .iter()
        .any(|t| t["name"] == "moodle_course_content"));
}

fn two_moodle_accounts() -> Settings {
    Settings {
        moodle: Some(MoodleSettings {
            url: Some("https://moodle.polymtl.ca".into()),
            token: Some("first-secret".into()),
        }),
        accounts: vec![crate::config::Account {
            id: "second".into(),
            service: "moodle".into(),
            moodle: Some(MoodleSettings {
                url: Some("https://moodle.umontreal.ca".into()),
                token: Some("second-secret".into()),
            }),
            omnivox: None,
            brightspace: None,
            canvas: None,
            ecoledirecte: None,
            pronote: None,
        }],
        account_names: [
            ("moodle/moodle".into(), "Léa".into()),
            ("moodle/second".into(), "Thomas".into()),
        ]
        .into_iter()
        .collect(),
        ..Default::default()
    }
}

#[test]
fn several_enabled_accounts_require_account_id_in_the_tool_schema() {
    let settings = two_moodle_accounts();
    let discovered = dispatch_tool(
        &settings,
        "student_call",
        &json!({"service":"moodle","query":"moodle_deadlines"}),
    );
    let deadlines = &discovered["structuredContent"]["tools"][0];
    assert_eq!(
        deadlines["inputSchema"]["properties"]["account_id"]["enum"],
        json!(["moodle", "second"])
    );
    assert!(deadlines["inputSchema"]["required"]
        .as_array()
        .unwrap()
        .iter()
        .any(|value| value == "account_id"));
    let description = deadlines["inputSchema"]["properties"]["account_id"]["description"]
        .as_str()
        .unwrap();
    assert!(description.contains("Léa — moodle.polymtl.ca (moodle)"));
    assert!(description.contains("Thomas — moodle.umontreal.ca (second)"));
    let shared = tool_definitions(&settings)
        .into_iter()
        .find(|tool| tool["name"] == "student_deadlines")
        .unwrap();
    assert_eq!(
        shared["inputSchema"]["properties"]["account_id"],
        deadlines["inputSchema"]["properties"]["account_id"],
    );
    assert_eq!(
        shared["inputSchema"]["required"],
        json!(["service", "account_id"])
    );
    let init = handle_message(
        &settings,
        &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
    )
    .unwrap();
    let instructions = init["result"]["instructions"].as_str().unwrap();
    assert!(instructions.contains("account_id=moodle"));
    assert!(instructions.contains("account_id=second"));
    assert!(instructions.contains("Léa"));
    assert!(instructions.contains("Thomas"));
    let status = student_status(&settings).unwrap();
    assert_eq!(status["accounts"].as_array().unwrap().len(), 2);
    let ambiguous = dispatch_tool(&settings, "student_deadlines", &json!({"service":"moodle"}));
    assert_eq!(ambiguous["isError"], true);
    assert!(ambiguous["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("provide account_id"));
}

#[test]
fn disabling_one_account_keeps_the_other_and_hides_the_disabled_id() {
    let mut settings = two_moodle_accounts();
    settings.disabled_accounts = vec!["moodle/second".into()];
    let deadlines = tool_definitions(&settings)
        .into_iter()
        .find(|tool| tool["name"] == "student_deadlines")
        .unwrap();
    assert!(deadlines["inputSchema"]["properties"]["account_id"]
        .get("enum")
        .is_none());
    assert_eq!(
        student_status(&settings).unwrap()["accounts"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        dispatch_tool(&settings, "moodle_status", &json!({"account_id": "second"}))["isError"],
        true
    );
    assert_eq!(
        dispatch_tool(
            &settings,
            "student_deadlines",
            &json!({"service":"moodle","account_id":"second"})
        )["isError"],
        true
    );
    let init = handle_message(
        &settings,
        &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
    )
    .unwrap();
    let instructions = init["result"]["instructions"].as_str().unwrap();
    assert!(instructions.contains("Léa"));
    assert!(!instructions.contains("Thomas"));
    assert!(!instructions.contains("account_id=second"));
}

#[test]
fn omnivox_instructions_route_professor_absence_to_mio() {
    let settings = Settings {
        omnivox: Some(crate::config::OmnivoxSettings {
            url: Some("https://college.omnivox.ca".into()),
            token: Some("test".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let init = handle_message(
        &settings,
        &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
    )
    .unwrap();
    let instructions = init["result"]["instructions"].as_str().unwrap();
    assert!(instructions.contains("MIO"));
    assert!(instructions.contains("absence"));
    assert!(instructions.contains("MIO = messages"));
    let tools = tool_definitions(&settings);
    for name in [
        "omnivox_mio_search",
        "omnivox_mio_messages",
        "omnivox_mio_folders",
        "omnivox_cancelled_classes",
        "omnivox_calendar_page",
        "omnivox_announcements",
        "omnivox_teachers",
    ] {
        let tool = tools.iter().find(|tool| tool["name"] == name).unwrap();
        let description = tool["description"].as_str().unwrap().to_lowercase();
        assert!(
            description.contains("absence") || description.contains("leave"),
            "{name} description does not mention absence/leave: {description}"
        );
    }
}

#[test]
fn student_screenshot_is_read_only_and_requires_a_browser_profile() {
    let settings = Settings {
        moodle: Some(MoodleSettings {
            url: Some("https://moodle.example.org".into()),
            token: Some("api-token".into()),
        }),
        ..Default::default()
    };
    let tools = tool_definitions(&settings);
    let screenshot = tools
        .iter()
        .find(|tool| tool["name"] == "student_screenshot")
        .unwrap();
    assert_eq!(screenshot["annotations"]["readOnlyHint"], true);
    assert_eq!(
        screenshot["inputSchema"]["properties"]["service"]["enum"],
        json!([
            "moodle",
            "omnivox",
            "brightspace",
            "canvas",
            "ecoledirecte",
            "pronote"
        ])
    );
    let result = dispatch_tool(
        &settings,
        "student_screenshot",
        &json!({"service":"moodle"}),
    );
    assert_eq!(result["isError"], true);
    assert!(result["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("saved browser session"));
    let missing = dispatch_tool(
        &Settings::default(),
        "student_screenshot",
        &json!({"service":"moodle"}),
    );
    assert_eq!(missing["isError"], true);
}

#[test]
fn disabled_service_tools_stay_listed_but_calls_are_refused() {
    let mut settings = Settings {
        moodle: Some(MoodleSettings {
            url: Some("https://moodle.example.org".into()),
            token: Some("saved-token".into()),
        }),
        ..Default::default()
    };
    let before = tool_definitions(&settings);
    settings.disabled_services = vec!["moodle".into()];
    let tools = tool_definitions(&settings);
    assert_eq!(tools, before);
    assert_eq!(tools[0]["name"], "student_status");
    assert_eq!(tools[1]["name"], "student_resources");
    assert_eq!(tools[2]["name"], "student_screenshot");
    assert!(tools.iter().any(|tool| tool["name"] == "moodle_search"));
    let status = student_status(&settings).unwrap();
    assert_eq!(status["services"], json!([]));
    assert_eq!(status["accounts"], json!([]));
    let call = dispatch_tool(&settings, "moodle_status", &json!({}));
    assert_eq!(call["isError"], true);
    assert!(call["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("service is disabled"));
    let shared = dispatch_tool(&settings, "student_courses", &json!({"service":"moodle"}));
    assert_eq!(shared, call);
    assert!(settings.moodle().is_some());
}
