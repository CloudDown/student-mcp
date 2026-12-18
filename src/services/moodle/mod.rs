//! Moodle client and per-account metadata index. Workflows share this client,
//! while transport and the short-lived file cache have separate policies.
use crate::config::MoodleConfig;
use serde_json::{json, Value};

mod assessments;
mod catalog;
mod courses;
mod deadlines;
pub(crate) mod download;
mod files;
mod format;
mod grades;
mod index;
mod messages;
mod research;
mod search_terms;
mod tools;
mod transport;

#[cfg(test)]
use crate::delivery::{FileFormat, FileQuery};
pub(crate) use files::file_download_url;
use format::{plain_text, truncate};
#[cfg(test)]
use search_terms::resolve_search_courses;
pub(crate) use tools::{dispatch, tools};
pub(crate) use transport::request_mobile_token;
#[cfg(test)]
mod regression;
#[cfg(test)]
pub(crate) mod tests;

/// Blocking Moodle Web Services client (one instance per request is fine).
pub struct MoodleClient {
    base_url: String,
    token: String,
    agent: ureq::Agent,
    index: Option<index::Index>,
    memory: Option<crate::knowledge::Memory>,
    refresh: bool,
}

impl MoodleClient {
    pub fn new(config: &MoodleConfig) -> Self {
        MoodleClient {
            base_url: config.base_url.clone(),
            token: config.token.clone(),
            agent: transport::agent(),
            index: None,
            memory: None,
            refresh: false,
        }
    }

    pub(crate) fn with_index(mut self, account: &str, refresh: bool) -> Self {
        self.index = index::Index::for_account(&self.base_url, &self.token, account);
        self.memory = crate::knowledge::Memory::new(
            crate::services::Service::Moodle,
            account,
            &self.base_url,
            &self.token,
        );
        self.refresh = refresh;
        self
    }

    fn indexed(
        &self,
        key: &str,
        fetch: impl FnOnce() -> Result<Value, String>,
    ) -> Result<(Value, Value), String> {
        if !self.refresh {
            if let Some(hit) = self
                .index
                .as_ref()
                .and_then(|index| index.get(key, unix_now()))
            {
                return Ok(hit);
            }
        }
        let value = fetch()?;
        if !value.is_array() {
            return Err(
                "Moodle did not return the expected course/content list; coverage is unknown."
                    .into(),
            );
        }
        let now = unix_now();
        let stored = self
            .index
            .as_ref()
            .is_some_and(|index| index.put(key, &value, now));
        Ok((
            value,
            json!({"status":"fresh", "fetchedAt":now, "persisted":stored}),
        ))
    }

    fn content_snapshot(&self, courseid: i64) -> Result<(Value, Value), String> {
        if courseid <= 0 {
            return Err("Provide an integer courseid > 0.".into());
        }
        self.indexed(&format!("course:{courseid}"), || {
            let raw = self.call("core_course_get_contents", &json!({"courseid":courseid}))?;
            let sections = research::snapshot(&raw)?;
            if let Some(memory) = &self.memory {
                let _ = memory.snapshot(&self.base_url, &self.token, courseid, &sections);
            }
            Ok(sections)
        })
    }

    fn userid(&self) -> Result<i64, String> {
        self.site_info()?
            .get("userid")
            .and_then(Value::as_i64)
            .ok_or_else(|| "Moodle did not return the token's user ID.".into())
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn courseids_payload(courseids: Option<&[i64]>) -> Value {
    match courseids {
        Some(ids) if !ids.is_empty() => json!({ "courseids": ids }),
        _ => json!({}),
    }
}
