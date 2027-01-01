use super::*;
use crate::mcp::{catalogue, documents::is_file_tool, schema::base_tool_definitions};

#[test]
fn student_call_lists_and_routes_read_only_tools() {
    let settings = Settings {
        omnivox: Some(crate::config::OmnivoxSettings {
            url: Some("https://college.omnivox.ca".into()),
            token: Some("test".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let listed = dispatch_tool(&settings, "student_call", &json!({"service":"omnivox"}));
    assert_eq!(listed["isError"], false);
    let tools = listed["structuredContent"]["tools"].as_array().unwrap();
    assert!(tools
        .iter()
        .any(|tool| tool["name"] == "omnivox_mio_search"));
    assert!(!tools.iter().any(|tool| tool["name"] == "omnivox_mio_send"));

    let refused = dispatch_tool(
        &settings,
        "student_call",
        &json!({"service":"omnivox","tool":"omnivox_mio_send","args":{}}),
    );
    assert_eq!(refused["isError"], true);
    assert!(refused["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("read-only"));

    let unknown = dispatch_tool(
        &settings,
        "student_call",
        &json!({"service":"omnivox","tool":"omnivox_missing"}),
    );
    assert_eq!(unknown["isError"], true);

    let (url, worker) = crate::moodle::tests::server(vec![json!({
        "sitename":"Demo",
        "username":"student",
        "userid":1,
        "functions":[]
    })]);
    let settings = Settings {
        moodle: Some(crate::config::MoodleSettings {
            url: Some(url),
            token: Some("test".into()),
        }),
        ..Default::default()
    };
    let routed = dispatch_tool(
        &settings,
        "student_call",
        &json!({"service":"moodle","tool":"moodle_status","args":{}}),
    );
    assert_eq!(routed["isError"], false);
    assert!(routed["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("Demo"));
    worker.join().unwrap();

    let mut disabled = settings;
    disabled.disabled_services = vec!["moodle".into()];
    let blocked = dispatch_tool(
        &disabled,
        "student_call",
        &json!({"service":"moodle","tool":"moodle_status"}),
    );
    assert_eq!(blocked["isError"], true);
    assert!(blocked["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("disabled"));
}

#[test]
fn every_advertised_tool_has_an_object_input_schema() {
    let mut settings = Settings::default();
    for enabled in 0..8 {
        settings.brightspace = (enabled & 4 != 0).then(|| crate::config::BrightspaceSettings {
            url: Some("https://school.example".into()),
            token: Some("test-token".into()),
        });
        settings.omnivox = (enabled & 2 != 0).then(|| crate::config::OmnivoxSettings {
            url: Some("http://127.0.0.1:3000".into()),
            token: Some("test-token".into()),
            ..Default::default()
        });
        settings.moodle = (enabled & 1 != 0).then(|| MoodleSettings {
            url: Some("https://moodle.example.org".into()),
            token: Some("test-token".into()),
        });
        let reply = handle_message(
            &settings,
            &json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/list"
            }),
        )
        .unwrap();
        let tools = reply["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), tool_definitions(&settings).len());
        for tool in tools {
            assert_eq!(
                tool["inputSchema"]["type"], "object",
                "invalid tool: {}",
                tool["name"]
            );
            assert!(tool["inputSchema"]["properties"].is_object());
            let name = tool["name"].as_str().unwrap_or("");
            if matches!(
                name,
                "moodle_course_content"
                    | "moodle_course_updates"
                    | "moodle_resources"
                    | "moodle_file"
                    | "moodle_search"
                    | "moodle_assignment_status"
                    | "moodle_quiz_status"
                    | "moodle_forum_discussions"
                    | "moodle_forum_posts"
                    | "moodle_conversation_messages"
                    | "moodle_completion"
                    | "moodle_api_schema"
                    | "moodle_api_call"
                    | "brightspace_course_content"
                    | "brightspace_file"
                    | "brightspace_grades"
                    | "brightspace_assignments"
                    | "brightspace_assignment_status"
                    | "brightspace_assignment_submit"
                    | "brightspace_quizzes"
                    | "brightspace_quiz_status"
                    | "brightspace_news"
                    | "omnivox_course_documents"
            ) {
                assert!(
                    tool["inputSchema"]["required"].is_array()
                        || (is_file_tool(name) && tool["inputSchema"]["anyOf"].is_array()),
                    "{name} is missing required"
                );
                assert!(tool["inputSchema"]["properties"].get("required").is_none());
            }
        }
    }
}

#[test]
fn document_tools_direct_agents_to_shareable_pdf_links() {
    let tools = tool_definitions(&four_services());
    let shared = tools
        .iter()
        .find(|tool| tool["name"] == "student_file")
        .unwrap();
    assert!(shared["description"]
        .as_str()
        .unwrap()
        .contains("links.download"));
    assert!(shared["description"]
        .as_str()
        .unwrap()
        .contains("nextPageFrom"));
    assert_eq!(
        shared["inputSchema"]["properties"]["kind"]["enum"],
        json!([
            "document",
            "assignment_instruction",
            "submission",
            "corrected",
            "mio_attachment",
            "college_document"
        ])
    );
    for service in ["moodle", "omnivox", "brightspace", "canvas"] {
        let name = format!("{service}_file");
        assert!(!tools.iter().any(|tool| tool["name"] == name));
        let definition = catalogue::platform_tools(service)
            .find(|tool| tool["name"] == name)
            .unwrap();
        assert!(
            definition["description"]
                .as_str()
                .unwrap()
                .contains("links.download"),
            "{name}"
        );
    }
}

fn four_services() -> Settings {
    Settings {
        moodle: Some(MoodleSettings {
            url: Some("https://moodle.example.org".into()),
            token: Some("test-token".into()),
        }),
        brightspace: Some(crate::config::BrightspaceSettings {
            url: Some("https://school.example".into()),
            token: Some("test-token".into()),
        }),
        omnivox: Some(crate::config::OmnivoxSettings {
            url: Some("https://school.omnivox.ca".into()),
            token: Some("test-token".into()),
            ..Default::default()
        }),
        canvas: Some(crate::config::CanvasSettings {
            url: Some("https://canvas.example.org".into()),
            token: Some("test-token".into()),
        }),
        ..Default::default()
    }
}

#[test]
fn compact_catalogue_keeps_specialties_and_writes_direct_and_legacy_reads_callable() {
    let settings = four_services();
    let tools = tool_definitions(&settings);
    let full = base_tool_definitions();
    assert!(tools.len() * 4 <= full.len() * 3);
    let bytes = serde_json::to_vec(&tools).unwrap().len();
    let full_bytes = serde_json::to_vec(&full).unwrap().len();
    assert!(bytes * 5 <= full_bytes * 4, "{bytes} of {full_bytes} bytes");
    assert!(!tools.iter().any(|tool| tool["name"] == "student_call"));
    assert!(!connector_instructions(&settings).contains("student_call"));
    for name in [
        "student_courses",
        "student_grades",
        "student_deadlines",
        "student_file",
        "student_screenshot",
        "student_map",
        "student_knowledge",
        "student_learn",
        "moodle_search",
        "moodle_course_content",
        "moodle_course_updates",
        "moodle_api_call",
        "omnivox_final_grades",
        "omnivox_college_documents",
        "omnivox_mio_search",
        "omnivox_mio_message",
        "omnivox_mio_send",
        "omnivox_calendar",
        "brightspace_search",
        "brightspace_assignment_submit",
        "brightspace_checklists",
        "brightspace_checklist_items",
        "canvas_modules",
        "canvas_assignment_status",
        "canvas_todo",
    ] {
        assert!(
            tools.iter().any(|tool| tool["name"] == name),
            "missing {name}"
        );
    }
    for original in &full {
        let name = original["name"].as_str().unwrap();
        let Some(service) = tool_service(name) else {
            continue;
        };
        if original["annotations"]["readOnlyHint"] == false {
            assert!(tools.contains(original), "write missing or changed: {name}");
        } else {
            let indexed = dispatch_tool(
                &settings,
                "student_call",
                &json!({"service":service,"query":name}),
            );
            assert_eq!(
                indexed["structuredContent"]["tools"],
                json!([original]),
                "{name}"
            );
        }
    }
    let niche = dispatch_tool(
        &settings,
        "student_call",
        &json!({"service":"brightspace","query":"CHECKLIST"}),
    );
    let matches = niche["structuredContent"]["tools"].as_array().unwrap();
    assert_eq!(matches.len(), 2);
    assert!(matches
        .iter()
        .any(|tool| tool["name"] == "brightspace_checklist_items"
            && tool["inputSchema"]["required"] == json!(["courseid", "checklistid"])));
    assert!(matches.iter().all(|tool| tools.contains(tool)));
}

#[test]
fn ui_tool_catalogues_are_separate_and_include_moodle_ws_tools() {
    for service in ["moodle", "omnivox", "brightspace", "canvas"] {
        let tools = service_tool_definitions(service).unwrap();
        assert!(!tools.is_empty());
        for tool in &tools {
            let name = tool["name"].as_str().unwrap();
            assert!(
                name.starts_with(&format!("{service}_")),
                "unexpected {name} in {service}"
            );
            assert!(tool["description"].is_string());
        }
        if service == "moodle" {
            for name in [
                "moodle_api_functions",
                "moodle_api_schema",
                "moodle_api_call",
            ] {
                assert!(tools.iter().any(|tool| tool["name"] == name));
            }
        }
    }
    assert!(service_tool_definitions("unknown").is_none());
    let global: Vec<_> = tool_definitions(&Settings::default())
        .into_iter()
        .map(|tool| tool["name"].clone())
        .collect();
    assert_eq!(
        global,
        [
            json!("student_status"),
            json!("student_resources"),
            json!("student_screenshot")
        ]
    );
}

#[test]
fn moodle_student_tools_are_advertised() {
    let settings = Settings {
        moodle: Some(MoodleSettings {
            url: Some("https://moodle.example.org".into()),
            token: Some("token".into()),
        }),
        ..Default::default()
    };
    let names: Vec<_> = tool_definitions(&settings)
        .into_iter()
        .filter_map(|tool| tool["name"].as_str().map(str::to_string))
        .collect();
    for required in [
        "student_status",
        "moodle_search",
        "student_courses",
        "moodle_course_content",
        "student_file",
        "student_deadlines",
        "student_grades",
        "moodle_announcements",
        "moodle_messages",
        "moodle_assignments",
        "moodle_calendar",
    ] {
        assert!(
            names.iter().any(|name| name == required),
            "missing {required}"
        );
    }
    for extra in [
        "moodle_recent_grades",
        "moodle_api_call",
        "moodle_api_functions",
        "moodle_api_schema",
    ] {
        assert!(names.iter().any(|name| name == extra), "missing {extra}");
    }
    for native in [
        "moodle_my_courses",
        "moodle_file",
        "moodle_deadlines",
        "moodle_grades",
        "moodle_resources",
    ] {
        assert!(
            !names.iter().any(|name| name == native),
            "{native} is redundant in tools/list"
        );
        assert!(catalogue::platform_tools("moodle").any(|tool| tool["name"] == native));
    }
}

#[test]
fn tool_annotations_are_complete_and_conservative() {
    let tools = tool_definitions(&four_services());
    assert!(tools.len() > 1);
    for tool in tools {
        let name = &tool["name"];
        let annotations = tool["annotations"]
            .as_object()
            .unwrap_or_else(|| panic!("{name} has no annotations"));
        assert!(annotations["readOnlyHint"].is_boolean(), "{name}");
        assert!(annotations["destructiveHint"].is_boolean(), "{name}");
        assert!(annotations["idempotentHint"].is_boolean(), "{name}");
        let local = matches!(
            name.as_str(),
            Some("student_map" | "student_knowledge" | "student_learn")
        );
        assert_eq!(annotations["openWorldHint"], !local, "{name}");
        if local {
            assert_eq!(
                annotations["readOnlyHint"],
                name != "student_learn",
                "{name}"
            );
        }
        if annotations["readOnlyHint"] == false {
            assert_eq!(annotations["destructiveHint"], true, "{name}");
        }
    }
}
