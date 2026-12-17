//! MCP surface shared by the HTTP and stdio transports.
use crate::config::Settings;
use crate::services::Service;
use serde_json::{json, Value};

mod accounts;
mod catalogue;
mod dispatch;
mod documents;
mod protocol;
mod schema;
mod screenshot;

pub(crate) use dispatch::dispatch_tool;
pub(crate) use protocol::{
    allows_stateless, handle_message, handle_message_versioned, header_mismatch,
};

type ToolResult = Result<Value, String>;

pub fn tool_definitions(settings: &Settings) -> Vec<Value> {
    let mut tools = catalogue::advertised(settings);
    accounts::apply_account_id_schema(&mut tools, settings);
    tools
}

fn tool_service(name: &str) -> Option<Service> {
    match name.split_once('_')?.0 {
        "ws" => Some(Service::Moodle),
        prefix => Service::from_id(prefix),
    }
}

/// Local UI catalogue, also available before an account is connected.
pub fn service_tool_definitions(service: &str) -> Option<Vec<Value>> {
    Service::from_id(service)?;
    Some(catalogue::platform_tools(service).cloned().collect())
}

fn tool_error(message: &str) -> Value {
    json!({"content": [{"type": "text", "text": message}], "isError": true})
}

fn tool_json(data: Value) -> Value {
    let text = serde_json::to_string_pretty(&data).unwrap_or_default();
    // MCP requires an object for structuredContent, even for a native array or scalar.
    let structured = if data.is_object() {
        data
    } else {
        json!({ "items": data })
    };
    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": structured,
        "isError": false
    })
}

#[cfg(test)]
mod live_moodle_poly;
#[cfg(test)]
mod protocol_tests;
