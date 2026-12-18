//! Learn Moodle's course → section → document edges from successful lists only.
use super::*;

impl Memory {
    pub(crate) fn courses(&self, courses: &[Value], secret: &str) -> Result<()> {
        let mut db = self.open()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        for item in courses {
            if let (Some(id), Some(title)) = (course_id(&item["id"]), item["fullname"].as_str()) {
                tx.execute("INSERT INTO courses VALUES (?1,?2) ON CONFLICT(course) DO UPDATE SET title=excluded.title WHERE title<>excluded.title",
                    params![id,clean(title,secret)])?;
            }
        }
        tx.commit()
    }

    pub(crate) fn snapshot(
        &self,
        base: &str,
        secret: &str,
        course: i64,
        sections: &Value,
    ) -> Result<()> {
        let mut db = self.open()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch("CREATE TEMP TABLE incoming(selector TEXT PRIMARY KEY, filename TEXT, section TEXT, module TEXT, stamp TEXT)")?;
        collect(&tx, base, secret, sections)?;
        // Cascades invalidate text, delivery history and skills together.
        tx.execute(
            "DELETE FROM docs WHERE course=?1 AND stamp IS NOT NULL AND NOT EXISTS
            (SELECT 1 FROM incoming i WHERE i.selector=docs.selector AND i.stamp=docs.stamp)",
            [course],
        )?;
        tx.execute(
            "INSERT INTO docs(selector,course,filename,section,module,stamp)
            SELECT selector,?1,filename,section,module,stamp FROM incoming WHERE true
            ON CONFLICT(selector) DO UPDATE SET course=?1,section=excluded.section,
            module=excluded.module,stamp=excluded.stamp,filename=excluded.filename",
            [course],
        )?;
        tx.commit()
    }
}

fn clean(text: &str, secret: &str) -> String {
    crate::redact::scrub_secret(text.to_owned(), secret)
        .chars()
        .take(320)
        .collect()
}

fn collect(db: &Connection, base: &str, secret: &str, sections: &Value) -> Result<()> {
    let mut insert = db.prepare_cached("INSERT OR IGNORE INTO incoming VALUES (?1,?2,?3,?4,?5)")?;
    for section in sections
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["uservisible"] != false)
    {
        for module in section["modules"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|m| m["uservisible"] != false)
        {
            for file in module["contents"].as_array().into_iter().flatten() {
                let Some(selector) = file["fileurl"]
                    .as_str()
                    .and_then(|url| moodle_selector(base, url))
                else {
                    continue;
                };
                let selector = selector.to_string();
                if selector.contains(secret) {
                    continue;
                }
                let stamp = json!([file["timemodified"].as_i64(), file["filesize"].as_u64()]);
                insert.execute(params![
                    selector,
                    clean(file["filename"].as_str().unwrap_or(""), secret),
                    clean(section["name"].as_str().unwrap_or(""), secret),
                    clean(module["name"].as_str().unwrap_or(""), secret),
                    stamp.to_string()
                ])?;
            }
            if module["subsections"].is_array() {
                collect(db, base, secret, &module["subsections"])?;
            }
        }
    }
    Ok(())
}
