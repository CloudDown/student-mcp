//! Assignment and quiz state, including bounded submission status lookups.
use super::{courseids_payload, plain_text, truncate, unix_now, MoodleClient};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const STATUS_TTL: Duration = Duration::from_secs(3 * 60);
const STATUS_BUDGET: Duration = Duration::from_secs(10);
const STATUS_CACHE_MAX: usize = 128;
const STATUS_WINDOW_DAYS: i64 = 14;

struct StatusEntry {
    key: [u8; 32],
    snapshot: Value,
    expires: Instant,
}

static STATUS_CACHE: Mutex<Vec<StatusEntry>> = Mutex::new(Vec::new());

impl MoodleClient {
    pub fn assignments(
        &self,
        courseids: Option<&[i64]>,
        full_status: bool,
    ) -> Result<Value, String> {
        let raw = self.call("mod_assign_get_assignments", &courseids_payload(courseids))?;
        let courses = raw["courses"]
            .as_array()
            .ok_or("Moodle did not return an assignment course list.")?;
        let now = unix_now();
        let mut assignments = Vec::new();
        for course in courses {
            let items = course["assignments"]
                .as_array()
                .ok_or("Moodle did not return an assignment list for a course.")?;
            for item in items {
                let opens = item["allowsubmissionsfromdate"].as_i64().unwrap_or(0);
                let closes = item["cutoffdate"].as_i64().unwrap_or(0);
                let status = if opens > now {
                    "not-open"
                } else if closes > 0 && closes <= now {
                    "closed"
                } else if item.get("allowsubmissionsfromdate").is_some() {
                    "open"
                } else {
                    "unknown"
                };
                assignments.push(json!({"id":item["id"], "cmid":item["cmid"],
                    "title":plain_text(item["name"].as_str().unwrap_or("")),
                    "courseid":course["id"], "course":plain_text(course["fullname"].as_str().unwrap_or("")),
                    "dueDate":item["duedate"].as_i64().filter(|date| *date > 0),
                    "status":status, "submissionStatus":Value::Null,
                    "cutoffDate":(closes > 0).then_some(closes)}));
            }
        }
        // Default mode asks Moodle only for the statuses that can change an answer:
        // open assignments and those due in the next 14 days. Cached for 3 minutes.
        let started = Instant::now();
        let mut missing = Vec::new();
        let mut queried = 0usize;
        let mut cached = 0usize;
        let mut errors = Vec::new();
        for assignment in &mut assignments {
            let Some(assignid) = assignment["id"].as_i64() else {
                continue;
            };
            if !full_status && !assignment_needs_status(assignment, now) {
                assignment["submissionStatusSkipped"] = json!(true);
                assignment["submissionStatusReason"] = json!(
                    "Outside the default status window: not open and not due within 14 days. Pass full_status=true or call moodle_assignment_status with this id."
                );
                missing.push(
                    json!({"assignid": assignid, "reason": "outside-default-window",
                    "how": "full_status=true or moodle_assignment_status with assignid"}),
                );
                continue;
            }
            if started.elapsed() >= STATUS_BUDGET {
                assignment["submissionStatusSkipped"] = json!(true);
                assignment["submissionStatusReason"] = json!(
                    "Moodle did not answer within the 10-second status budget. Call moodle_assignment_status with this id for the missing status."
                );
                missing.push(json!({"assignid": assignid, "reason": "time-budget",
                    "how": "moodle_assignment_status with assignid"}));
                continue;
            }
            queried += 1;
            match self.cached_submission_snapshot(assignid) {
                Ok((snapshot, from_cache)) => {
                    if from_cache {
                        cached += 1;
                    }
                    assignment["submissionStatus"] = snapshot["submissionStatus"].clone();
                    assignment["submittedAt"] = snapshot["timeSubmitted"].clone();
                    assignment["canSubmit"] = snapshot["canSubmit"].clone();
                }
                Err(error) => {
                    assignment["submissionStatusError"] = json!(error);
                    assignment["submissionStatusReason"] =
                        json!("Moodle did not return this status. Retry or call moodle_assignment_status with this id.");
                    errors.push(assignid);
                    missing.push(json!({"assignid": assignid, "reason": "error",
                        "how": "moodle_assignment_status with assignid"}));
                }
            }
        }
        let warnings = raw["warnings"].as_array().cloned().unwrap_or_default();
        Ok(json!({"count":assignments.len(),"assignments":assignments,
            "fullStatus": full_status,
            "statusesQueried": queried,
            "statusesFromCache": cached,
            "statusesMissing": missing,
            "statusComplete": missing.is_empty(),
            "partial":!warnings.is_empty() || !errors.is_empty(),
            "warnings":warnings,
            "submissionStatusErrors":errors,
            "note":"status is the scheduled window from Moodle dates. By default, submissionStatus is fetched only for open assignments and those due within 14 days, with a 3-minute cache and a 10-second budget. statusesMissing lists what was not fetched and how to obtain it (full_status=true or moodle_assignment_status). Use moodle_assignment_status with id as assignid for grading details. Full instructions: moodle_course_content detail=full with cmid as moduleid."}))
    }

    fn cached_submission_snapshot(&self, assignid: i64) -> Result<(Value, bool), String> {
        let key: [u8; 32] =
            Sha256::digest(format!("{}\0{}\0{assignid}", self.base_url, self.token).as_bytes())
                .into();
        if let Ok(mut cache) = STATUS_CACHE.lock() {
            let now = Instant::now();
            cache.retain(|entry| entry.expires > now);
            if let Some(entry) = cache.iter().find(|entry| entry.key == key) {
                return Ok((entry.snapshot.clone(), true));
            }
        }
        let raw = self.call(
            "mod_assign_get_submission_status",
            &json!({ "assignid": assignid }),
        )?;
        let snapshot = submission_snapshot(&raw);
        if let Ok(mut cache) = STATUS_CACHE.lock() {
            let now = Instant::now();
            cache.retain(|entry| entry.expires > now);
            if cache.len() >= STATUS_CACHE_MAX {
                cache.remove(0);
            }
            cache.push(StatusEntry {
                key,
                snapshot: snapshot.clone(),
                expires: now + STATUS_TTL,
            });
        }
        Ok((snapshot, false))
    }

    /// Resolve an assignment id, accepting a course module id (cmid) when Moodle
    /// rejects the value as an assignment instance id.
    fn resolve_assignment(&self, id: i64, cmid: Option<i64>) -> Result<(i64, Value), String> {
        if let Some(cmid) = cmid {
            let assignid = self.assignid_from_cmid(cmid)?;
            let raw = self.call(
                "mod_assign_get_submission_status",
                &json!({ "assignid": assignid }),
            )?;
            return Ok((assignid, raw));
        }
        match self.call(
            "mod_assign_get_submission_status",
            &json!({ "assignid": id }),
        ) {
            Ok(raw) => Ok((id, raw)),
            Err(error) if looks_like_invalid_id(&error) => {
                let assignid = self.assignid_from_cmid(id)?;
                let raw = self.call(
                    "mod_assign_get_submission_status",
                    &json!({ "assignid": assignid }),
                )?;
                Ok((assignid, raw))
            }
            Err(error) => Err(error),
        }
    }

    fn assignid_from_cmid(&self, cmid: i64) -> Result<i64, String> {
        let raw = self
            .call("core_course_get_course_module", &json!({ "cmid": cmid }))
            .map_err(|_| {
                format!(
                    "No assignment matches {cmid}. moodle_assignment_status expects the assignment instance id (the id returned by moodle_assignments), not a course module id (cmid). Pass that id as assignid, or pass cmid={cmid}."
                )
            })?;
        let module = raw.get("cm").unwrap_or(&Value::Null);
        let modname = module["modname"].as_str().unwrap_or("");
        if modname != "assign" {
            return Err(format!(
                "Course module {cmid} is '{modname}', not an assignment. Use the tool for that activity, or pass the assignment instance id from moodle_assignments."
            ));
        }
        module["instance"].as_i64().filter(|id| *id > 0).ok_or_else(|| {
            format!("Course module {cmid} has no assignment instance id; Moodle did not return a usable assignment.")
        })
    }

    pub fn assignment_status(&self, id: i64, cmid: Option<i64>) -> Result<Value, String> {
        let (assignid, raw) = self.resolve_assignment(id, cmid)?;
        let snapshot = submission_snapshot(&raw);
        let feedback = raw.get("feedback").cloned().unwrap_or(Value::Null);
        let submission = raw
            .get("lastattempt")
            .and_then(|last| last.get("submission"))
            .cloned()
            .unwrap_or(Value::Null);
        Ok(json!({
            "assignid": assignid,
            "requestedId": id,
            "status": snapshot["status"],
            "submissionStatus": snapshot["submissionStatus"],
            "timeSubmitted": snapshot["timeSubmitted"],
            "timeModified": snapshot["timeModified"],
            "submissionsEnabled": snapshot["submissionsEnabled"],
            "locked": snapshot["locked"],
            "canEdit": snapshot["canEdit"],
            "canSubmit": snapshot["canSubmit"],
            "canSubmitReason": snapshot["canSubmitReason"],
            "gradingStatus": snapshot["gradingStatus"],
            "attemptNumber": submission.get("attemptnumber"),
            "grade": feedback.get("grade").and_then(|grade| grade.get("grade")),
            "gradeDate": feedback.get("gradeddate"),
            "feedbackText": truncate(
                &plain_text(
                    feedback
                        .get("plugins")
                        .and_then(Value::as_array)
                        .and_then(|plugins| {
                            plugins.iter().find_map(|plugin| {
                                plugin
                                    .get("editorfields")
                                    .and_then(Value::as_array)
                                    .and_then(|fields| {
                                        fields.first()
                                            .and_then(|field| field.get("text"))
                                            .and_then(Value::as_str)
                                    })
                            })
                        })
                        .unwrap_or(""),
                ),
                2_000,
            ),
            "files": submission
                .get("plugins")
                .and_then(Value::as_array)
                .map(|plugins| {
                    plugins
                        .iter()
                        .flat_map(|plugin| {
                            plugin
                                .get("fileareas")
                                .and_then(Value::as_array)
                                .into_iter()
                                .flatten()
                                .flat_map(|area| {
                                    area.get("files")
                                        .and_then(Value::as_array)
                                        .cloned()
                                        .unwrap_or_default()
                                })
                                .map(|file| {
                                    json!({
                                        "filename": file.get("filename"),
                                        "filesize": file.get("filesize"),
                                        "fileurl": file.get("fileurl"),
                                        "mimetype": file.get("mimetype"),
                                    })
                                })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default(),
        }))
    }

    pub fn quiz_status(&self, quizid: i64) -> Result<Value, String> {
        let attempts = self.call(
            "mod_quiz_get_user_attempts",
            &json!({ "quizid": quizid, "status": "all" }),
        )?;
        let best = self.call("mod_quiz_get_user_best_grade", &json!({ "quizid": quizid }))?;
        let access = self.call(
            "mod_quiz_get_quiz_access_information",
            &json!({ "quizid": quizid }),
        );
        let attempt_list = attempts
            .get("attempts")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|attempt| {
                json!({
                    "id": attempt.get("id"),
                    "attempt": attempt.get("attempt"),
                    "state": attempt.get("state"),
                    "timestart": attempt.get("timestart"),
                    "timefinish": attempt.get("timefinish"),
                    "sumgrades": attempt.get("sumgrades"),
                })
            })
            .collect::<Vec<_>>();
        Ok(json!({
            "quizid": quizid,
            "hasGrade": best.get("hasgrade"),
            "bestGrade": best.get("grade"),
            "attempts": attempt_list,
            "access": access.ok().map(|value| json!({
                "canAttempt": value.get("canattempt"),
                "canPreview": value.get("canpreview"),
                "canReviewMyAttempts": value.get("canreviewmyattempts"),
                "preventReasons": value.get("accessrules"),
            })),
        }))
    }
}

fn looks_like_invalid_id(error: &str) -> bool {
    let error = error.to_ascii_lowercase();
    [
        "invalidrecord",
        "invalidmodule",
        "invalidid",
        "not found",
        "unknown",
    ]
    .iter()
    .any(|needle| error.contains(needle))
}

fn assignment_needs_status(assignment: &Value, now: i64) -> bool {
    if assignment["status"] == "open" {
        return true;
    }
    assignment["dueDate"]
        .as_i64()
        .is_some_and(|due| due > now && due <= now + STATUS_WINDOW_DAYS * 86_400)
}

fn submission_snapshot(raw: &Value) -> Value {
    let last = raw.get("lastattempt").unwrap_or(&Value::Null);
    let submission = last.get("submission").unwrap_or(&Value::Null);
    let submission_status = submission.get("status").and_then(Value::as_str);
    let enabled = last.get("submissionsenabled").and_then(Value::as_bool);
    let locked = last.get("locked").and_then(Value::as_bool);
    let can_submit = last.get("cansubmit").and_then(Value::as_bool);
    let status = if submission_status == Some("submitted") {
        "submitted"
    } else if enabled == Some(false) {
        "submissions-disabled"
    } else if locked == Some(true) && can_submit != Some(true) {
        "closed"
    } else if can_submit == Some(true) {
        "open"
    } else if can_submit == Some(false) {
        "unavailable"
    } else {
        "unknown"
    };
    let reason = if can_submit == Some(true) {
        "Moodle currently allows submission."
    } else if enabled == Some(false) {
        "Moodle reports that submissions are disabled for this assignment."
    } else if locked == Some(true) {
        "Moodle reports that submissions are locked (deadline, cutoff or teacher action)."
    } else if submission_status == Some("submitted") {
        "Moodle reports that this attempt is already submitted; it may not allow another submission."
    } else if can_submit == Some(false) {
        "Moodle reports that submission is not currently allowed; this response does not include the assignment dates, so the exact window is unknown."
    } else {
        "Moodle did not report whether submission is allowed."
    };
    let submitted_at = if submission_status == Some("submitted") {
        submission
            .get("timemodified")
            .cloned()
            .unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    json!({
        "status": status,
        "submissionStatus": submission_status,
        "timeSubmitted": submitted_at,
        "timeModified": submission.get("timemodified"),
        "submissionsEnabled": enabled,
        "locked": locked,
        "canEdit": last.get("canedit"),
        "canSubmit": can_submit,
        "canSubmitReason": reason,
        "gradingStatus": last.get("gradingstatus"),
    })
}
