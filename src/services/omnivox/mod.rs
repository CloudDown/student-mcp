//! Omnivox client with curated student read and write workflows.
//! College login talks to the official site and the `/Mobl/` JSON endpoints.
//! A self-hosted [omnivox-mcp](https://github.com/Beat-YT/omnivox-mcp) gateway remains supported.
use crate::config::{is_omnivox_host, OmnivoxConfig};
use crate::session;
use serde_json::{json, Value};
use std::time::Duration;

mod auth;
mod deadlines;
mod files;
mod notes;
mod reads;
mod tools;
mod writes;

pub(crate) use auth::{activate, activate_login, LoginOutcome, PendingLogin};
pub(crate) use tools::{dispatch, tools};

const REQUIRED_TOOL: &str = "get-courses-summary";
const PAGE_CHANGED: &str = "Omnivox did not return the expected data. The college page may have changed. Sign in again, or use the official Omnivox site.";

// The official Omnivox mobile client identifies itself this way. Web and
// mobile logins produce different sessions; `/Mobl/` only accepts the mobile
// one, so the whole login flow must use this user agent.
const MOBILE_DEVICE: &str = "Android-14_samsung_SM-X700_Build/UP1A.231005.007";
const MOBILE_APP_VERSION: &str = "3.8.9";

pub(crate) fn mobile_user_agent(device_id: &str, auth_hash: &str) -> String {
    format!(
        "OVX InfoDevice={MOBILE_DEVICE} AppVer={MOBILE_APP_VERSION} IdAppareil={device_id} Code={auth_hash}"
    )
}

pub struct OmnivoxClient {
    config: OmnivoxConfig,
    agent: ureq::Agent,
    browser: crate::browser::Connection,
}

impl OmnivoxClient {
    pub fn new(config: OmnivoxConfig) -> Self {
        Self {
            browser: crate::browser::Connection::new(
                super::Service::Omnivox,
                &config.base_url,
                &config.token,
            ),
            config,
            agent: ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(30))
                .redirects(0)
                .build(),
        }
    }

    fn is_college(&self) -> bool {
        is_omnivox_host(&self.config.base_url) || session::session_cookie_auth(&self.config.token)
    }

    fn authorize(&self, request: ureq::Request) -> ureq::Request {
        request
            .set("Authorization", &format!("Bearer {}", self.config.token))
            .set("x-mcp-auth", &self.config.token)
            .set("Accept", "application/json, text/plain")
    }

    fn authorize_college(&self, request: ureq::Request) -> ureq::Request {
        let user_agent = match self.config.device_id.as_deref() {
            Some(device_id) => mobile_user_agent(
                device_id,
                self.config.auth_hash.as_deref().unwrap_or_default(),
            ),
            // Sessions saved before the mobile flow used the browser agent.
            None => session::BROWSER_UA.to_string(),
        };
        request
            .set("Cookie", &self.config.token)
            .set("Accept", "application/json, text/plain")
            .set("Origin", &self.config.base_url)
            .set("Referer", &format!("{}/", self.config.base_url))
            .set("User-Agent", &user_agent)
            .set("X-User-Agent-Ovx", &user_agent)
            .set("X-Requested-With", "XMLHttpRequest")
    }

    fn map_error(error: ureq::Error, token: &str) -> String {
        match error {
            ureq::Error::Status(401 | 403, _) => {
                "Omnivox MCP access key expired or refused. Replace it in the app.".into()
            }
            ureq::Error::Status(404, _) => {
                "This Omnivox MCP server does not expose that tool.".into()
            }
            ureq::Error::Status(409, response) => gateway_message(response, token)
                .unwrap_or_else(|| "Omnivox blocked the request. Complete any required document or survey in the portal, then retry.".into()),
            ureq::Error::Status(code, response) => gateway_message(response, token)
                .unwrap_or_else(|| format!("Omnivox MCP returned HTTP error {code}.")),
            _ => "Cannot reach the Omnivox MCP gateway. Check the address and that the server is running.".into(),
        }
    }

    fn catalog(&self) -> Result<Value, String> {
        let response = self
            .authorize(self.agent.get(&format!("{}/tools", self.config.base_url)))
            .call()
            .map_err(|error| Self::map_error(error, &self.config.token))?;
        if response.status() != 200 {
            return Err("Omnivox MCP redirected the request. Use the gateway root address.".into());
        }
        let value: Value = response.into_json().map_err(|_| {
            "Omnivox MCP did not return a tool catalog. Check the address.".to_string()
        })?;
        Ok(crate::redact::scrub(value, &self.config.token))
    }

    fn mobl(&self, path: &str, body: Value) -> Result<Value, String> {
        if path
            .chars()
            .any(|ch| !(ch.is_ascii_alphanumeric() || ch == '/' || ch == '_'))
        {
            return Err("Unknown Omnivox path.".into());
        }
        let value: Value = if self.browser.enabled() {
            self.browser
                .request(
                    "POST",
                    &format!("/Mobl/{path}"),
                    Some(body.to_string().as_bytes()),
                    Some("application/json"),
                    false,
                    2 * 1024 * 1024,
                )?
                .json()?
        } else {
            let request = self
                .agent
                .post(&format!("{}/Mobl/{path}", self.config.base_url));
            let request = if self.is_college() {
                self.authorize_college(request)
            } else {
                // The optional gateway exposes a same-session /Mobl/ proxy.
                self.authorize(request)
                    .set("User-Agent", session::BROWSER_UA)
            };
            let response = match request
                .set("Content-Type", "application/json")
                .send_json(body)
            {
                Ok(response) | Err(ureq::Error::Status(_, response)) => response,
                Err(_) => {
                    return Err(
                        "Cannot reach Omnivox. Check your Internet connection and try again."
                            .into(),
                    )
                }
            };
            if response.status() != 200 {
                return Err(match response.status() {
                    401 | 403 => "Omnivox refused the session. Sign in again in the app.".into(),
                    300..=399 => "Omnivox redirected the request. Sign in again in the app.".into(),
                    status => format!("Omnivox returned HTTP {status}. Try again."),
                });
            }
            let mut bytes = Vec::new();
            use std::io::Read;
            response
                .into_reader()
                .take(2 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| "Cannot read the Omnivox response.".to_string())?;
            if bytes.len() > 2 * 1024 * 1024 {
                return Err("Omnivox response exceeded 2 MB. Use a smaller page.".into());
            }
            parse_mobile_json(&bytes)?
        };
        if value
            .get("NaviguerPage")
            .and_then(Value::as_str)
            .is_some_and(|page| !page.is_empty())
        {
            return Err(
                "Omnivox blocked the request. Complete any required document or survey in the portal, then retry."
                    .into(),
            );
        }
        if value.get("IsPeriodeArret").and_then(Value::as_bool) == Some(true) {
            return Err(
                "Omnivox is temporarily unavailable for maintenance. Try again later.".into(),
            );
        }
        if value.get("IsAvailable").and_then(Value::as_bool) == Some(false) {
            return Err(
                "This Omnivox module is unavailable or requires an access code in the portal."
                    .into(),
            );
        }
        Ok(reads::without_credentials(crate::redact::scrub(
            value,
            &self.config.token,
        )))
    }

    fn mobl_write(&self, path: &str, body: Value) -> Result<Value, String> {
        let result = if self.browser.enabled() {
            self.browser
                .mobile_write(&format!("/Mobl/{path}"), &body)
                .and_then(|reply| reply.json())
        } else {
            // The HTTP agent refuses redirects and performs no application retry.
            self.mobl(path, body)
        };
        result.map(|value| reads::without_credentials(crate::redact::scrub(value, &self.config.token)))
            .map_err(|error| format!("{error} Write outcome is not confirmed. Check Omnivox before retrying; this action was not replayed."))
    }

    fn call(&self, tool: &str, body: Value) -> Result<Value, String> {
        if !tool
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch == '-' || ch == '_')
        {
            return Err("Unknown Omnivox tool.".into());
        }
        let response = self
            .authorize(
                self.agent
                    .post(&format!("{}/tools/{tool}", self.config.base_url)),
            )
            .set("Content-Type", "application/json")
            .send_json(body)
            .map_err(|error| Self::map_error(error, &self.config.token))?;
        if response.status() != 200 {
            return Err("Omnivox MCP redirected the request. Use the gateway root address.".into());
        }
        let text = response
            .into_string()
            .map_err(|_| "Omnivox MCP returned an unreadable response.".to_string())?;
        let value =
            serde_json::from_str::<Value>(&text).unwrap_or_else(|_| json!({ "text": text }));
        Ok(crate::redact::scrub(value, &self.config.token))
    }

    pub fn status(&self) -> Result<Value, String> {
        if self.is_college() {
            let courses = self.mobl("LeaCommun/GetDefaultModel", json!({ "AnSession": "" }))?;
            let count = omnivox_course_rows(&courses).len();
            if count == 0
                && courses
                    .get("ListeCours")
                    .and_then(Value::as_array)
                    .is_none()
            {
                return Err(
                    "Omnivox did not confirm access to Léa. Sign in again in the app.".into(),
                );
            }
            return Ok(json!({ "connected": true, "college": true, "courses": count }));
        }
        let names = tool_names(&self.catalog()?);
        if !names.iter().any(|name| name == REQUIRED_TOOL) {
            return Err(
                "This server is not an Omnivox MCP gateway (missing get-courses-summary).".into(),
            );
        }
        match self.call("get-college-list", json!({})) {
            Ok(college) => Ok(json!({ "college": college, "tools": names.len() })),
            Err(_) => Ok(json!({ "connected": true, "tools": names.len() })),
        }
    }

    pub fn courses(&self) -> Result<Value, String> {
        if self.is_college() {
            return self.mobl("LeaCommun/GetDefaultModel", json!({ "AnSession": "" }));
        }
        self.call("get-courses-summary", json!({}))
    }

    fn resolve_term(&self, requested: &str) -> Result<String, String> {
        if !requested.is_empty() {
            return Ok(requested.into());
        }
        let courses = self.mobl("LeaCommun/GetDefaultModel", json!({"AnSession":""}))?;
        Self::current_term(&courses).map(str::to_owned)
    }

    fn current_term(courses: &Value) -> Result<&str, String> {
        ["/AnSession", "/AnSessionDisponible/AnSessionDefault"]
            .into_iter()
            .filter_map(|key| courses.pointer(key)?.as_str())
            .find(|term| term.len() == 5 && term.bytes().all(|c| c.is_ascii_digit()))
            .ok_or_else(|| "Omnivox did not provide the current academic term. Call omnivox_terms and supply term explicitly.".into())
    }

    pub fn documents(&self, course_id: &str) -> Result<Value, String> {
        if self.is_college() {
            return self.mobl(
                "LeaEtudiant/GetDocumentsListeModel",
                json!({ "AnSession": self.resolve_term("")?, "idClasse": course_id }),
            );
        }
        self.call("get-course-documents", json!({ "course_id": course_id }))
    }

    pub fn assignments(&self, course_id: Option<&str>) -> Result<Value, String> {
        let term = self
            .is_college()
            .then(|| self.resolve_term(""))
            .transpose()?;
        self.assignments_for_term(course_id, term.as_deref())
    }

    // Direct college calls need the actual term. A gateway has its own default.
    fn assignments_for_term(
        &self,
        course_id: Option<&str>,
        term: Option<&str>,
    ) -> Result<Value, String> {
        if let Some(term) = term {
            return match course_id {
                Some(course_id) => self.mobl(
                    "LeaEtudiant/GetTravauxListeModel",
                    json!({ "AnSession": term, "idClasse": course_id }),
                ),
                None => self.mobl(
                    "LeaEtudiant/GetTravauxSommaireModel",
                    json!({ "AnSession": term }),
                ),
            };
        }
        match course_id {
            Some(course_id) => {
                self.call("get-course-assignments", json!({ "course_id": course_id }))
            }
            None => self.call("get-assignments-summary", json!({})),
        }
    }

    pub fn grades(&self, course_id: Option<&str>) -> Result<Value, String> {
        if self.is_college() {
            return match course_id {
                Some(course_id) => {
                    let (no_cours, no_groupe) = split_class_id(course_id)?;
                    self.mobl(
                        "LeaEtudiant/GetNotesDetailModel",
                        json!({
                            "AnSession": self.resolve_term("")?,
                            "noCours": no_cours,
                            "noGroupe": no_groupe
                        }),
                    )
                }
                None => self.mobl(
                    "LeaEtudiant/GetNotesSommaireModel",
                    json!({ "AnSession": self.resolve_term("")? }),
                ),
            };
        }
        match course_id {
            Some(course_id) => self.call("get-course-evals", json!({ "course_id": course_id })),
            None => self.call("get-grades-summary", json!({})),
        }
    }

    pub fn final_grades(&self) -> Result<Value, String> {
        let html = self.browser.omnivox_notes()?;
        notes::parse(&html)
    }

    pub fn schedule(&self) -> Result<Value, String> {
        if self.is_college() {
            return self.mobl(
                "Horaire/GetHoraireModel",
                json!({ "AnSession": self.resolve_term("")? }),
            );
        }
        self.call("get-schedule", json!({}))
    }

    pub fn calendar(&self, range: Option<&str>) -> Result<Value, String> {
        if self.is_college() {
            if range.is_some() {
                return Err("Date range filters are only supported by the Omnivox MCP gateway. Omit range to read the college's current calendar page.".into());
            }
            let mut body = reads::calendar_body("scolaire", "", "");
            body["decalagePagination"] = json!(0);
            return self.mobl("Calendrier/GetCalendrierModel", body);
        }
        let mut body = json!({});
        if let Some(range) = range {
            body["range"] = json!(range);
        }
        self.call("get-calendar", body)
    }
}

fn omnivox_course_rows(value: &Value) -> Vec<Value> {
    value
        .get("ListeCours")
        .or_else(|| value.get("courses"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|row| {
            row.get("IdCoursGroupe")
                .and_then(Value::as_i64)
                .unwrap_or(1)
                != 0
                || omnivox_class_id(row).is_some()
        })
        .collect()
}

fn omnivox_class_id(row: &Value) -> Option<String> {
    if let Some(id) = row
        .get("id")
        .or_else(|| row.get("course_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty() && id.contains('.'))
    {
        return Some(id.to_string());
    }
    let course = row.get("NoCours").and_then(Value::as_str)?.trim();
    let group = row.get("NoGroupe").and_then(Value::as_str)?.trim();
    if course.is_empty() || group.is_empty() {
        return None;
    }
    Some(format!("{course}.{group}"))
}

fn gateway_message(response: ureq::Response, token: &str) -> Option<String> {
    let text = response.into_string().ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value
        .get("error")
        .and_then(Value::as_str)
        .filter(|message| !message.is_empty())
        .map(|message| message.replace(token, "[redacted]"))
}

fn tool_names(catalog: &Value) -> Vec<String> {
    catalog
        .get("tools")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|tool| tool.get("name").and_then(Value::as_str).map(str::to_string))
        .collect()
}

fn split_class_id(course_id: &str) -> Result<(String, String), String> {
    let (course, group) = course_id.split_once('.').ok_or_else(|| {
        "Provide course_id as returned by omnivox_my_courses, e.g. 2434K5EM.1011.".to_string()
    })?;
    if course.is_empty() || group.is_empty() {
        return Err(
            "Provide course_id as returned by omnivox_my_courses, e.g. 2434K5EM.1011.".into(),
        );
    }
    Ok((course.to_string(), group.to_string()))
}

fn require_course_id(args: &Value) -> Result<String, String> {
    optional_course_id(args)?.ok_or_else(|| {
        "Provide course_id as returned by omnivox_my_courses, e.g. 2434K5EM.1011.".into()
    })
}

fn optional_course_id(args: &Value) -> Result<Option<String>, String> {
    let Some(value) = args.get("course_id") else {
        return Ok(None);
    };
    let Some(id) = value.as_str().map(str::trim).filter(|id| !id.is_empty()) else {
        return Err("Provide course_id as a string, e.g. 2434K5EM.1011.".into());
    };
    if id.len() > 64 || id.contains(['/', '\\', ' ', '?', '#', '&', ':']) || id.contains("..") {
        return Err("Provide a valid Omnivox course_id.".into());
    }
    Ok(Some(id.to_string()))
}

fn looks_like_html(bytes: &[u8]) -> bool {
    let start = bytes
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(0);
    bytes.get(start).copied() == Some(b'<')
}

fn parse_mobile_json(bytes: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(bytes).map_err(|_| {
        if looks_like_html(bytes) {
            PAGE_CHANGED.into()
        } else {
            "Omnivox did not return JSON. Sign in again in the app.".into()
        }
    })
}

pub(crate) fn read_file(
    client: &OmnivoxClient,
    args: &Value,
    query: &crate::delivery::FileQuery,
) -> Result<Value, String> {
    files::read(client, args, query)
}

#[cfg(test)]
pub(crate) mod tests;
