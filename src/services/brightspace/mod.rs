//! Brightspace Valence API (read tools and student writes such as dropbox submit).
//! Session cookies pasted from the browser after SSO, or an OAuth token if the school issued one.
//! https://docs.valence.desire2learn.com/
use crate::config::BrightspaceConfig;
use crate::session;
use base64::Engine;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const LP: &str = "1.49";
const LE: &str = "1.82";
mod student_tools;
pub(crate) use student_tools::dispatch;

pub struct BrightspaceClient {
    config: BrightspaceConfig,
    agent: ureq::Agent,
    browser: crate::browser::Connection,
}

impl BrightspaceClient {
    pub fn new(config: BrightspaceConfig) -> Self {
        Self {
            browser: crate::browser::Connection::new(
                "brightspace",
                &config.base_url,
                &config.token,
            ),
            config,
            // Do not forward credentials to login pages or redirected hosts.
            agent: ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(30))
                .redirects(0)
                .user_agent(session::BROWSER_UA)
                .build(),
        }
    }

    fn authorize(&self, request: ureq::Request) -> ureq::Request {
        let request = request.set("Accept", "application/json");
        if session::session_cookie_auth(&self.config.token) {
            let mut request = request.set("Cookie", &self.config.token);
            if let Some(csrf) = session::csrf_from_cookies(&self.config.token) {
                request = request.set("X-Csrf-Token", &csrf);
            }
            request
        } else {
            request.set("Authorization", &format!("Bearer {}", self.config.token))
        }
    }

    fn get(&self, path: &str, query: &[(&str, String)]) -> Result<Value, String> {
        if self.browser.enabled() {
            let mut url = url::Url::parse(&format!("{}{path}", self.config.base_url))
                .map_err(|_| "Invalid Brightspace URL.")?;
            url.query_pairs_mut()
                .extend_pairs(query.iter().map(|(k, v)| (*k, v)));
            return self
                .browser
                .request("GET", url.as_str(), None, None, false, 2 * 1024 * 1024)?
                .json()
                .map(|value| crate::redact::scrub(value, &self.config.token));
        }
        let mut request =
            self.authorize(self.agent.get(&format!("{}{path}", self.config.base_url)));
        for (key, value) in query {
            request = request.query(key, value);
        }
        let cookie_auth = session::session_cookie_auth(&self.config.token);
        let response = request.call().map_err(|error| match error {
            ureq::Error::Status(401, _) if cookie_auth => {
                "Brightspace session expired or refused. Sign in again in the app.".into()
            }
            ureq::Error::Status(401, _) => {
                "Brightspace token expired or refused. Replace it in the app.".into()
            }
            ureq::Error::Status(403, _) => {
                "Brightspace denied access. Check the saved session and your institution's permissions.".into()
            }
            ureq::Error::Status(404, _) => "Brightspace resource not found.".into(),
            ureq::Error::Status(code, _) => format!("Brightspace returned HTTP error {code}."),
            _ => "Cannot reach Brightspace. Check the site address and your Internet connection.".into(),
        })?;
        if response.status() != 200 {
            return Err(
                "Brightspace redirected the request. Use the institution's API site address."
                    .into(),
            );
        }
        let mut bytes = Vec::new();
        response
            .into_reader()
            .take(2 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Cannot read Brightspace JSON response.".to_string())?;
        if bytes.len() > 2 * 1024 * 1024 {
            return Err(
                "Brightspace response exceeded 2 MB. Use a smaller page or narrower query.".into(),
            );
        }
        let value: Value = serde_json::from_slice(&bytes)
            .map_err(|_| "Brightspace did not return JSON. Check the site address.".to_string())?;
        Ok(crate::redact::scrub(value, &self.config.token))
    }

    pub fn whoami(&self) -> Result<Value, String> {
        let info = self.get(&format!("/d2l/api/lp/{LP}/users/whoami"), &[])?;
        if info.get("Identifier").is_none_or(Value::is_null) {
            return Err("Brightspace did not identify the connected account.".into());
        }
        Ok(info)
    }

    /// Return one page, including PagingInfo so callers can request subsequent pages.
    pub fn courses(&self, bookmark: Option<&str>) -> Result<Value, String> {
        let mut pairs = vec![("orgUnitTypeId", "3".into())];
        if let Some(bookmark) = bookmark {
            pairs.push(("bookmark", bookmark.into()));
        }
        self.get(
            &format!("/d2l/api/lp/{LP}/enrollments/myenrollments/"),
            &pairs,
        )
    }

    pub fn content(&self, courseid: i64) -> Result<Value, String> {
        self.course_get(courseid, "content/toc")
    }

    pub fn download_file(
        &self,
        courseid: i64,
        topicid: i64,
        query: &crate::delivery::FileQuery,
    ) -> Result<Value, String> {
        if courseid <= 0 || topicid <= 0 {
            return Err("Provide integer courseid and topicid > 0.".into());
        }
        // Construct the endpoint ourselves: credentials never follow caller-controlled URLs.
        let url = format!(
            "{}/d2l/api/le/{LE}/{courseid}/content/topics/{topicid}/file",
            self.config.base_url
        );
        let max_bytes = query.limits.max_document_bytes;
        let (mime, filename, bytes) = if self.browser.enabled() {
            let reply = self
                .browser
                .request("GET", &url, None, None, true, max_bytes)?;
            if reply.status != 200 {
                return Err(format!(
                    "Brightspace document returned HTTP {}.",
                    reply.status
                ));
            }
            let filename = crate::delivery::filename_from(Some(&reply.disposition), &url);
            (reply.mime, filename, reply.bytes)
        } else {
            let response = self.authorize(self.agent.get(&url))
                .set("Accept", "*/*")
                .call()
                .map_err(|error| match error {
                    ureq::Error::Status(401, _) => "Brightspace session or token expired or refused. Reconnect in the app.".to_string(),
                    ureq::Error::Status(403, _) => "Brightspace denied access to this document.".into(),
                    ureq::Error::Status(404, _) => "Brightspace document not found. Use a file topic Id from brightspace_course_content, not a module or external link.".into(),
                    ureq::Error::Status(code, _) => format!("Brightspace file returned HTTP error {code}."),
                    _ => "Cannot download this Brightspace document.".into(),
                })?;
            if response.status() != 200 {
                return Err("Brightspace redirected the file request. Open the document in your browser; credentials were not forwarded.".into());
            }
            let mime = response.content_type().to_string();
            let filename =
                crate::delivery::filename_from(response.header("Content-Disposition"), &url);
            let max_bytes = max_bytes as u64;
            let mut bytes = Vec::new();
            response
                .into_reader()
                .take(max_bytes + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| "Cannot read this Brightspace document.".to_string())?;
            if bytes.len() as u64 > max_bytes {
                return Err(format!(
                    "This document is larger than the configured {} MiB document limit. Ask the student whether to raise max_document_mib with student_resources, or open it in Brightspace.",
                    query.limits.max_document_mib()
                ));
            }
            (mime, filename, bytes)
        };
        // A successful HTTP response can still be an SSO login page or API error.
        let prefix = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]).to_ascii_lowercase();
        if mime.contains("html")
            || mime.contains("json")
            || prefix.trim_start().starts_with("<!doctype html")
            || prefix.trim_start().starts_with("<html")
        {
            return Err("Brightspace returned a web page or API response instead of a file. Reconnect or open this topic in your browser.".into());
        }
        let mut result = crate::delivery::read_document(
            &filename,
            &mime,
            Arc::new(bytes),
            query,
            &self.config.token,
        )?;
        if let Some(note) = result.get("note").and_then(Value::as_str) {
            result["note"] = json!(note.replace("moodle_file", "brightspace_file"));
        }
        Ok(result)
    }

    pub fn grades(&self, courseid: i64) -> Result<Value, String> {
        self.course_get(courseid, "grades/values/myGradeValues/")
    }

    pub fn assignments(&self, courseid: i64) -> Result<Value, String> {
        let folders = self.course_get(courseid, "dropbox/folders/")?;
        Ok(summarize_assignments(courseid, &folders))
    }

    pub fn assignment_status(&self, courseid: i64, folderid: i64) -> Result<Value, String> {
        if courseid <= 0 || folderid <= 0 {
            return Err("Provide integer courseid and folderid > 0.".into());
        }
        let folder = self.course_get(courseid, &format!("dropbox/folders/{folderid}"))?;
        let submissions = self
            .course_get(
                courseid,
                &format!("dropbox/folders/{folderid}/submissions/mysubmissions/"),
            )
            .unwrap_or_else(|_| json!([]));
        Ok(json!({
            "courseid": courseid,
            "folder": compact_assignment(&folder),
            "mysubmissions": submissions,
        }))
    }

    /// Submit a file to a dropbox folder for the connected student.
    /// Valence requires multipart/mixed: JSON RichText comment, then the file bytes.
    pub fn submit_assignment(
        &self,
        courseid: i64,
        folderid: i64,
        filename: &str,
        bytes: &[u8],
        comment: Option<&str>,
    ) -> Result<Value, String> {
        if courseid <= 0 || folderid <= 0 {
            return Err("Provide integer courseid and folderid > 0.".into());
        }
        let filename = sanitize_upload_filename(filename)?;
        const MAX_BYTES: usize = 12 * 1024 * 1024;
        if bytes.is_empty() {
            return Err("The submission file is empty.".into());
        }
        if bytes.len() > MAX_BYTES {
            return Err(
                "Submission files larger than 12 MB are refused. Submit from Brightspace instead."
                    .into(),
            );
        }
        let comment = comment.unwrap_or("").trim();
        if comment.chars().count() > 8_000 {
            return Err("Submission comment is too long (max 8000 characters).".into());
        }
        let description = json!({
            "Text": comment,
            "Html": Value::Null,
        });
        let boundary = format!("student-mcp-{}", random_boundary());
        let mime = mime_for_filename(&filename);
        let mut body = Vec::with_capacity(bytes.len() + 512);
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(b"Content-Type: application/json\r\n\r\n");
        body.extend_from_slice(description.to_string().as_bytes());
        body.extend_from_slice(b"\r\n");
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\n")
                .as_bytes(),
        );
        body.extend_from_slice(format!("Content-Type: {mime}\r\n\r\n").as_bytes());
        body.extend_from_slice(bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        let url = format!(
            "{}/d2l/api/le/{LE}/{courseid}/dropbox/folders/{folderid}/submissions/mysubmissions/",
            self.config.base_url
        );
        let (status, raw) = if self.browser.enabled() {
            let reply = self.browser.request(
                "POST",
                &url,
                Some(&body),
                Some(&format!("multipart/mixed; boundary={boundary}")),
                false,
                512 * 1024,
            )?;
            if !(200..300).contains(&reply.status) {
                return Err(format!(
                    "Brightspace submission returned HTTP {}. Verify state before retrying.",
                    reply.status
                ));
            }
            (
                reply.status,
                String::from_utf8(reply.bytes)
                    .map_err(|_| "Invalid submission response. Verify state before retrying.")?,
            )
        } else {
            let response = self
                .authorize(self.agent.post(&url))
                .set(
                    "Content-Type",
                    &format!("multipart/mixed; boundary={boundary}"),
                )
                .send_bytes(&body)
                .map_err(|error| match error {
                    ureq::Error::Status(401, _) => {
                        "Brightspace session or token expired or refused. Reconnect in the app."
                            .to_string()
                    }
                    ureq::Error::Status(403, _) => {
                        "Brightspace denied this submission. The folder may be closed or not accept files from your role."
                            .into()
                    }
                    ureq::Error::Status(404, _) => {
                        "Brightspace dropbox folder not found. Use folderid from brightspace_assignments."
                            .into()
                    }
                    ureq::Error::Status(405, _) => {
                        "Brightspace refused this submission method for the folder (text-only or on-paper folders cannot take a file this way)."
                            .into()
                    }
                    ureq::Error::Status(code, _) => {
                        format!("Brightspace submission returned HTTP error {code}.")
                    }
                    _ => "Cannot submit this Brightspace assignment.".into(),
                })?;
            if !(200..300).contains(&response.status()) {
                return Err(
                    "Brightspace redirected the submission. Credentials were not forwarded to another host."
                        .into(),
                );
            }
            // Some tenants return empty 200; others return EntityDropbox JSON.
            let status = response.status();
            let mut raw = String::new();
            response
                .into_reader()
                .take(512 * 1024 + 1)
                .read_to_string(&mut raw)
                .map_err(|_| "Cannot read submission response; success is not confirmed. Verify state before retrying.")?;
            if raw.len() > 512 * 1024 {
                return Err("Submission response exceeded limit; success is not confirmed. Verify state before retrying.".into());
            }
            (status, raw)
        };
        let parsed = crate::services::write_response::brightspace(raw.as_bytes())?;
        let result = if let Some(value) = parsed {
            json!({
                "ok": true,
                "courseid": courseid,
                "folderid": folderid,
                "filename": filename,
                "bytes": bytes.len(),
                "submission": crate::redact::scrub(value, &self.config.token),
            })
        } else {
            json!({
                "ok": true,
                "courseid": courseid,
                "folderid": folderid,
                "filename": filename,
                "bytes": bytes.len(),
                "httpStatus": status,
                "note": "Submission accepted. Confirm with brightspace_assignment_status."
            })
        };
        Ok(result)
    }

    pub fn quizzes(&self, courseid: i64) -> Result<Value, String> {
        let page = self.course_get(courseid, "quizzes/")?;
        Ok(summarize_quizzes(courseid, &page))
    }

    pub fn quiz_status(&self, courseid: i64, quizid: i64) -> Result<Value, String> {
        if courseid <= 0 || quizid <= 0 {
            return Err("Provide integer courseid and quizid > 0.".into());
        }
        let quiz = self.course_get(courseid, &format!("quizzes/{quizid}"))?;
        let mut attempts = json!({"Objects": []});
        if let Ok(user) = self.whoami() {
            if let Some(uid) = user.get("Identifier").and_then(Value::as_str) {
                if let Ok(page) = self.get(
                    &format!("/d2l/api/le/{LE}/{courseid}/quizzes/{quizid}/attempts/"),
                    &[("userId", uid.into())],
                ) {
                    attempts = page;
                }
            }
        }
        Ok(json!({
            "courseid": courseid,
            "quiz": compact_quiz(&quiz),
            "attempts": attempts,
        }))
    }

    pub fn calendar(&self, courseid: Option<i64>, days: i64) -> Result<Value, String> {
        let days = days.clamp(1, 365);
        let (start, end) = window_utc(days);
        let course_ids = match courseid {
            Some(id) if id > 0 => vec![id],
            Some(_) => return Err("Provide an integer courseid > 0.".into()),
            None => self.course_ids()?,
        };
        if course_ids.is_empty() {
            return Ok(json!({"days": days, "events": []}));
        }
        let mut events = Vec::new();
        // Brightspace caps multi-OU queries; batch a few courses per request.
        for chunk in course_ids.chunks(10) {
            let page = self.calendar_page(chunk, &start, &end, false)?;
            events.extend(list_objects(&page).into_iter().map(compact_event));
        }
        Ok(json!({
            "days": days,
            "startDateTime": start,
            "endDateTime": end,
            "events": events,
        }))
    }

    fn calendar_page(
        &self,
        course_ids: &[i64],
        start: &str,
        end: &str,
        due_only: bool,
    ) -> Result<Value, String> {
        let csv = course_ids
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let mut query = vec![
            ("orgUnitIdsCSV", csv),
            ("startDateTime", start.into()),
            ("endDateTime", end.into()),
        ];
        if due_only {
            query.push(("eventType", "6".into())); // Valence EVENTTYPE_T: DueDate
        }
        self.get(
            &format!("/d2l/api/le/{LE}/calendar/events/myEvents/"),
            &query,
        )
    }

    pub fn deadlines(&self, days: i64, courseids: Option<Vec<i64>>) -> Result<Value, String> {
        let days = days.clamp(1, 365);
        let (names, all_courses) = self.course_labels()?;
        let mut sources = DeadlineSources::default();
        let mut course_ids = match courseids {
            Some(ids) if !ids.is_empty() => ids,
            _ => {
                if !all_courses {
                    sources.errors.push(json!({"source":"courses",
                        "error":"Brightspace enrollments were not fully paginated. Select course IDs to narrow the scan."}));
                }
                names.keys().copied().collect()
            }
        };
        let mut visited = HashSet::new();
        course_ids.retain(|id| visited.insert(*id));
        let (now, end) = window_utc(days);
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        for &courseid in &course_ids {
            let course_name = names.get(&courseid);
            for (kind, path, excluded) in [
                ("assignment", "dropbox/folders/", ("IsHidden", true)),
                ("quiz", "quizzes/", ("IsActive", false)),
            ] {
                let rows = sources.rows(self.course_get(courseid, path), kind, &[courseid]);
                for row in rows {
                    if row.get(excluded.0).and_then(Value::as_bool) == Some(excluded.1) {
                        continue;
                    }
                    let Some(due) = row["DueDate"].as_str() else {
                        continue;
                    };
                    if !in_deadline_window(due, &now, &end, false) {
                        continue;
                    }
                    let id = if kind == "quiz" {
                        row.get("QuizId").or_else(|| row.get("Id"))
                    } else {
                        row.get("Id")
                    };
                    if id.and_then(Value::as_i64).is_some_and(|id| {
                        !seen.insert((kind, courseid, id, deadline_time_key(due).to_string()))
                    }) {
                        continue;
                    }
                    items.push(json!({
                        "type": kind, "courseid": courseid, "course": course_name,
                        "id": id, "name": row.get("Name"), "due": due,
                    }));
                }
            }
        }
        for chunk in course_ids.chunks(10) {
            let events = sources.rows(
                self.calendar_page(chunk, &now, &end, true),
                "calendar",
                chunk,
            );
            for event in events {
                let Some(courseid) = event["OrgUnitId"].as_i64().filter(|id| chunk.contains(id))
                else {
                    continue;
                };
                if !matches!(event["EventType"].as_i64(), None | Some(0 | 6)) {
                    continue;
                }
                let start = event["StartDateTime"].as_str();
                let Some(due) = start.or_else(|| event["StartDay"].as_str()) else {
                    continue;
                };
                if !in_deadline_window(due, &now, &end, start.is_none()) {
                    continue;
                }
                let time = deadline_time_key(due).to_string();
                let associated = &event["AssociatedEntity"];
                let kind = match associated["AssociatedEntityType"].as_str() {
                    Some("D2L.LE.Dropbox.Dropbox") => Some("assignment"),
                    Some("D2L.LE.Quizzing.Quiz") => Some("quiz"),
                    _ => None,
                };
                if kind
                    .zip(associated["AssociatedEntityId"].as_i64())
                    .is_some_and(|(kind, id)| seen.contains(&(kind, courseid, id, time.clone())))
                {
                    continue;
                }
                if event["CalendarEventId"]
                    .as_i64()
                    .is_some_and(|id| !seen.insert(("calendar", courseid, id, time)))
                {
                    continue;
                }
                items.push(json!({
                    "type": "calendar", "courseid": courseid,
                    "course": event.get("OrgUnitName").or_else(|| event.get("OrgUnitCode")).or_else(|| names.get(&courseid)),
                    "id": event.get("CalendarEventId"), "name": event.get("Title"),
                    "due": due, "eventType": event.get("EventType"),
                }));
            }
        }
        if sources.read == 0 && !sources.errors.is_empty() {
            return Err(format!(
                "All Brightspace deadline sources failed: {}",
                json!(sources.errors)
            ));
        }
        items.sort_by(|a, b| {
            let left = a.get("due").and_then(Value::as_str).unwrap_or("");
            let right = b.get("due").and_then(Value::as_str).unwrap_or("");
            deadline_time_key(left).cmp(deadline_time_key(right))
        });
        Ok(json!({
            "days": days,
            "from": now,
            "until": end,
            "partial": !sources.errors.is_empty(),
            "errors": sources.errors,
            "items": items,
        }))
    }

    pub fn news(&self, courseid: i64) -> Result<Value, String> {
        let items = self.course_get(courseid, "news/")?;
        Ok(json!({
            "courseid": courseid,
            "items": as_array(&items).into_iter().map(compact_news).collect::<Vec<_>>(),
        }))
    }

    fn course_get(&self, courseid: i64, resource: &str) -> Result<Value, String> {
        if courseid <= 0 {
            return Err("Provide an integer courseid > 0.".into());
        }
        self.get(&format!("/d2l/api/le/{LE}/{courseid}/{resource}"), &[])
    }

    fn course_ids(&self) -> Result<Vec<i64>, String> {
        Ok(self.course_labels()?.0.into_keys().collect())
    }

    fn course_labels(&self) -> Result<(std::collections::BTreeMap<i64, Value>, bool), String> {
        let mut labels = std::collections::BTreeMap::new();
        let mut bookmark: Option<String> = None;
        let mut seen = HashSet::new();
        for _ in 0..20 {
            let page = self.courses(bookmark.as_deref())?;
            let items = page["Items"]
                .as_array()
                .ok_or("Brightspace did not return course enrollments.")?;
            for item in items {
                if let Some(id) = item
                    .pointer("/OrgUnit/Id")
                    .and_then(Value::as_i64)
                    .filter(|id| *id > 0)
                {
                    let name = item
                        .pointer("/OrgUnit/Name")
                        .cloned()
                        .or_else(|| item.pointer("/OrgUnit/Code").cloned())
                        .unwrap_or(Value::Null);
                    labels.insert(id, name);
                }
            }
            let more = page
                .pointer("/PagingInfo/HasMoreItems")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if !more {
                return Ok((labels, true));
            }
            let next = page
                .pointer("/PagingInfo/Bookmark")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty());
            let Some(next) = next.filter(|value| seen.insert((*value).to_string())) else {
                break;
            };
            bookmark = Some(next.to_string());
        }
        Ok((labels, false))
    }
}

pub fn activate(
    settings: &mut crate::config::Settings,
    url: &str,
    token: &str,
) -> Result<String, String> {
    let token = token.trim();
    if token.is_empty() {
        return Err(
            "Paste d2lSessionVal and d2lSecureSessionVal, or an OAuth access token.".into(),
        );
    }
    if !session::session_cookie_auth(token) && token.chars().any(char::is_whitespace) {
        return Err(
            "Enter an access token without spaces, or both d2lSessionVal and d2lSecureSessionVal cookie values.".into(),
        );
    }
    let base_url = crate::config::normalize_brightspace_url(url)?;
    let client = BrightspaceClient::new(BrightspaceConfig {
        base_url: base_url.clone(),
        token: token.into(),
    });
    client.whoami()?;
    // Verify useful student access too, rather than saving a profile-only token.
    let courses = client.courses(None)?;
    if courses.get("Items").and_then(Value::as_array).is_none() {
        return Err("Brightspace did not return course enrollments.".into());
    }
    let mut updated = settings.clone();
    updated.brightspace = Some(crate::config::BrightspaceSettings {
        url: Some(base_url),
        token: Some(token.into()),
    });
    updated.save_service("brightspace").map_err(|error| {
        format!("Cannot save Brightspace credentials to the private config file: {error}")
    })?;
    *settings = updated;
    Ok("Brightspace connected.".into())
}

/// Resolve file bytes for brightspace_assignment_submit from path, base64, or plain text.
pub fn submission_bytes(args: &Value) -> Result<(String, Vec<u8>), String> {
    let path = args
        .get("path")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let base64 = args
        .get("content_base64")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let text = args
        .get("text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let filename_arg = args
        .get("filename")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());

    match (path, base64, text) {
        (Some(path), None, None) => {
            let path = PathBuf::from(path);
            let meta = std::fs::metadata(&path).map_err(|_| {
                "Cannot read that path. Provide an absolute path on the machine running student-mcp."
                    .to_string()
            })?;
            if !meta.is_file() {
                return Err("path must point to a regular file.".into());
            }
            const MAX_BYTES: u64 = 12 * 1024 * 1024;
            if meta.len() > MAX_BYTES {
                return Err("Submission files larger than 12 MB are refused.".into());
            }
            let bytes = std::fs::read(&path)
                .map_err(|_| "Cannot read that file for submission.".to_string())?;
            let name = filename_arg
                .map(str::to_string)
                .unwrap_or_else(|| {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("submission.bin")
                        .to_string()
                });
            Ok((name, bytes))
        }
        (None, Some(encoded), None) => {
            let filename = filename_arg
                .ok_or("Provide filename when using content_base64.")?
                .to_string();
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(encoded.as_bytes())
                .map_err(|_| "content_base64 is not valid base64.".to_string())?;
            Ok((filename, bytes))
        }
        (None, None, Some(text)) => {
            let filename = filename_arg.unwrap_or("submission.txt").to_string();
            Ok((filename, text.as_bytes().to_vec()))
        }
        (None, None, None) => Err(
            "Provide path (local file on the student-mcp host), content_base64 + filename, or text."
                .into(),
        ),
        _ => Err(
            "Provide only one of path, content_base64, or text for the submission file.".into(),
        ),
    }
}

pub fn tools() -> Vec<Value> {
    let course = json!({"type":"integer","minimum":1});
    let mut tools = vec![
        json!({"name":"brightspace_status","description":"Check the connected Brightspace / myCourses account.","annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_my_courses","description":"List one page of the connected student's Brightspace courses. Use PagingInfo.Bookmark when HasMoreItems is true.","inputSchema":{"type":"object","properties":{"bookmark":{"type":"string"}}},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_course_content","description":"Table of contents and resources for a Brightspace course. Pass a file topic's Id (not a module Id) as topicid to brightspace_file to read its document or get a user-openable PDF link in links.download; do not share internal file URLs.","inputSchema":{"type":"object","properties":{"courseid":course},"required":["courseid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_file","description":"Use courseid and file topicid from brightspace_course_content; external URLs are not downloaded.","inputSchema":{"type":"object","properties":{"courseid":course,"topicid":{"type":"integer","minimum":1},"format":{"type":"string","enum":["file","text","images"]},"find":{"type":"string"},"page_from":{"type":"integer","minimum":1},"page_to":{"type":"integer","minimum":1}},"required":["courseid","topicid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_grades","description":"Visible grade values for the connected student in a Brightspace course.","inputSchema":{"type":"object","properties":{"courseid":course},"required":["courseid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_assignments","description":"Dropbox / assignment folders for a course, including DueDate when set. Prefer brightspace_deadlines for a cross-course due list.","inputSchema":{"type":"object","properties":{"courseid":course},"required":["courseid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_assignment_status","description":"One dropbox folder plus the connected student's submissions and feedback.","inputSchema":{"type":"object","properties":{"courseid":course,"folderid":{"type":"integer","minimum":1}},"required":["courseid","folderid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_assignment_submit","description":"Submit a file to a Brightspace dropbox folder (student write). Provide courseid + folderid from brightspace_assignments, and exactly one of: path (absolute file on the student-mcp host), content_base64 + filename, or text (optional filename, default submission.txt). Optional comment becomes the submission description. Confirm with the user before calling; irreversible for the course. Max 12 MB.","inputSchema":{"type":"object","properties":{"courseid":course,"folderid":{"type":"integer","minimum":1},"path":{"type":"string","description":"Absolute path to a local file on the machine running student-mcp."},"content_base64":{"type":"string","description":"Base64 file bytes when path is unavailable."},"filename":{"type":"string","description":"Required with content_base64; optional override for path/text."},"text":{"type":"string","description":"UTF-8 text body when submitting a plain-text file."},"comment":{"type":"string","description":"Optional submission comment / description."}},"required":["courseid","folderid"]},"annotations":{"readOnlyHint":false,"destructiveHint":true}}),
        json!({"name":"brightspace_quizzes","description":"Quizzes in a course, including DueDate / StartDate / EndDate when set.","inputSchema":{"type":"object","properties":{"courseid":course},"required":["courseid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_quiz_status","description":"One quiz definition plus the connected student's attempts when available.","inputSchema":{"type":"object","properties":{"courseid":course,"quizid":{"type":"integer","minimum":1}},"required":["courseid","quizid"]},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_calendar","description":"Upcoming calendar events for the student. Optional courseid limits to one course; days defaults to 60.","inputSchema":{"type":"object","properties":{"courseid":course,"days":{"type":"integer","minimum":1,"maximum":365}}},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_deadlines","description":"Upcoming due work from assignments, quizzes and calendar DueDate events, sorted by date. Check partial/errors for missing sources.","inputSchema":{"type":"object","properties":{"days":{"type":"integer","minimum":1,"maximum":365,"description":"How many days ahead to look (default 60)."},"courseids":{"type":"array","items":{"type":"integer"}}}},"annotations":{"readOnlyHint":true}}),
        json!({"name":"brightspace_news","description":"Course news / announcements for one Brightspace course.","inputSchema":{"type":"object","properties":{"courseid":course},"required":["courseid"]},"annotations":{"readOnlyHint":true}}),
    ];
    for tool in &mut tools {
        if tool.get("annotations").is_none() {
            tool["annotations"] = json!({"readOnlyHint": true});
        }
    }
    tools.extend(student_tools::tools());
    tools
}

fn sanitize_upload_filename(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Provide a non-empty filename.".into());
    }
    let base = Path::new(name)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .trim();
    if base.is_empty() || base == "." || base == ".." {
        return Err("filename must be a plain file name, not a path.".into());
    }
    if base
        .chars()
        .any(|ch| matches!(ch, '/' | '\\' | '\0' | '"' | '\r' | '\n'))
    {
        return Err("filename contains forbidden characters.".into());
    }
    if base.len() > 180 {
        return Err("filename is too long.".into());
    }
    Ok(base.to_string())
}

fn mime_for_filename(name: &str) -> &'static str {
    match Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "pdf" => "application/pdf",
        "txt" | "md" | "csv" => "text/plain",
        "html" | "htm" => "text/html",
        "json" => "application/json",
        "zip" => "application/zip",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        _ => "application/octet-stream",
    }
}

fn random_boundary() -> String {
    let mut bytes = [0u8; 12];
    if getrandom::getrandom(&mut bytes).is_err() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        return format!("{nanos:x}");
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn summarize_assignments(courseid: i64, folders: &Value) -> Value {
    let items: Vec<Value> = as_array(folders)
        .into_iter()
        .filter(|folder| folder.get("IsHidden").and_then(Value::as_bool) != Some(true))
        .map(|folder| compact_assignment(&folder))
        .collect();
    json!({"courseid": courseid, "assignments": items})
}

fn compact_assignment(folder: &Value) -> Value {
    json!({
        "id": folder.get("Id"),
        "name": folder.get("Name"),
        "due": folder.get("DueDate"),
        "availability": folder.get("Availability"),
        "submissionType": folder.get("SubmissionType"),
        "dropboxType": folder.get("DropboxType"),
        "gradeItemId": folder.get("GradeItemId"),
        "isHidden": folder.get("IsHidden"),
        "totalFiles": folder.get("TotalFiles"),
        "instructions": richtext_plain(folder.get("CustomInstructions")),
    })
}

fn summarize_quizzes(courseid: i64, page: &Value) -> Value {
    let items: Vec<Value> = list_objects(page)
        .into_iter()
        .map(|q| compact_quiz(&q))
        .collect();
    json!({"courseid": courseid, "quizzes": items, "paging": page.get("Next").or_else(|| page.get("PagingInfo"))})
}

fn compact_quiz(quiz: &Value) -> Value {
    json!({
        "id": quiz.get("QuizId").or_else(|| quiz.get("Id")),
        "name": quiz.get("Name"),
        "isActive": quiz.get("IsActive"),
        "due": quiz.get("DueDate"),
        "start": quiz.get("StartDate"),
        "end": quiz.get("EndDate"),
        "attemptsAllowed": quiz.get("AttemptsAllowed"),
        "timeLimit": quiz.get("SubmissionTimeLimit"),
        "gradeItemId": quiz.get("GradeItemId"),
    })
}

fn compact_event(event: Value) -> Value {
    json!({
        "id": event.get("CalendarEventId"),
        "courseid": event.get("OrgUnitId"),
        "course": event.get("OrgUnitName").or_else(|| event.get("OrgUnitCode")),
        "title": event.get("Title"),
        "description": event.get("Description"),
        "start": event.get("StartDateTime").or_else(|| event.get("StartDay")),
        "end": event.get("EndDateTime").or_else(|| event.get("EndDay")),
        "eventType": event.get("EventType"),
        "associated": event.get("AssociatedEntity"),
        "url": event.get("CalendarEventViewUrl"),
    })
}

fn compact_news(item: Value) -> Value {
    json!({
        "id": item.get("Id"),
        "title": item.get("Title"),
        "body": richtext_plain(item.get("Body")),
        "created": item.get("CreatedDate"),
        "start": item.get("StartDate"),
        "end": item.get("EndDate"),
        "isPinned": item.get("IsPinned"),
        "attachments": item.get("Attachments"),
    })
}

fn richtext_plain(value: Option<&Value>) -> Value {
    let Some(value) = value else {
        return Value::Null;
    };
    if let Some(text) = value.get("Text").and_then(Value::as_str) {
        return json!(text);
    }
    if let Some(html) = value.get("Html").and_then(Value::as_str) {
        return json!(html);
    }
    value.clone()
}

fn as_array(value: &Value) -> Vec<Value> {
    value.as_array().cloned().unwrap_or_default()
}

fn list_objects(page: &Value) -> Vec<Value> {
    list_rows(page).cloned().unwrap_or_default()
}

fn list_rows(page: &Value) -> Option<&Vec<Value>> {
    page.get("Objects")
        .or_else(|| page.get("Items"))
        .and_then(Value::as_array)
        .or_else(|| page.as_array())
}

#[derive(Default)]
struct DeadlineSources {
    read: usize,
    errors: Vec<Value>,
}

impl DeadlineSources {
    fn rows(
        &mut self,
        reply: Result<Value, String>,
        source: &str,
        course_ids: &[i64],
    ) -> Vec<Value> {
        let page = reply.and_then(|page| {
            if list_rows(&page).is_none() {
                return Err("Brightspace did not return a list.".into());
            }
            Ok(page)
        });
        match page {
            Ok(page) => {
                self.read += 1;
                if page.pointer("/PagingInfo/HasMoreItems") == Some(&Value::Bool(true))
                    || page["Next"].as_str().is_some_and(|next| !next.is_empty())
                {
                    self.errors
                        .push(json!({"source":source,"courseids":course_ids,
                        "error":"Brightspace returned more pages than were checked."}));
                }
                list_objects(&page)
            }
            Err(error) => {
                self.errors
                    .push(json!({"source":source,"courseids":course_ids,"error":error}));
                Vec::new()
            }
        }
    }
}

// Brightspace UTC dates are ISO strings. Treat whole seconds with and without
// a zero millisecond suffix alike; keep the exact date in the response.
fn deadline_time_key(value: &str) -> &str {
    let Some(utc) = value.strip_suffix('Z') else {
        return value;
    };
    if let Some((whole, fraction)) = utc.split_once('.') {
        let fraction = fraction.trim_end_matches('0');
        if fraction.is_empty() {
            return whole;
        }
        return &utc[..whole.len() + 1 + fraction.len()];
    }
    utc
}

fn in_deadline_window(due: &str, start: &str, end: &str, all_day: bool) -> bool {
    let Some(day) = due.get(..10) else {
        return false;
    };
    if all_day {
        // StartDay is a local calendar date; do not invent an exact UTC time.
        return day >= &start[..10] && day <= &end[..10];
    }
    let due = deadline_time_key(due);
    due >= deadline_time_key(start) && due <= deadline_time_key(end)
}

fn utc_now() -> String {
    format_utc(SystemTime::now())
}

fn utc_plus_days(days: i64) -> String {
    let secs = days.saturating_mul(24 * 60 * 60) as u64;
    format_utc(SystemTime::now() + Duration::from_secs(secs))
}

fn window_utc(days: i64) -> (String, String) {
    (utc_now(), utc_plus_days(days))
}

fn format_utc(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    // Manual UTC formatting avoids pulling chrono solely for Brightspace windows.
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400) as u32;
    let (y, m, d) = civil_from_days(days);
    let hh = tod / 3600;
    let mm = (tod % 3600) / 60;
    let ss = tod % 60;
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}.000Z")
}

/// Howard Hinnant civil_from_days (proleptic Gregorian).
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64 + era * 400) as i32;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    fn server(
        responses: Vec<(u16, String)>,
    ) -> (BrightspaceConfig, std::thread::JoinHandle<Vec<String>>) {
        server_with_mime(responses, "application/json")
    }

    fn server_with_mime(
        responses: Vec<(u16, String)>,
        mime: &'static str,
    ) -> (BrightspaceConfig, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let config = BrightspaceConfig {
            base_url: format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port()),
            token: "test-private-token".into(),
        };
        let worker = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for (status, body) in responses {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                        break;
                    }
                    request.push_str(&line);
                }
                requests.push(request);
                write!(stream, "HTTP/1.1 {status} Test\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
            requests
        });
        (config, worker)
    }

    #[test]
    fn file_tool_delivers_pdf_resource_without_exposing_authentication() {
        let (mut config, worker) = server_with_mime(
            vec![(200, "%PDF-1.4\nfixture\n%%EOF".into())],
            "application/pdf",
        );
        config.token = "d2lSessionVal=private-one; d2lSecureSessionVal=private-two".into();
        let settings = crate::config::Settings {
            brightspace: Some(crate::config::BrightspaceSettings {
                url: Some(config.base_url),
                token: Some(config.token),
            }),
            ..Default::default()
        };
        let reply = crate::mcp::dispatch_tool(
            &settings,
            "student_file",
            &json!({"service":"brightspace","course_id":"42","topic_id":"17"}),
        );
        assert_eq!(reply["isError"], false, "{reply}");
        let content = reply["content"].as_array().unwrap();
        let resource = content
            .iter()
            .find_map(|item| item.get("resource"))
            .unwrap();
        assert_eq!(resource["mimeType"], "application/pdf");
        assert!(resource["uri"]
            .as_str()
            .unwrap()
            .starts_with("brightspace://file/"));
        assert!(resource["blob"].is_string());
        assert!(!reply.to_string().contains("private-one"));
        assert!(!reply.to_string().contains("private-two"));
        let requests = worker.join().unwrap();
        assert_eq!(requests.len(), 1);
        assert!(requests[0].starts_with("GET /d2l/api/le/1.82/42/content/topics/17/file "));
        assert!(requests[0].contains(session::BROWSER_UA));
        assert!(requests[0]
            .to_lowercase()
            .contains("cookie: d2lsessionval=private-one"));
    }

    #[test]
    fn file_download_supports_text_and_bearer_auth() {
        let (config, worker) =
            server_with_mime(vec![(200, "Read chapter five.".into())], "text/plain");
        let result = BrightspaceClient::new(config)
            .download_file(
                42,
                17,
                &crate::delivery::FileQuery {
                    format: crate::delivery::FileFormat::Text,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(result["text"], "Read chapter five.");
        let requests = worker.join().unwrap();
        assert!(requests[0]
            .to_lowercase()
            .contains("authorization: bearer test-private-token"));
    }

    #[test]
    fn file_download_rejects_errors_redirects_login_pages_and_oversized_files() {
        for (status, mime, body) in [
            (401, "text/plain", "test-private-token".into()),
            (403, "text/plain", "test-private-token".into()),
            (404, "text/plain", "test-private-token".into()),
            (302, "text/plain", String::new()),
            (200, "text/html", "<html>SSO login</html>".into()),
            (
                200,
                "application/octet-stream",
                "<!doctype html><html>login</html>".into(),
            ),
            (
                200,
                "application/json",
                r#"{"error":"test-private-token"}"#.into(),
            ),
            (200, "application/pdf", "x".repeat(1024 * 1024 + 1)),
        ] {
            let (config, worker) = server_with_mime(vec![(status, body)], mime);
            let query = crate::delivery::FileQuery {
                limits: crate::resources::ResourceLimits {
                    max_document_bytes: 1024 * 1024,
                    cache_bytes: 24 * 1024 * 1024,
                    max_heavy_reads: 1,
                },
                ..Default::default()
            };
            let error = BrightspaceClient::new(config)
                .download_file(42, 17, &query)
                .unwrap_err();
            assert!(!error.contains("test-private-token"));
            assert_eq!(worker.join().unwrap().len(), 1);
        }
    }

    #[test]
    fn saved_document_limit_applies_to_the_next_file_call() {
        crate::config::tests::with_temp_config(|| {
            let (config, worker) =
                server_with_mime(vec![(200, "x".repeat(1024 * 1024 + 1))], "application/pdf");
            std::fs::write(
                crate::config::config_path(),
                json!({
                    "brightspace": {"url": config.base_url, "token": config.token},
                    "resources": {"max_document_mib": 1}
                })
                .to_string(),
            )
            .unwrap();
            let reply = crate::mcp::dispatch_tool(
                &crate::config::Settings::load(),
                "brightspace_file",
                &json!({"courseid": 42, "topicid": 17}),
            );
            assert_eq!(reply["isError"], true);
            let message = reply["content"][0]["text"].as_str().unwrap();
            assert!(message.contains("configured 1 MiB"), "{message}");
            assert!(message.contains("student_resources"), "{message}");
            worker.join().unwrap();
        });
    }

    #[test]
    fn file_tool_validates_ids_and_format_before_network_access() {
        let settings = crate::config::Settings {
            brightspace: Some(crate::config::BrightspaceSettings {
                url: Some("http://127.0.0.1:1".into()),
                token: Some("secret".into()),
            }),
            ..Default::default()
        };
        for args in [
            json!({"courseid":42}),
            json!({"courseid":42,"topicid":"https://evil.example/file"}),
            json!({"courseid":0,"topicid":17}),
            json!({"courseid":42,"topicid":-1}),
            json!({"courseid":42,"topicid":17,"format":"invalid"}),
            json!({"courseid":42,"topicid":17,"page_from":0}),
        ] {
            let reply = crate::mcp::dispatch_tool(&settings, "brightspace_file", &args);
            assert_eq!(reply["isError"], true);
            assert!(!reply.to_string().contains("Cannot download"), "{reply}");
        }
    }

    #[test]
    fn reads_documented_routes_with_bearer_auth_and_encoded_bookmarks() {
        let (config, worker) = server(vec![
            (200, r#"{"Identifier":"123"}"#.into()),
            (
                200,
                r#"{"Items":[],"PagingInfo":{"HasMoreItems":true,"Bookmark":"next"}}"#.into(),
            ),
            (200, "[]".into()),
            (200, "[]".into()),
            (200, r#"[{"Id":9,"Name":"HW1","DueDate":"2026-11-01T23:59:00.000Z","IsHidden":false}]"#.into()),
            (200, r#"{"Objects":[{"QuizId":3,"Name":"Quiz 1","DueDate":"2026-11-02T12:00:00.000Z","IsActive":true}]}"#.into()),
            (200, r#"[{"Id":1,"Title":"Hello","Body":{"Text":"hi"},"CreatedDate":"2026-10-01T00:00:00.000Z"}]"#.into()),
        ]);
        let client = BrightspaceClient::new(config);
        assert_eq!(client.whoami().unwrap()["Identifier"], "123");
        assert_eq!(
            client.courses(Some("a&b")).unwrap()["PagingInfo"]["HasMoreItems"],
            true
        );
        client.content(42).unwrap();
        client.grades(42).unwrap();
        let assigns = client.assignments(42).unwrap();
        assert_eq!(assigns["assignments"][0]["name"], "HW1");
        assert_eq!(assigns["assignments"][0]["due"], "2026-11-01T23:59:00.000Z");
        let quizzes = client.quizzes(42).unwrap();
        assert_eq!(quizzes["quizzes"][0]["id"], 3);
        client.news(42).unwrap();
        let requests = worker.join().unwrap();
        for request in &requests {
            assert!(request.contains(session::BROWSER_UA));
            assert!(request
                .to_lowercase()
                .contains("authorization: bearer test-private-token"));
            assert!(!request.to_lowercase().contains("cookie:"));
            assert!(!request
                .lines()
                .next()
                .unwrap()
                .contains("test-private-token"));
        }
        assert!(requests[0].starts_with(&format!("GET /d2l/api/lp/{LP}/users/whoami ")));
        assert!(requests[1].contains("orgUnitTypeId=3&bookmark=a%26b"));
        assert!(requests[2].starts_with(&format!("GET /d2l/api/le/{LE}/42/content/toc ")));
        assert!(requests[3].starts_with(&format!(
            "GET /d2l/api/le/{LE}/42/grades/values/myGradeValues/ "
        )));
        assert!(requests[4].starts_with(&format!("GET /d2l/api/le/{LE}/42/dropbox/folders/ ")));
        assert!(requests[5].starts_with(&format!("GET /d2l/api/le/{LE}/42/quizzes/ ")));
        assert!(requests[6].starts_with(&format!("GET /d2l/api/le/{LE}/42/news/ ")));
    }

    #[test]
    fn session_cookies_are_sent_instead_of_a_bearer_token() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let config = BrightspaceConfig {
            base_url: format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port()),
            token: "d2lSessionVal=sess; d2lSecureSessionVal=secure".into(),
        };
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
                request.push_str(&line);
            }
            let body = r#"{"Identifier":"123"}"#;
            write!(stream, "HTTP/1.1 200 Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            request
        });
        let client = BrightspaceClient::new(config);
        assert_eq!(client.whoami().unwrap()["Identifier"], "123");
        let request = worker.join().unwrap().to_lowercase();
        assert!(request.contains("cookie: d2lsessionval=sess; d2lsecuresessionval=secure"));
        assert!(request.contains("x-csrf-token: sess"));
        assert!(!request.contains("authorization:"));
    }

    #[test]
    fn expired_and_forbidden_tokens_do_not_expose_response_secrets() {
        for code in [401, 403, 429] {
            let (config, worker) = server(vec![(code, "test-private-token".into())]);
            let error = BrightspaceClient::new(config).whoami().unwrap_err();
            assert!(!error.contains("test-private-token"));
            worker.join().unwrap();
        }
    }

    #[test]
    fn rejects_login_pages_redirects_and_unidentified_accounts() {
        for (status, body) in [(200, "<html>login</html>"), (200, "{}"), (302, "")] {
            let (config, worker) = server(vec![(status, body.into())]);
            assert!(BrightspaceClient::new(config).whoami().is_err());
            worker.join().unwrap();
        }
    }

    #[test]
    fn scrubs_credentials_from_api_results() {
        let (config, worker) = server(vec![(
            200,
            r#"{"Identifier":"123","token":"another-secret","message":"test-private-token"}"#
                .into(),
        )]);
        let result = BrightspaceClient::new(config).whoami().unwrap();
        assert_eq!(result["token"], "[redacted]");
        assert_eq!(result["message"], "[redacted]");
        worker.join().unwrap();
    }

    #[test]
    fn activation_failure_preserves_existing_credentials() {
        let (config, worker) = server(vec![(401, "{}".into())]);
        let mut settings = crate::config::Settings {
            brightspace: Some(crate::config::BrightspaceSettings {
                url: Some("https://old.example".into()),
                token: Some("old-token".into()),
            }),
            ..Default::default()
        };
        assert!(activate(&mut settings, &config.base_url, &config.token).is_err());
        assert_eq!(settings.brightspace().unwrap().token, "old-token");
        worker.join().unwrap();
    }

    #[test]
    fn activation_persists_only_after_profile_and_courses_are_verified() {
        crate::config::tests::with_temp_config(|| {
            let (config, worker) = server(vec![
                (200, r#"{"Identifier":"123"}"#.into()),
                (
                    200,
                    r#"{"Items":[],"PagingInfo":{"HasMoreItems":false}}"#.into(),
                ),
            ]);
            let mut settings = crate::config::Settings::default();
            activate(&mut settings, &config.base_url, &config.token).unwrap();
            let saved = crate::config::Settings::load();
            assert_eq!(saved.brightspace().unwrap().token, config.token);
            assert_eq!(saved.services_active(), vec!["brightspace"]);
            assert!(crate::mcp::tool_definitions(&saved)
                .iter()
                .any(|tool| tool["name"] == "brightspace_assignment_submit"));
            worker.join().unwrap();
        });
    }

    #[test]
    fn deadlines_merge_calendar_and_keep_distinct_assignments_with_the_same_title() {
        let future = utc_plus_days(14);
        let second = utc_plus_days(15);
        let calendar_day = utc_plus_days(16);
        let (config, worker) = server(vec![
            (200, r#"{"Items":[{"OrgUnit":{"Id":42,"Name":"CIVE"}},{"OrgUnit":{"Id":43}}]}"#.into()),
            (200, json!([
                {"Id":9,"Name":"HW","DueDate":future,"IsHidden":false},
                {"Id":10,"Name":"HW","DueDate":second,"IsHidden":false}
            ]).to_string()),
            (200, json!({"Objects":[{"QuizId":3,"Name":"Quiz 1","DueDate":future,"IsActive":true}]}).to_string()),
            (200, json!({"Objects":[
                {"CalendarEventId":21,"OrgUnitId":42,"Title":"Calendar only","EventType":6,
                 "StartDateTime":null,"StartDay":&calendar_day[..10]},
                {"CalendarEventId":22,"OrgUnitId":43,"Title":"Outside the filter","EventType":6,"StartDateTime":future},
                {"CalendarEventId":23,"OrgUnitId":42,"Title":"Assignment in calendar","EventType":6,
                 "StartDateTime":future.replace(".000Z","Z"),
                 "AssociatedEntity":{"AssociatedEntityType":"D2L.LE.Dropbox.Dropbox","AssociatedEntityId":9}},
                {"CalendarEventId":24,"OrgUnitId":42,"Title":"Reminder, no deadline","EventType":1,"StartDateTime":future}
            ]}).to_string()),
        ]);
        let settings = crate::config::Settings {
            brightspace: Some(crate::config::BrightspaceSettings {
                url: Some(config.base_url),
                token: Some(config.token),
            }),
            ..Default::default()
        };
        let reply = crate::mcp::dispatch_tool(
            &settings,
            "student_deadlines",
            &json!({"service":"brightspace","course_ids":["42","42"]}),
        );
        assert_eq!(reply["isError"], false, "{reply}");
        let result = &reply["structuredContent"];
        assert_eq!(result["partial"], false);
        let ids: Vec<_> = result["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| &item["id"])
            .collect();
        assert_eq!(json!(ids), json!([9, 3, 10, 21]));
        assert_eq!(result["items"][3]["due"], &calendar_day[..10]);
        let calls = worker.join().unwrap();
        assert_eq!(calls.len(), 4);
        assert!(calls[3].contains("orgUnitIdsCSV=42&"));
        assert!(calls[3].contains("eventType=6"));
        assert_eq!(
            calls
                .iter()
                .filter(|call| call.contains("myenrollments"))
                .count(),
            1
        );
    }

    #[test]
    fn deadlines_report_incomplete_sources_and_fail_when_all_sources_fail() {
        for (quiz_status, quiz_body) in [
            (200, r#"{"Objects":[],"Next":"another-page"}"#),
            (503, "{}"),
        ] {
            let (config, worker) = server(vec![
                (200, r#"{"Items":[{"OrgUnit":{"Id":42}}]}"#.into()),
                (503, "{}".into()),
                (quiz_status, quiz_body.into()),
                (200, r#"{"unexpected":"not a list"}"#.into()),
            ]);
            let result = BrightspaceClient::new(config).deadlines(60, None);
            worker.join().unwrap();
            if quiz_status == 200 {
                let result = result.unwrap();
                assert_eq!(result["items"], json!([]));
                assert_eq!(result["partial"], true);
                assert_eq!(result["errors"].as_array().unwrap().len(), 3);
            } else {
                assert!(result
                    .unwrap_err()
                    .contains("All Brightspace deadline sources failed"));
            }
        }
    }

    #[test]
    fn mcp_dispatch_reads_courses_and_rejects_invalid_course_ids() {
        let (config, worker) = server(vec![(
            200,
            r#"{"Items":[{"OrgUnit":{"Id":42}}],"PagingInfo":{"HasMoreItems":false}}"#.into(),
        )]);
        let settings = crate::config::Settings {
            brightspace: Some(crate::config::BrightspaceSettings {
                url: Some(config.base_url),
                token: Some(config.token),
            }),
            ..Default::default()
        };
        let reply = crate::mcp::dispatch_tool(&settings, "brightspace_my_courses", &json!({}));
        assert_eq!(reply["isError"], false);
        let courses: Value =
            serde_json::from_str(reply["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(courses["Items"][0]["OrgUnit"]["Id"], 42);
        worker.join().unwrap();
        for args in [
            json!({}),
            json!({"courseid":0}),
            json!({"courseid":"../users"}),
        ] {
            assert_eq!(
                crate::mcp::dispatch_tool(&settings, "brightspace_course_content", &args)
                    ["isError"],
                true
            );
        }
    }

    #[test]
    fn assignment_submit_rejects_invalid_arguments_before_network() {
        let settings = crate::config::Settings {
            brightspace: Some(crate::config::BrightspaceSettings {
                url: Some("http://127.0.0.1:1".into()),
                token: Some("secret".into()),
            }),
            ..Default::default()
        };
        let reply = crate::mcp::dispatch_tool(
            &settings,
            "brightspace_assignment_submit",
            &json!({"courseid": 0, "folderid": 9, "text": "hello"}),
        );
        assert_eq!(reply["isError"], true);
        assert!(reply.to_string().contains("courseid"));
    }

    #[test]
    fn assignment_submit_posts_multipart_mixed_with_file_and_comment() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let config = BrightspaceConfig {
            base_url: format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port()),
            token: "d2lSessionVal=sess; d2lSecureSessionVal=secure".into(),
        };
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut headers = String::new();
            let mut content_length = 0usize;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    content_length = value.trim().parse().unwrap_or(0);
                }
                headers.push_str(&line);
            }
            let mut body = vec![0u8; content_length];
            if content_length > 0 {
                use std::io::Read as _;
                reader.read_exact(&mut body).unwrap();
            }
            let response = r#"{"Status":"Submitted","EntityId":7}"#;
            write!(
                stream,
                "HTTP/1.1 200 Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",
                response.len()
            )
            .unwrap();
            (headers, body)
        });
        let client = BrightspaceClient::new(config);
        let result = client
            .submit_assignment(42, 9, "report.pdf", b"%PDF-fixture", Some("My work"))
            .unwrap();
        assert_eq!(result["ok"], true);
        assert_eq!(result["filename"], "report.pdf");
        assert_eq!(result["submission"]["EntityId"], 7);
        let (headers, body) = worker.join().unwrap();
        let headers_l = headers.to_ascii_lowercase();
        assert!(headers
            .starts_with("POST /d2l/api/le/1.82/42/dropbox/folders/9/submissions/mysubmissions/ "));
        assert!(headers_l.contains("content-type: multipart/mixed; boundary="));
        assert!(headers_l.contains("cookie: d2lsessionval=sess"));
        assert!(!headers_l.contains("authorization:"));
        let body_text = String::from_utf8_lossy(&body);
        assert!(body_text.contains("Content-Type: application/json"));
        assert!(body_text.contains("\"Text\":\"My work\""));
        assert!(body_text.contains("filename=\"report.pdf\""));
        assert!(body_text.contains("%PDF-fixture"));
    }

    #[test]
    fn assignment_submit_tool_accepts_text_payload() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut headers = String::new();
            let mut content_length = 0usize;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    content_length = value.trim().parse().unwrap_or(0);
                }
                headers.push_str(&line);
            }
            let mut body = vec![0u8; content_length];
            if content_length > 0 {
                use std::io::Read as _;
                reader.read_exact(&mut body).unwrap();
            }
            write!(
                stream,
                "HTTP/1.1 200 Test\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n[]"
            )
            .unwrap();
            (headers, body)
        });
        let settings = crate::config::Settings {
            brightspace: Some(crate::config::BrightspaceSettings {
                url: Some(format!("http://127.0.0.1:{port}")),
                token: Some("test-private-token".into()),
            }),
            ..Default::default()
        };
        let reply = crate::mcp::dispatch_tool(
            &settings,
            "brightspace_assignment_submit",
            &json!({
                "courseid": 42,
                "folderid": 9,
                "text": "answer body",
                "filename": "answers.txt",
                "comment": "final"
            }),
        );
        assert_eq!(reply["isError"], false, "{reply}");
        assert!(!reply.to_string().contains("test-private-token"));
        let (headers, body) = worker.join().unwrap();
        assert!(
            headers.contains("Authorization: Bearer test-private-token")
                || headers
                    .to_ascii_lowercase()
                    .contains("authorization: bearer test-private-token")
        );
        let body_text = String::from_utf8_lossy(&body);
        assert!(body_text.contains("answer body"));
        assert!(body_text.contains("filename=\"answers.txt\""));
    }

    #[test]
    fn write_tool_is_marked_destructive_not_read_only() {
        let submit = tools()
            .into_iter()
            .find(|tool| tool["name"] == "brightspace_assignment_submit")
            .unwrap();
        assert_eq!(submit["annotations"]["readOnlyHint"], false);
        assert_eq!(submit["annotations"]["destructiveHint"], true);
        for tool in tools() {
            assert!(tool["annotations"]["readOnlyHint"].is_boolean());
        }
    }
}
