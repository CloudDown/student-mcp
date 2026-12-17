//! Common file-body policy. The connector owns the URL, credentials, HTTP
//! status checks and any exceptions (notably Moodle's HTML book chapters).
use super::Service;
use crate::resources::ResourceLimits;
use std::io::Read;

impl Service {
    pub(super) fn read_file_body(
        self,
        reader: impl Read,
        limits: ResourceLimits,
    ) -> Result<Vec<u8>, String> {
        let school = self.label();
        let noun = match self {
            Self::Brightspace => "document",
            _ => "file",
        };
        let mut bytes = Vec::new();
        reader
            .take(limits.max_document_bytes as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| format!("Cannot read this {school} {noun}."))?;
        if bytes.len() > limits.max_document_bytes {
            let subject = if matches!(self, Self::Moodle) {
                "Moodle file"
            } else {
                "document"
            };
            return Err(format!(
                "This {subject} is larger than the configured {} MiB document limit. Ask the student whether to raise max_document_mib with student_resources, or open it in {school}.",
                limits.max_document_mib()
            ));
        }
        Ok(bytes)
    }
}

/// A 200 from a file-only endpoint may still be a login page or API error.
pub(super) fn is_web_response(mime: &str, bytes: &[u8]) -> bool {
    let prefix = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]).to_ascii_lowercase();
    mime.contains("html")
        || mime.contains("json")
        || prefix.trim_start().starts_with("<!doctype html")
        || prefix.trim_start().starts_with("<html")
}
