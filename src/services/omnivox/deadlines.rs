//! Aggregate Léa assignments while reporting missing courses and failed sources.
use super::{omnivox_class_id, omnivox_course_rows, OmnivoxClient};
use serde_json::{json, Value};

impl OmnivoxClient {
    /// Upcoming Léa assignment due dates, sorted by time. Prefer this for due work.
    pub fn deadlines(&self, days: i64, course_ids: Option<Vec<String>>) -> Result<Value, String> {
        let days = days.clamp(1, 365);
        let now_ms = epoch_ms_now();
        let until_ms = now_ms.saturating_add(days.saturating_mul(86_400_000));
        let courses = match self.courses() {
            Ok(value) => value,
            Err(error) => {
                return Err(format!(
                    "Cannot list Omnivox courses for deadlines: {error}"
                ));
            }
        };
        // The course response already identifies the term for the entire scan.
        let term = self
            .is_college()
            .then(|| Self::current_term(&courses))
            .transpose()?;
        if term.is_some() && !courses["ListeCours"].is_array() {
            return Err(
                "Omnivox did not return a course list. Deadline coverage is unknown.".into(),
            );
        }
        let mut wanted = course_ids;
        let mut rows = omnivox_course_rows(&courses);
        if let Some(filter) = wanted.as_ref() {
            rows.retain(|row| {
                omnivox_class_id(row).is_some_and(|id| filter.iter().any(|known| known == &id))
            });
        } else {
            wanted = Some(rows.iter().filter_map(omnivox_class_id).collect());
        }
        let ids = wanted.unwrap_or_default();
        let mut errors = Vec::new();
        let mut items = Vec::new();
        let mut seen = std::collections::HashSet::new();
        if ids.len() > 40 {
            errors.push(json!({
                "source": "courses",
                "error": "More than 40 courses. Pass course_ids to limit the scan."
            }));
        }
        let mut fetched = 0usize;
        let mut failed = 0usize;
        for id in ids.into_iter().take(40) {
            let course_name = rows
                .iter()
                .find(|row| omnivox_class_id(row).as_deref() == Some(id.as_str()))
                .map(omnivox_course_name)
                .unwrap_or(Value::Null);
            fetched += 1;
            match self.assignments_for_term(Some(&id), term) {
                Ok(list) if term.is_some() && !list["ListeTravaux"].is_array() => {
                    failed += 1;
                    errors.push(
                        json!({"source":id,"error":"Omnivox did not return an assignment list."}),
                    );
                }
                Ok(list) => {
                    for work in omnivox_travaux(&list) {
                        let Some(due) = omnivox_due_ms(&work) else {
                            continue;
                        };
                        if due < now_ms || due > until_ms {
                            continue;
                        }
                        let assignment_id = work
                            .get("IDTravail")
                            .or_else(|| work.get("id"))
                            .cloned()
                            .unwrap_or(Value::Null);
                        let key = format!("{id}:{assignment_id}");
                        if !seen.insert(key) {
                            continue;
                        }
                        items.push(json!({
                            "kind": "assignment",
                            "id": assignment_id,
                            "name": work.get("Titre").or_else(|| work.get("name")).cloned().unwrap_or(Value::Null),
                            "course_id": id,
                            "course": course_name,
                            "time": due / 1000,
                            "due_ms": due,
                            "submitted": work.get("EstRemis"),
                        }));
                    }
                }
                Err(error) => {
                    failed += 1;
                    errors.push(json!({"source": id, "error": error}));
                }
            }
        }
        if items.is_empty() && failed > 0 && failed == fetched {
            return Err(format!("All deadline sources failed: {}", json!(errors)));
        }
        items.sort_by(|left, right| {
            let left_time = left.get("time").and_then(Value::as_i64).unwrap_or(0);
            let right_time = right.get("time").and_then(Value::as_i64).unwrap_or(0);
            left_time.cmp(&right_time)
        });
        Ok(json!({
            "from": now_ms / 1000,
            "until": until_ms / 1000,
            "days": days,
            "partial": !errors.is_empty(),
            "errors": errors,
            "coverage": "Léa assignments with DateHeureRemise in the window. Each course list is fetched because the summary has titles only. College-calendar holidays are omitted; use omnivox_calendar for those.",
            "count": items.len(),
            "deadlines": items
        }))
    }
}

pub(super) fn epoch_ms_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

fn omnivox_course_name(row: &Value) -> Value {
    row.get("NomCours")
        .or_else(|| row.get("Titre"))
        .or_else(|| row.get("name"))
        .cloned()
        .unwrap_or(Value::Null)
}

fn omnivox_travaux(value: &Value) -> Vec<Value> {
    value
        .get("ListeTravaux")
        .or_else(|| value.get("assignments"))
        .or_else(|| value.get("Travaux"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn omnivox_due_ms(item: &Value) -> Option<i64> {
    item.get("DateHeureRemise")
        .or_else(|| item.get("TimeStampDateHeureRemise"))
        .or_else(|| item.get("due"))
        .or_else(|| item.get("due_at"))
        .and_then(|value| {
            value
                .as_i64()
                .or_else(|| value.as_u64().map(|n| n as i64))
                .or_else(|| value.as_f64().map(|n| n as i64))
                .or_else(|| value.as_str().and_then(|s| s.parse().ok()))
        })
        .filter(|n| *n > 1_000_000_000)
        .map(|n| if n < 10_000_000_000 { n * 1000 } else { n })
}
