//! Authorize the account before resolving any school identifier or cached ID.
use super::{Service, ToolResult};
use crate::arguments::require_integer;
use crate::config::Settings;
use crate::delivery::FileQuery;
use crate::moodle::MoodleClient;
use crate::services::accounts::ConnectionConfig;
use serde_json::Value;

pub(super) fn is_file_tool(name: &str) -> bool {
    matches!(
        name,
        "moodle_file" | "omnivox_file" | "brightspace_file" | "canvas_file"
    )
}

/// Account routing/enable checks have already run. Neither caller-supplied scope
/// nor a document ID can select another account or bypass a disconnected one.
pub(super) fn document_tool(settings: &Settings, service: Service, args: &Value) -> ToolResult {
    use sha2::{Digest, Sha256};
    let connection = service
        .connection(settings)
        .ok_or("Service not configured: connect it in the student-mcp window.")?;
    let (base, secret) = connection.credentials();
    let id = settings
        .account_scope
        .as_ref()
        .map(|(_, id)| id.as_str())
        .unwrap_or(service.id());
    // Credentials fingerprint invalidates old IDs after disconnect/reconnection.
    // It is never returned, logged or persisted.
    let scope: [u8; 32] =
        Sha256::digest(serde_json::to_vec(&(service.id(), id, base, secret)).unwrap()).into();
    let mut query = FileQuery::from_args(args)?;
    query.scope = Some(scope);
    query.limits = crate::resources::limits_for(settings);
    let _read_slot = crate::resources::acquire_read(query.limits.max_heavy_reads)?;
    if query.document_id.is_some() {
        return crate::delivery::read_cached(&query, secret);
    }
    query.source = crate::knowledge::Memory::new(service, id, base, secret)
        .and_then(|memory| memory.source(service, base, secret, args));
    match connection {
        ConnectionConfig::Moodle(config) => {
            let url = args
                .get("fileurl")
                .and_then(Value::as_str)
                .ok_or("Provide fileurl from moodle_course_content.")?;
            MoodleClient::new(&config).download_file(url, &query)
        }
        ConnectionConfig::Brightspace(config) => crate::brightspace::BrightspaceClient::new(config)
            .download_file(
                require_integer(args, "courseid")?,
                require_integer(args, "topicid")?,
                &query,
            ),
        ConnectionConfig::Canvas(config) => crate::canvas::CanvasClient::new(config)
            .download_file(require_integer(args, "fileid")?, &query),
        ConnectionConfig::Omnivox(config) => {
            crate::omnivox::read_file(&crate::omnivox::OmnivoxClient::new(config), args, &query)
        }
        ConnectionConfig::EcoleDirecte(_) | ConnectionConfig::Pronote(_) => {
            Err("File downloads are not supported for this service yet.".into())
        }
    }
}
