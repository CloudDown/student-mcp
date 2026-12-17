//! Course gradebooks, reported weights and recent assessments.
use super::{plain_text, truncate, MoodleClient};
use serde_json::{json, Value};

impl MoodleClient {
    pub fn grades_for_course(&self, courseid: i64) -> Result<Value, String> {
        // Many schools reject this call without the student's userid.
        let raw = self.call(
            "gradereport_user_get_grade_items",
            &json!({ "courseid": courseid, "userid": self.userid()? }),
        )?;
        let mut grades = compact_grade_items(&raw);
        let mut weights_source = if grades.iter().any(|grade| !grade["weight"].is_null()) {
            "grade_items"
        } else {
            "unavailable"
        };
        let mut weight_error = None;
        if weights_source == "unavailable" {
            let userid = self.userid()?;
            // Some gradebooks hide the weight column in get_grade_items. The user
            // report table can still expose Moodle's own weight cell; never derive it.
            match self.grade_table_weights(courseid, userid) {
                Ok(weights) if !weights.is_empty() => {
                    for grade in &mut grades {
                        if let Some((raw_weight, formatted)) =
                            grade["id"].as_i64().and_then(|id| weights.get(&id))
                        {
                            grade["weight"] = json!(raw_weight);
                            grade["weightFormatted"] = json!(formatted);
                            grade["weightSource"] = json!("grades_table");
                        }
                    }
                    weights_source = "grades_table";
                }
                Ok(_) => {}
                Err(error) => weight_error = Some(error),
            }
        }
        let weighted_total = grades
            .iter()
            .find(|grade| grade["type"] == "course")
            .map(|grade| {
                json!({
                    "grade": grade["grade"], "raw": grade["raw"], "max": grade["max"],
                    "percentage": grade["percentage"], "note": "Moodle's own course total, already weighted if the gradebook uses weights."
                })
            });
        let weights_available = weights_source != "unavailable";
        Ok(json!({
            "courseid": courseid,
            "count": grades.len(),
            "grades": grades,
            "weightsAvailable": weights_available,
            "weightsSource": weights_source,
            "weightError": weight_error,
            "weightedTotal": weighted_total,
            "note": if weights_available {
                "weight is Moodle's reported item weight. weightedTotal is Moodle's aggregate for this course, not a local recalculation."
            } else {
                "Moodle did not report grade-item weights for this course (the user report may hide weights, or the gradebook uses no weights). No weight or weighted total was calculated locally; only Moodle's course total is shown when available."
            }
        }))
    }

    fn grade_table_weights(
        &self,
        courseid: i64,
        userid: i64,
    ) -> Result<std::collections::HashMap<i64, (f64, String)>, String> {
        let raw = self.call(
            "gradereport_user_get_grades_table",
            &json!({"courseid": courseid, "userid": userid}),
        )?;
        let mut weights = std::collections::HashMap::new();
        for row in raw["tables"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|table| table["tabledata"].as_array().into_iter().flatten())
        {
            let Some(itemid) = row["itemname"]["id"]
                .as_str()
                .and_then(|id| id.strip_prefix("row_"))
                .and_then(|id| id.split('_').next())
                .and_then(|id| id.parse::<i64>().ok())
            else {
                continue;
            };
            let Some(formatted) = row["weight"]["content"].as_str() else {
                continue;
            };
            let cleaned = formatted
                .replace("&nbsp;", " ")
                .replace('%', "")
                .replace(',', ".");
            let Some(number) = cleaned
                .split_whitespace()
                .find(|part| part.chars().any(|ch| ch.is_ascii_digit()))
            else {
                continue;
            };
            if let Ok(value) = number.parse::<f64>() {
                // The table shows the weight as a percentage; weightraw uses 0..1.
                weights.insert(itemid, (value / 100.0, formatted.to_string()));
            }
        }
        Ok(weights)
    }

    /// Recent assessment grades, not course totals. Never invent a publication date.
    pub fn recent_grades(
        &self,
        courseids: Option<Vec<i64>>,
        limit: usize,
    ) -> Result<Value, String> {
        let courses = self.my_courses(false)?;
        let ids = match courseids {
            Some(ids) => ids,
            None => courses["courses"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| c["id"].as_i64())
                .collect(),
        };
        if ids.len() > 30 {
            return Err("Select at most 30 courseids for recent grades.".into());
        }
        let userid = self.userid()?;
        let mut grades = Vec::new();
        let mut errors = Vec::new();
        let mut undated = 0;
        for id in ids {
            let raw = match self.call(
                "gradereport_user_get_grade_items",
                &json!({"courseid": id, "userid": userid}),
            ) {
                Ok(raw) => raw,
                Err(error) => {
                    errors.push(json!({"courseid": id, "error": error}));
                    continue;
                }
            };
            if let Some(warnings) = raw
                .get("warnings")
                .and_then(Value::as_array)
                .filter(|w| !w.is_empty())
            {
                errors.push(json!({"courseid": id, "warnings": warnings}));
            }
            for mut grade in compact_grade_items(&raw) {
                if grade["type"] == "course"
                    || grade["type"] == "category"
                    || grade["raw"].is_null()
                {
                    continue;
                }
                if grade["gradedAt"].as_i64().unwrap_or(0) <= 0 {
                    undated += 1;
                    continue;
                }
                grade["courseid"] = json!(id);
                grade["course"] = courses["courses"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|c| c["id"].as_i64() == Some(id))
                    .map(|c| c["fullname"].clone())
                    .unwrap_or(Value::Null);
                grades.push(grade);
            }
        }
        grades.sort_by_key(|g| std::cmp::Reverse(g["gradedAt"].as_i64().unwrap_or(0)));
        let total = grades.len();
        grades.truncate(limit.clamp(1, 50));
        Ok(
            json!({"count": grades.len(), "total": total, "grades": grades,
            "undatedGradesOmitted": undated, "partial": !errors.is_empty(), "errors": errors,
            "note": "Sorted by Moodle's grading timestamp, not necessarily the date a grade became visible. Undated grades are omitted; use moodle_grades for them."}),
        )
    }

    pub fn grades_overview(&self) -> Result<Value, String> {
        let userid = self.userid()?;
        let raw = self.call(
            "gradereport_overview_get_course_grades",
            &json!({ "userid": userid }),
        )?;
        let courses = self.my_courses(false)?;
        let names: std::collections::HashMap<i64, String> = courses
            .get("courses")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|course| {
                let id = course.get("id").and_then(Value::as_i64)?;
                let name = course
                    .get("shortname")
                    .or_else(|| course.get("fullname"))
                    .and_then(Value::as_str)?
                    .to_string();
                Some((id, name))
            })
            .collect();
        let grades = raw
            .get("grades")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|grade| {
                let courseid = grade.get("courseid").and_then(Value::as_i64)?;
                if !names.contains_key(&courseid) {
                    return None;
                }
                let formatted = grade
                    .get("grade")
                    .and_then(Value::as_str)
                    .unwrap_or("-")
                    .trim();
                if formatted.is_empty() || formatted == "-" {
                    return None;
                }
                Some(json!({
                    "courseid": courseid,
                    "course": names.get(&courseid).cloned(),
                    "grade": formatted,
                    "rawgrade": grade.get("rawgrade"),
                }))
            })
            .collect::<Vec<_>>();
        Ok(json!({ "count": grades.len(), "grades": grades }))
    }
}

fn compact_grade_items(raw: &Value) -> Vec<Value> {
    raw.get("usergrades")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .flat_map(|row| {
            row.get("gradeitems")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        })
        .filter_map(|item| {
            if item.get("gradeishidden").and_then(Value::as_bool) == Some(true)
                || item.get("hidden").and_then(Value::as_bool) == Some(true) {
                return None;
            }
            let itemtype = item.get("itemtype").and_then(Value::as_str).unwrap_or("");
            let name = item
                .get("itemname")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            let name = if name.is_empty() {
                if itemtype == "course" {
                    "Course total"
                } else {
                    return None;
                }
            } else {
                name
            };
            Some(json!({
                "id": item.get("id"),
                "name": name,
                "module": item.get("itemmodule"),
                "type": itemtype,
                "grade": item.get("gradeformatted"),
                "raw": item.get("graderaw"),
                "max": item.get("grademax"),
                "percentage": item.get("percentageformatted"),
                "weight": item.get("weightraw").or_else(|| item.get("weight")),
                "weightFormatted": item.get("weightformatted"),
                "gradedAt": item.get("gradedategraded"),
                "feedback": truncate(&plain_text(item.get("feedback").and_then(Value::as_str).unwrap_or("")), 2000),
            }))
        })
        .collect()
}
