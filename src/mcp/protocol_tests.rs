//! End-to-end contract tests using synthetic accounts and local fixtures.
use super::accounts::connector_instructions;
use super::*;
use crate::config::MoodleSettings;

mod accounts;
mod catalogue;
mod personal_instructions;
mod resources;

#[test]
fn moodle_api_call_checks_token_authorization_even_for_unclassified_functions() {
    let info = json!({"userid":1,"functions":[{"name":"local_example_change_record"}]});
    let (url, worker) = crate::moodle::tests::server(vec![info, json!({"ok":true})]);
    let settings = Settings {
        moodle: Some(MoodleSettings {
            url: Some(url),
            token: Some("fake-token".into()),
        }),
        ..Default::default()
    };
    let reply = dispatch_tool(
        &settings,
        "moodle_api_call",
        &json!({"function": "local_example_change_record"}),
    );
    assert_eq!(reply["isError"], false);
    let requests = worker.join().unwrap();
    assert!(requests[1].contains("wsfunction=local_example_change_record"));
}

#[test]
fn moodle_api_call_allows_writes_and_keeps_the_legacy_ws_call_alias() {
    let info = json!({"userid": 1, "functions": [
        {"name": "core_course_get_contents"}, {"name": "core_course_delete_courses"}
    ]});
    let (url, worker) =
        crate::moodle::tests::server(vec![info.clone(), json!([]), info.clone(), info, json!([])]);
    let settings = Settings {
        moodle: Some(MoodleSettings {
            url: Some(url.clone()),
            token: Some("fake-token".into()),
        }),
        ..Default::default()
    };
    let write = dispatch_tool(
        &settings,
        "ws_call",
        &json!({"name": "core_course_delete_courses", "args": {"courseids": [1]}}),
    );
    assert_eq!(write["isError"], false);
    let injection = dispatch_tool(
        &settings,
        "ws_call",
        &json!({"name": "core_course_get_contents", "args": {"wsfunction": "core_course_delete_courses"}}),
    );
    assert_eq!(injection["isError"], true);
    assert!(injection.to_string().contains("Reserved Moodle parameter"));
    let read = dispatch_tool(
        &settings,
        "ws_call",
        &json!({"name": "core_course_get_contents", "args": {"courseid": 1, "options": [{"name": "excludemodules", "value": true}]}}),
    );
    assert_eq!(read["isError"], false);
    assert!(read.get("structuredContent").is_some());
    let requests = worker.join().unwrap();
    assert_eq!(requests.len(), 5);
    assert!(requests
        .iter()
        .any(|request| request.contains("wsfunction=core_course_delete_courses")));
    assert!(requests[4].contains("options%5B0%5D%5Bname%5D=excludemodules"));
}

#[test]
fn initialize_returns_a_protocol_this_server_speaks() {
    let settings = Settings::default();
    let weird = handle_message(
        &settings,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": { "injected": true } }
        }),
    )
    .unwrap();
    assert_eq!(weird["result"]["protocolVersion"], "2025-03-26");
    let legacy = handle_message(
        &settings,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-11-25" }
        }),
    )
    .unwrap();
    assert_eq!(legacy["result"]["protocolVersion"], "2025-11-25");
    assert!(legacy["result"].get("resultType").is_none());
}

#[test]
fn modern_clients_call_tools_without_a_session_and_get_result_type() {
    let settings = Settings::default();
    let discover = handle_message(
        &settings,
        &json!({
            "jsonrpc": "2.0",
            "id": "discover-1",
            "method": "server/discover",
            "params": { "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-07-28" } }
        }),
    )
    .unwrap();
    assert_eq!(discover["result"]["resultType"], "complete");
    assert!(discover["result"]["supportedVersions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|version| version == "2026-07-28"));
    let list = handle_message(
        &settings,
        &json!({
            "jsonrpc": "2.0",
            "id": "list-1",
            "method": "tools/list",
            "params": { "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-07-28" } }
        }),
    )
    .unwrap();
    assert_eq!(list["result"]["resultType"], "complete");
    assert_eq!(list["result"]["ttlMs"], 0);
    assert_eq!(list["result"]["cacheScope"], "private");
    assert!(!list["result"]["tools"].as_array().unwrap().is_empty());
    let call = handle_message(
        &settings,
        &json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "student_status",
                "arguments": {},
                "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-07-28" }
            }
        }),
    )
    .unwrap();
    assert_eq!(call["result"]["isError"], false);
    assert_eq!(call["result"]["resultType"], "complete");
    let rejected = handle_message(
        &settings,
        &json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/list",
            "params": { "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-08-01" } }
        }),
    )
    .unwrap();
    assert_eq!(rejected["error"]["code"], -32022);
    assert!(rejected["error"]["data"]["supported"]
        .as_array()
        .unwrap()
        .iter()
        .any(|version| version == "2026-07-28"));
}

#[test]
fn course_ids_accept_whole_numbers_written_as_strings() {
    let (url, worker) = crate::moodle::tests::server(vec![
        json!({"userid": 42, "functions": []}),
        json!({"usergrades": []}),
        json!({"userid": 42, "functions": []}),
        json!({"tables": []}),
    ]);
    let settings = Settings {
        moodle: Some(MoodleSettings {
            url: Some(url),
            token: Some("token".into()),
        }),
        ..Default::default()
    };
    let bad = dispatch_tool(&settings, "moodle_grades", &json!({"courseid": "nope"}));
    assert_eq!(bad["isError"], true);
    let good = dispatch_tool(
        &settings,
        "student_grades",
        &json!({"service":"moodle","course_id":"15"}),
    );
    assert_eq!(good["isError"], false, "{good}");
    let requests = worker.join().unwrap();
    assert!(
        requests
            .iter()
            .any(|request| { request.contains("courseid=15") && request.contains("userid=42") }),
        "{requests:?}"
    );
}

#[test]
fn no_argument_tool_can_be_discovered_and_called() {
    let settings = Settings::default();
    let tools = tool_definitions(&settings);
    assert_eq!(
        tools[0]["inputSchema"],
        json!({"type": "object", "properties": {}})
    );
    let reply = handle_message(
        &settings,
        &json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": "student_status", "arguments": {} }
        }),
    )
    .unwrap();
    assert_eq!(reply["result"]["isError"], false);
}

#[test]
fn brightspace_tools_require_a_connection_and_mark_writes() {
    for tool in crate::brightspace::tools() {
        let name = tool["name"].as_str().unwrap();
        assert!(tool["annotations"]["readOnlyHint"].is_boolean());
        let reply = dispatch_tool(&Settings::default(), name, &json!({}));
        assert_eq!(reply["isError"], true);
    }
}

#[test]
fn omnivox_tools_require_a_connection_and_mark_writes() {
    for tool in crate::omnivox::tools() {
        assert!(tool["annotations"]["readOnlyHint"].is_boolean());
        if tool["annotations"]["readOnlyHint"] == false {
            assert_eq!(tool["annotations"]["destructiveHint"], true);
            assert_eq!(tool["annotations"]["idempotentHint"], false);
        }
        let reply = dispatch_tool(
            &Settings::default(),
            tool["name"].as_str().unwrap(),
            &json!({}),
        );
        assert_eq!(reply["isError"], true);
    }
}
