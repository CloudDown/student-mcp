//! Route shared and legacy calls through the same account checks and result handling.
use super::{
    accounts::{self, student_status, Call},
    catalogue,
    documents::{document_tool, is_file_tool},
    screenshot::student_screenshot,
    tool_error, tool_json, tool_service, Service, ToolResult,
};
use crate::config::Settings;
use serde_json::{json, Value};

/// Dispatch one tool call; always returns a JSON-RPC tool result value.
pub fn dispatch_tool(settings: &Settings, name: &str, args: &Value) -> Value {
    let started = std::time::Instant::now();
    let result = dispatch_tool_inner(settings, name, args);
    let mut types = result["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|block| block["type"].as_str())
        .collect::<Vec<_>>();
    types.sort_unstable();
    types.dedup();
    let mut fields = json!({
        "tool": name,
        "ok": result["isError"] != true,
        "ms": started.elapsed().as_millis() as u64,
        "bytes": crate::request_log::json_size(&result),
        "contentTypes": types,
    });
    if let Some(account) = args.get("account_id").and_then(Value::as_str) {
        fields["account"] = json!(account);
    }
    if let Some(keys) = args
        .as_object()
        .map(|map| map.keys().cloned().collect::<Vec<_>>())
    {
        fields["argKeys"] = json!(keys);
    }
    if result["isError"] == true {
        if let Some(error) = result["content"][0]["text"].as_str() {
            fields["error"] = json!(error.chars().take(180).collect::<String>());
        }
    }
    crate::request_log::activity("mcp.tool", fields);
    result
}

pub(super) fn dispatch_tool_inner(settings: &Settings, name: &str, args: &Value) -> Value {
    if name == "student_call" {
        return catalogue::student_call(settings, args);
    }
    if name == "student_resources" {
        return crate::resources::handle(settings, args)
            .map(tool_json)
            .unwrap_or_else(|error| tool_error(&error));
    }
    if name == "student_screenshot" {
        return student_screenshot(settings, args);
    }
    if crate::knowledge::is_tool(name) {
        let Some(service) = args["service"].as_str().and_then(Service::from_id) else {
            return tool_error("Provide a connected service.");
        };
        return accounts::select(settings, service, args, Call::Platform)
            .and_then(|selected| selected.ok_or_else(|| "Connect this service first.".to_string()))
            .and_then(|scoped| crate::knowledge::handle(&scoped, service, name, args))
            .map(tool_json)
            .unwrap_or_else(|e| tool_error(&e));
    }
    if let Some(result) = catalogue::call_shared(settings, name, args) {
        return result;
    }
    let service = tool_service(name);
    let selected = match service {
        Some(service) => match accounts::select(settings, service, args, Call::Platform) {
            Ok(selected) => selected,
            Err(message) => return tool_error(&message),
        },
        None => None,
    };
    let settings = selected.as_ref().unwrap_or(settings);
    // The escape hatch used to be called ws_call / ws_discover / ws_schema. Old
    // clients may still have that list cached mid-conversation, so the names are
    // accepted as input aliases even though tools/list no longer offers them.
    let name = match name {
        "ws_call" => "moodle_api_call",
        "ws_discover" => "moodle_api_functions",
        "ws_schema" => "moodle_api_schema",
        other => other,
    };
    let outcome = match service {
        Some(service) if is_file_tool(name) => document_tool(settings, service, args),
        Some(Service::Omnivox) => omnivox_tool(settings, name, args),
        Some(Service::Brightspace) => brightspace_tool(settings, name, args),
        Some(Service::Canvas) => canvas_tool(settings, name, args),
        Some(Service::EcoleDirecte) => ecoledirecte_tool(settings, name, args),
        Some(Service::Pronote) => pronote_tool(settings, name, args),
        Some(Service::Moodle) => crate::moodle::dispatch(settings, name, args),
        None if name == "student_status" => student_status(settings),
        None => Err(format!("Unknown tool \"{name}\".")),
    };
    match (outcome, service) {
        (Ok(data), Some(service)) if is_file_tool(name) => {
            let content = crate::delivery::mcp_content_for_file(data, service.id());
            json!({ "content": content, "isError": false })
        }
        (Ok(data), _) => tool_json(data),
        (Err(message), service) => {
            let write_capable = service.is_some_and(|service| {
                catalogue::platform_tools(service.id()).any(|tool| {
                    tool["name"] == name && tool["annotations"]["readOnlyHint"] == false
                })
            });
            let message = if write_capable {
                format!("{message}\nIf the request reached the school, inspect the current state before retrying; an error does not prove that no change was applied.")
            } else {
                message
            };
            tool_error(&message)
        }
    }
}

fn omnivox_tool(settings: &Settings, name: &str, args: &Value) -> ToolResult {
    let config = settings
        .omnivox()
        .ok_or("Omnivox is not configured: connect it in the student-mcp window.")?;
    crate::omnivox::dispatch(&crate::omnivox::OmnivoxClient::new(config), name, args)
}

fn brightspace_tool(settings: &Settings, name: &str, args: &Value) -> ToolResult {
    let config = settings
        .brightspace()
        .ok_or("Brightspace is not configured: connect it in the student-mcp window.")?;
    let client = crate::brightspace::BrightspaceClient::new(config);
    crate::brightspace::dispatch(&client, name, args)
}

fn canvas_tool(settings: &Settings, name: &str, args: &Value) -> ToolResult {
    let config = settings
        .canvas()
        .ok_or("Canvas is not configured: connect it in the student-mcp window.")?;
    let client = crate::canvas::CanvasClient::new(config);
    crate::canvas::dispatch(&client, name, args)
}

fn ecoledirecte_tool(settings: &Settings, name: &str, args: &Value) -> ToolResult {
    let config = settings
        .ecoledirecte()
        .ok_or("EcoleDirecte is not configured: connect it in the student-mcp window.")?;
    let client = crate::ecoledirecte::EcoleDirecteClient::new(config);
    crate::ecoledirecte::dispatch(&client, name, args)
}

fn pronote_tool(settings: &Settings, name: &str, args: &Value) -> ToolResult {
    let config = settings
        .pronote()
        .ok_or("Pronote is not configured: connect it in the student-mcp window.")?;
    let client = crate::pronote::PronoteClient::new(config);
    crate::pronote::dispatch(&client, name, args)
}
