//! Local, account-scoped study memory. Never persist originals, images, credentials
//! or assistant instructions. A document version, not its name, owns its evidence.
use crate::{config::Settings, services::Service};
use rusqlite::{params, Connection, OptionalExtension, Result, TransactionBehavior};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf, time::Duration};

mod catalogue;
mod tools;
pub(crate) use tools::{definitions, handle};

pub(crate) fn is_tool(name: &str) -> bool {
    matches!(name, "student_map" | "student_knowledge" | "student_learn")
}

#[cfg(test)]
mod tests;

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Memory(PathBuf);

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Source {
    memory: Memory,
    selector: String,
    course: String,
    pub(crate) revision: String,
    pending: bool,
}

pub(crate) const UNAVAILABLE: &str =
    "Local study memory unavailable or full. Document delivery is independent of memory.";

impl Memory {
    pub(crate) fn new(service: Service, id: &str, base: &str, secret: &str) -> Option<Self> {
        #[cfg(test)]
        let dir = crate::config::tests::override_config_path()?.with_extension("knowledge");
        #[cfg(not(test))]
        let dir = crate::paths::layout().index_dir().join("knowledge");
        let key =
            Sha256::digest(serde_json::to_vec(&("study-v1", service, id, base, secret)).ok()?);
        let key: String = key.iter().map(|b| format!("{b:02x}")).collect();
        Some(Self(dir.join(format!("{key}.sqlite3"))))
    }

    pub(crate) fn scoped(settings: &Settings, service: Service) -> Option<Self> {
        let connection = service.connection(settings)?;
        let (base, secret) = connection.credentials();
        let id = settings
            .account_scope
            .as_ref()
            .map_or(service.id(), |(_, id)| id.as_str());
        Self::new(service, id, base, secret)
    }

    fn open(&self) -> Result<Connection> {
        let dir = self.0.parent().unwrap();
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
            builder.mode(0o700);
            options.mode(0o600);
        }
        builder
            .create(dir)
            .map_err(|_| rusqlite::Error::InvalidPath(dir.into()))?;
        options
            .open(&self.0)
            .map_err(|_| rusqlite::Error::InvalidPath(self.0.clone()))?;
        let db = Connection::open(&self.0)?;
        db.busy_timeout(Duration::from_millis(1500))?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON;
            PRAGMA temp_store=MEMORY; PRAGMA max_page_count=32768;",
        )?;
        if db.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))? == 0 {
            db.execute_batch(include_str!("knowledge/schema.sql"))?;
        }
        Ok(db)
    }

    pub(crate) fn source(
        &self,
        service: Service,
        base: &str,
        secret: &str,
        args: &Value,
    ) -> Option<Source> {
        let mut course = course_id(&args["courseid"])
            .or_else(|| course_id(&args["course_id"]))
            .unwrap_or_default();
        let mut selector = match service {
            Service::Moodle => moodle_selector(base, args["fileurl"].as_str()?)?,
            Service::Canvas => json!({
                "course_id": course,
                "file_id": crate::arguments::json_positive_i64(&args["fileid"])?.to_string()
            }),
            Service::Brightspace => json!({"course_id":course,"topic_id":crate::arguments::json_positive_i64(&args["topicid"])?.to_string()}),
            Service::EcoleDirecte | Service::Pronote => return None,
            Service::Omnivox => {
                let kind = args["kind"].as_str().unwrap_or("document");
                if !matches!(kind, "document" | "assignment_instruction" | "corrected") {
                    return None;
                }
                let mut selector = json!({"course_id":course,"kind":kind,"file_id":args["file_id"]});
                for key in ["assignment_id", "term"] {
                    if let Some(value) = args.get(key) {
                        selector[key] = value.clone();
                    }
                }
                selector
            }
        }
        .to_string();
        if selector.len() > 4096 || selector.contains(secret) || course.contains(secret) {
            return None;
        }
        let db = self.open().ok()?;
        let mut record = db
            .query_row(
                "SELECT id,course FROM docs WHERE selector=?1",
                [&selector],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
            .ok()?;
        // Older Canvas memories were keyed by file_id alone. Keep reusing the
        // existing document instead of orphaning its notes after course binding.
        if record.is_none() && matches!(service, Service::Canvas) {
            let legacy = json!({
                "file_id": crate::arguments::json_positive_i64(&args["fileid"])?.to_string()
            })
            .to_string();
            if legacy != selector {
                record = db
                    .query_row(
                        "SELECT id,course FROM docs WHERE selector=?1",
                        [&legacy],
                        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                    )
                    .optional()
                    .ok()?;
                if record.is_some() {
                    selector = legacy;
                }
            }
        }
        let pending = record.is_none();
        let revision = if let Some((id, known)) = record {
            if !known.is_empty() {
                course = known;
            }
            id
        } else {
            crate::config::random_hex(16)
        };
        Some(Source {
            memory: self.clone(),
            selector,
            course,
            revision,
            pending,
        })
    }

    pub(crate) fn clear(&self) -> Result<()> {
        if self.0.exists() {
            self.open()?.execute_batch(
                "BEGIN IMMEDIATE; DELETE FROM docs; DELETE FROM courses;
                INSERT INTO search(search) VALUES ('rebuild'); COMMIT; VACUUM;",
            )?;
        }
        Ok(())
    }
}

fn course_id(value: &Value) -> Option<String> {
    match value {
        Value::String(s)
            if !s.trim().is_empty() && s.len() <= 200 && !s.contains(char::is_control) =>
        {
            Some(s.trim().into())
        }
        Value::Number(n) if n.as_u64()? > 0 => Some(n.to_string()),
        _ => None,
    }
}

fn moodle_selector(base: &str, raw: &str) -> Option<Value> {
    // Canonical pluginfile path only. Never store tokenpluginfile keys or raw queries.
    let mut url = url::Url::parse(&crate::moodle::file_download_url(base, "", raw).ok()?).ok()?;
    url.set_query(None);
    if url.path().ends_with("pluginfile.php") || url.path().len() > 3000 {
        return None;
    }
    Some(json!({"fileurl":url.as_str()}))
}

impl Source {
    // Compare the version seen before downloading inside the transaction. A late
    // response or an old document_id must never resurrect superseded notes.
    pub(crate) fn bind(&mut self, digest: &[u8; 32], filename: &str) -> Result<()> {
        let mut db = self.memory.open()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current: Option<String> = tx
            .query_row(
                "SELECT id FROM docs WHERE selector=?1",
                [&self.selector],
                |r| r.get(0),
            )
            .optional()?;
        if current.as_ref() != (!self.pending).then_some(&self.revision) {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        tx.execute(
            "INSERT OR IGNORE INTO docs(selector,course,filename,id) VALUES (?1,?2,?3,?4)",
            params![self.selector, self.course, filename, self.revision],
        )?;
        tx.execute("DELETE FROM entries WHERE doc IN (SELECT id FROM docs WHERE selector=?1 AND digest<>?2)",params![self.selector,digest])?;
        tx.execute("DELETE FROM delivered WHERE doc IN (SELECT id FROM docs WHERE selector=?1 AND digest<>?2)",params![self.selector,digest])?;
        tx.execute("UPDATE docs SET id=lower(hex(randomblob(16))),total=0,indexed=0 WHERE selector=?1 AND digest<>?2", params![self.selector,digest])?;
        tx.execute("UPDATE docs SET digest=?2,filename=?3,course=coalesce(nullif(course,''),?4) WHERE selector=?1",
            params![self.selector,digest,filename,self.course])?;
        let revision = tx.query_row(
            "SELECT id FROM docs WHERE selector=?1",
            [&self.selector],
            |r| r.get(0),
        )?;
        tx.commit()?;
        self.revision = revision;
        self.pending = false;
        Ok(())
    }

    pub(crate) fn study(
        &self,
        total: u32,
        pages: Option<&[String]>,
        from: u32,
        to: u32,
        secret: &str,
    ) -> Result<Value> {
        let mut db = self.memory.open()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = &self.revision;
        let (course, indexed_raw): (String, i64) =
            tx.query_row("SELECT course,indexed FROM docs WHERE id=?1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?;
        let mut indexed = usize::try_from(indexed_raw)
            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(1, indexed_raw))?;
        if indexed == 0 {
            if let Some(pages) = pages {
                let mut insert =
                    tx.prepare("INSERT INTO entries(doc,page,body) VALUES (?1,?2,?3)")?;
                for (i, text) in pages.iter().take(10_000).enumerate() {
                    if !text.trim().is_empty() {
                        insert.execute(params![
                            id,
                            (i + 1) as i64,
                            crate::redact::scrub_secret(text.clone(), secret)
                        ])?;
                        indexed += 1;
                    }
                }
            }
        }
        tx.execute(
            "UPDATE docs SET total=?2,indexed=?3 WHERE id=?1",
            params![id, total, indexed as i64],
        )?;
        for page in from..=to {
            tx.execute(
                "INSERT OR IGNORE INTO delivered(doc,page) VALUES (?1,?2)",
                params![id, page],
            )?;
        }
        tx.commit()?;
        Ok(
            json!({"sourceId":id,"courseId":course,"indexedTextPages":indexed,"totalPages":total,
            "note":"Only the returned window was delivered. Save course-specific methods or diagrams with student_learn using source_id and a delivered page. Indexing does not imply comprehension."}),
        )
    }
}
