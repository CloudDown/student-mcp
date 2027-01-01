//! EcoleDirecte page bridge and local token/session inspection.
use super::{Browser, Connection, Service, RECONNECT};
use crate::config::is_ecoledirecte_origin;
use serde_json::{json, Value};

const JS: &str = include_str!("../resources/browser/ecoledirecte.js");
const LIMIT: usize = 2 * 1024 * 1024;

impl Connection {
    pub fn ecoledirecte_request(&self, path: &str, body: &Value) -> Result<Value, String> {
        if self.service != Service::EcoleDirecte {
            return Err("EcoleDirecte requests require an EcoleDirecte account.".into());
        }
        self.with_browser(|browser| browser.ecoledirecte_request(path, body))
    }

    pub fn ecoledirecte_identity(&self) -> Result<Value, String> {
        if self.service != Service::EcoleDirecte {
            return Err("EcoleDirecte identity requires an EcoleDirecte account.".into());
        }
        self.with_browser(|browser| browser.ecoledirecte_identity())
    }
}

impl Browser {
    fn safe_ecoledirecte_path(path: &str) -> bool {
        !path.is_empty()
            && path.len() <= 300
            && !path.starts_with('/')
            && !path.contains(['?', '#', '\\'])
            && !path.split('/').any(|part| part == ".." || part == ".")
            && path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-'))
    }

    pub(super) fn ecoledirecte_identity(&mut self) -> Result<Value, String> {
        if self.profile.service != Service::EcoleDirecte {
            return Err("EcoleDirecte requests require an EcoleDirecte profile.".into());
        }
        let expression = format!("(async () => {{\n{JS}\nreturn ecoleDirecteIdentity();\n}})()");
        let raw = self.evaluate(expression)?;
        let text = raw
            .as_str()
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| {
                "EcoleDirecte is not signed in. Sign in again in the app.".to_string()
            })?;
        let identity: Value = serde_json::from_str(text)
            .map_err(|_| "EcoleDirecte did not identify the connected account.".to_string())?;
        if identity["id"].as_i64().is_none_or(|id| id <= 0) {
            return Err("EcoleDirecte did not identify the connected account.".into());
        }
        Ok(identity)
    }

    pub(super) fn probe_ecoledirecte(
        &mut self,
        url: url::Url,
        origin: String,
    ) -> Result<(), String> {
        if origin != self.profile.origin
            || !is_ecoledirecte_origin(&origin)
            || !(url.scheme() == "https" || origin.starts_with("http://127.0.0.1"))
        {
            return Err(RECONNECT.into());
        }
        if url.path().contains("login") {
            return Err(RECONNECT.into());
        }
        let identity = self
            .ecoledirecte_identity()
            .map_err(|_| RECONNECT.to_string())?;
        let id = identity["id"].to_string();
        if self
            .profile
            .identity
            .as_ref()
            .is_some_and(|known| known != &id)
        {
            return Err(super::ACCOUNT_CHANGED.into());
        }
        self.profile.identity = Some(id);
        self.profile.home = format!("{origin}/");
        Ok(())
    }

    pub(super) fn ecoledirecte_request(
        &mut self,
        path: &str,
        body: &Value,
    ) -> Result<Value, String> {
        if self.profile.service != Service::EcoleDirecte {
            return Err("EcoleDirecte requests require an EcoleDirecte profile.".into());
        }
        if !Self::safe_ecoledirecte_path(path) {
            return Err("Invalid EcoleDirecte API path.".into());
        }
        let input = json!({
            "origin": self.profile.origin,
            "path": path,
            "body": body,
            "limit": LIMIT,
        });
        let expression =
            format!("(async () => {{\n{JS}\nreturn await ecoleDirecteRequest({input});\n}})()");
        let value = self.evaluate(expression)?;
        if let Some(error) = value["error"].as_str() {
            return Err(match error {
                "reconnect" => {
                    "EcoleDirecte session needs attention. Sign in again in student-mcp.".into()
                }
                "limit" => "EcoleDirecte response exceeded 2 MB.".into(),
                "url" => "Invalid EcoleDirecte request.".into(),
                _ => "Cannot reach EcoleDirecte. Check your Internet connection.".into(),
            });
        }
        let status = value["status"].as_u64().unwrap_or(0) as u16;
        if !(200..300).contains(&status) {
            return Err(match status {
                401 | 403 => {
                    "EcoleDirecte refused the session. Sign in again in student-mcp.".into()
                }
                _ => format!("EcoleDirecte returned HTTP error {status}."),
            });
        }
        let text = value["text"]
            .as_str()
            .ok_or("EcoleDirecte returned an invalid response.")?;
        let parsed: Value = serde_json::from_str(text).map_err(|_| {
            "EcoleDirecte did not return JSON. Sign in again in student-mcp.".to_string()
        })?;
        if parsed.get("code").and_then(Value::as_u64) == Some(526) {
            return Err(
                "EcoleDirecte session needs attention. Sign in again in student-mcp.".into(),
            );
        }
        if parsed
            .get("code")
            .and_then(Value::as_u64)
            .is_some_and(|code| code != 200 && code != 201 && code != 210)
        {
            let message = parsed
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("EcoleDirecte refused the request.");
            return Err(format!("EcoleDirecte error: {message}"));
        }
        Ok(parsed)
    }
}
