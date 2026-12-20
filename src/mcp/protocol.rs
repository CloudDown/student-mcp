//! JSON-RPC envelopes and version negotiation shared by HTTP and stdio.
use super::{accounts::connector_instructions, dispatch_tool, tool_definitions};
use crate::config::{Settings, VERSION};
use serde_json::{json, Value};

const LEGACY_PROTOCOL: &str = "2025-03-26";
const MODERN_PROTOCOL: &str = "2026-07-28";
const LEGACY_PROTOCOLS: &[&str] = &["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"];

pub fn is_protocol_date(version: &str) -> bool {
    let bytes = version.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
}

/// Protocol revisions from 2026-07-28 on are stateless: no initialize, no session.
pub fn is_modern_version(version: &str) -> bool {
    is_protocol_date(version) && version >= MODERN_PROTOCOL
}

fn meta_protocol(message: &Value) -> Option<&str> {
    // JSON Pointer escapes `/` as `~1`. The key really contains a slash.
    message
        .pointer("/params/_meta/io.modelcontextprotocol~1protocolVersion")
        .and_then(Value::as_str)
}

pub fn allows_stateless(message: &Value, protocol_header: Option<&str>) -> bool {
    meta_protocol(message)
        .or(protocol_header)
        .is_some_and(is_modern_version)
}

fn negotiated_legacy(requested: Option<&str>) -> &'static str {
    LEGACY_PROTOCOLS
        .iter()
        .copied()
        .find(|version| Some(*version) == requested)
        .unwrap_or(LEGACY_PROTOCOL)
}

fn unsupported_protocol(id: &Value, requested: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": -32022,
            "message": "Unsupported protocol version",
            "data": {
                "supported": [MODERN_PROTOCOL, "2025-11-25", "2025-06-18", LEGACY_PROTOCOL, "2024-11-05"],
                "requested": requested
            }
        }
    })
}

pub fn header_mismatch(id: &Value, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": -32020, "message": message }
    })
}

/// Handle a JSON-RPC message; None for notifications (no reply expected).
pub fn handle_message(settings: &Settings, message: &Value) -> Option<Value> {
    handle_message_versioned(settings, message, None)
}

pub fn handle_message_versioned(
    settings: &Settings,
    message: &Value,
    protocol_header: Option<&str>,
) -> Option<Value> {
    let id = message.get("id").cloned().unwrap_or(Value::Null);
    if id.is_null() {
        return None; // notification: keep silent per spec
    }
    let method = message
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let params = message.get("params").cloned().unwrap_or_else(|| json!({}));
    let body_version = meta_protocol(message);
    if let (Some(header), Some(body)) = (protocol_header, body_version) {
        if header != body {
            return Some(header_mismatch(
                &id,
                "MCP-Protocol-Version does not match the protocol version in the request body.",
            ));
        }
    }
    let announced = body_version.or(protocol_header);
    let modern = method != "initialize" && announced.is_some_and(is_modern_version);
    if modern && announced != Some(MODERN_PROTOCOL) {
        return Some(unsupported_protocol(&id, announced.unwrap_or_default()));
    }
    let response = match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": negotiated_legacy(params.get("protocolVersion").and_then(Value::as_str)),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "student-mcp", "version": VERSION },
                "instructions": connector_instructions(settings)
            }
        }),
        "server/discover" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "supportedVersions": [MODERN_PROTOCOL, "2025-11-25", "2025-06-18", LEGACY_PROTOCOL, "2024-11-05"],
                "capabilities": { "tools": {} },
                "_meta": {
                    "io.modelcontextprotocol/serverInfo": { "name": "student-mcp", "version": VERSION }
                },
                "instructions": connector_instructions(settings),
                "ttlMs": 60_000,
                "cacheScope": "private"
            }
        }),
        "ping" => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "tools": tool_definitions(settings) }
        }),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": dispatch_tool(settings, &name, &arguments)
            })
        }
        "notifications/initialized" | "notifications/cancelled" => return None,
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Unknown method: {method}") }
        }),
    };
    let mut response = response;
    if modern {
        if let Some(result) = response.get_mut("result").and_then(Value::as_object_mut) {
            result
                .entry("resultType")
                .or_insert_with(|| json!("complete"));
            if method == "tools/list" {
                // 2026-07-28 requires cache hints on list results. The tool
                // list is account-dependent and may change between calls.
                result.insert("ttlMs".into(), json!(0));
                result.insert("cacheScope".into(), json!("private"));
            }
        }
    }
    Some(response)
}
