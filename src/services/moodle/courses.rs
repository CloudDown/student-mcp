//! Course navigation, groups, indexed content and updates.
use super::{plain_text, research, truncate, unix_now, MoodleClient};
use serde_json::{json, Value};

impl MoodleClient {
    /// Enrolled courses as a compact list agents can scan. Hidden/past courses stay out unless requested.
    pub fn my_courses(&self, include_hidden: bool) -> Result<Value, String> {
        let (courses, index) = self.indexed("courses", || {
            self.call(
                "core_enrol_get_users_courses",
                &json!({ "userid": self.userid()? }),
            )
        })?;
        let now = unix_now();
        let mut items = Vec::new();
        for course in courses.as_array().cloned().unwrap_or_default() {
            let visible = course
                .get("visible")
                .and_then(|value| value.as_bool().or_else(|| value.as_i64().map(|n| n != 0)))
                .unwrap_or(true);
            if !include_hidden && !visible {
                continue;
            }
            let enddate = course.get("enddate").and_then(Value::as_i64).unwrap_or(0);
            let past = enddate > 0 && enddate + 30 * 86_400 < now;
            if !include_hidden && past {
                continue;
            }
            items.push(json!({
                "id": course.get("id"),
                "shortname": course.get("shortname"),
                "fullname": course.get("fullname").or_else(|| course.get("displayname")),
                "visible": visible,
                "startdate": course.get("startdate"),
                "enddate": course.get("enddate"),
                "lastaccess": course.get("lastaccess"),
                "isfavourite": course.get("isfavourite"),
                "progress": course.get("progress"),
            }));
        }
        items.sort_by(|left, right| {
            let left_fav = left
                .get("isfavourite")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let right_fav = right
                .get("isfavourite")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            right_fav
                .cmp(&left_fav)
                .then_with(|| {
                    let left_access = left.get("lastaccess").and_then(Value::as_i64).unwrap_or(0);
                    let right_access = right.get("lastaccess").and_then(Value::as_i64).unwrap_or(0);
                    right_access.cmp(&left_access)
                })
                .then_with(|| {
                    let left_name = left.get("shortname").and_then(Value::as_str).unwrap_or("");
                    let right_name = right.get("shortname").and_then(Value::as_str).unwrap_or("");
                    left_name.cmp(right_name)
                })
        });
        if index["status"] == "fresh" {
            if let Some(memory) = &self.memory {
                let _ = memory.courses(&items, &self.token);
            }
        }
        Ok(json!({
            "count": items.len(),
            "includeHidden": include_hidden,
            "courses": items
            ,"index": index
        }))
    }

    /// Search enrolled courses first (so TD5 matches "TD Chapitre 5"), then Moodle's global search.
    pub fn search(&self, query: &str, page: i64, courseid: Option<i64>) -> Result<Value, String> {
        self.search_page(query, page, courseid, 0, false)
    }

    pub(crate) fn search_page(
        &self,
        query: &str,
        page: i64,
        courseid: Option<i64>,
        offset: usize,
        global: bool,
    ) -> Result<Value, String> {
        research::run(self, query, page, courseid, offset, global)
    }

    /// The student's own groups, plus the course group names used to label sections.
    /// Group APIs are optional: an unavailable call is reported, never hidden.
    pub fn course_groups(&self, courseid: i64) -> Value {
        let mut errors = Vec::new();
        let mut index = Vec::new();
        let mut read = |function: &str, key: &str| -> Vec<Value> {
            let fetched = self.indexed(&format!("groups:{key}:{courseid}"), || {
                let raw = self.call(function, &json!({ "courseid": courseid }))?;
                raw["groups"]
                    .as_array()
                    .cloned()
                    .map(Value::Array)
                    .ok_or("Moodle did not return a group list.".to_string())
            });
            match fetched {
                Ok((Value::Array(list), meta)) => {
                    index.push(json!({"source": key, "index": meta}));
                    list
                }
                Ok(_) => {
                    errors.push(
                        json!({"source": function, "error": "Moodle did not return a group list."}),
                    );
                    Vec::new()
                }
                Err(error) => {
                    errors.push(json!({"source": function, "error": error}));
                    Vec::new()
                }
            }
        };
        let mine = read("core_group_get_course_user_groups", "user");
        let all = read("core_group_get_course_groups", "course");
        let simple = |groups: &[Value]| {
            groups
                .iter()
                .filter_map(|group| {
                    Some(json!({"id": group["id"].as_i64()?, "name": plain_text(group["name"].as_str()?)}))
                })
                .collect::<Vec<_>>()
        };
        json!({
            "available": errors.len() < 2,
            "userGroups": simple(&mine),
            "courseGroups": simple(&all),
            "partial": !errors.is_empty(),
            "errors": errors,
            "index": index,
            "note": if errors.is_empty() { "Group names label sections; they are not proof that an activity is restricted to that group." }
                else { "Moodle did not expose all group data. Sections may not be marked; do not infer a group from the absence of a label." },
        })
    }

    /// Compact, paginated section tree with the student's group and direct section links.
    pub fn course_content(
        &self,
        courseid: i64,
        query: Option<&str>,
        group_only: bool,
        page: usize,
        sectionid: Option<i64>,
    ) -> Result<Value, String> {
        let (raw, index) = self.content_snapshot(courseid)?;
        let groups = self.course_groups(courseid);
        let mut result = research::overview(
            courseid,
            &raw,
            query,
            &groups,
            group_only,
            page,
            &self.base_url,
            sectionid,
        )?;
        result["index"] = index;
        Ok(result)
    }

    pub(crate) fn course_detail(
        &self,
        courseid: i64,
        moduleid: Option<i64>,
        sectionid: Option<i64>,
        page: usize,
    ) -> Result<Value, String> {
        let (raw, index) = self.content_snapshot(courseid)?;
        let groups = self.course_groups(courseid);
        let mut result = research::detail(
            courseid,
            &raw,
            moduleid,
            sectionid,
            page,
            &groups,
            &self.base_url,
        )?;
        result["index"] = index;
        Ok(result)
    }

    /// Detail full text for the activities/sections matched by a query, in one call.
    pub(crate) fn course_detail_matching(
        &self,
        courseid: i64,
        query: &str,
        page: usize,
    ) -> Result<Value, String> {
        let (raw, index) = self.content_snapshot(courseid)?;
        let groups = self.course_groups(courseid);
        let courses = self.my_courses(false)?;
        let course = courses["courses"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|course| course["id"].as_i64() == Some(courseid))
            .cloned()
            .unwrap_or_else(|| json!({"id": courseid, "fullname": "", "shortname": ""}));
        let hits = research::search(&course, &raw, query);
        let module_ids = hits
            .iter()
            .filter_map(|hit| hit["moduleid"].as_i64())
            .collect::<Vec<_>>();
        let section_ids = hits
            .iter()
            .filter(|hit| hit["area"] == "section")
            .filter_map(|hit| hit["sectionid"].as_i64())
            .collect::<Vec<_>>();
        let mut result = research::detail_matches(
            courseid,
            &raw,
            &module_ids,
            &section_ids,
            page,
            &groups,
            &self.base_url,
        )?;
        result["query"] = json!(query);
        result["matchCount"] = json!(hits.len());
        result["index"] = index;
        Ok(result)
    }

    pub fn course_updates(&self, courseid: i64, since: i64) -> Result<Value, String> {
        if since < 0 || since > unix_now() {
            return Err("since must be a past Unix timestamp in seconds.".into());
        }
        let raw = self.call(
            "core_course_get_updates_since",
            &json!({"courseid": courseid, "since": since}),
        )?;
        let (content, _) = self.content_snapshot(courseid)?;
        let modules: Vec<&Value> = content
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|s| s["modules"].as_array().into_iter().flatten())
            .collect();
        let updates: Vec<Value> = raw["instances"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|instance| {
                instance["updates"]
                    .as_array()
                    .is_some_and(|u| !u.is_empty())
            })
            .map(|instance| {
                let id = instance["id"].as_i64();
                let module = modules.iter().find(|m| m["id"].as_i64() == id);
                json!({"cmid": id, "name": module.map(|m| &m["name"]),
                "modname": module.map(|m| &m["modname"]), "url": module.map(|m| &m["url"]),
                "updates": instance.get("updates")})
            })
            .collect();
        Ok(
            json!({"courseid": courseid, "since": since, "count": updates.len(), "updates": updates,
            "warnings": raw.get("warnings"),
            "note": "Changes reported by Moodle's activity update API, not a full audit log. Some plugins or deleted activities may not be reported."}),
        )
    }

    pub fn completion(&self, courseid: i64) -> Result<Value, String> {
        let userid = self.userid()?;
        let activities = self.call(
            "core_completion_get_activities_completion_status",
            &json!({ "courseid": courseid, "userid": userid }),
        )?;
        let course = self.call(
            "core_completion_get_course_completion_status",
            &json!({ "courseid": courseid, "userid": userid }),
        );
        let statuses = activities
            .get("statuses")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|status| {
                json!({
                    "cmid": status.get("cmid"),
                    "modname": status.get("modname"),
                    "instance": status.get("instance"),
                    "state": status.get("state"),
                    "timecompleted": status.get("timecompleted"),
                    "hascompletion": status.get("hascompletion"),
                    "isoverallcomplete": status.get("isoverallcomplete"),
                })
            })
            .collect::<Vec<_>>();
        Ok(json!({
            "courseid": courseid,
            "activities": statuses,
            "courseCompletion": course.ok(),
        }))
    }

    /// Pages, files, URLs, folders and books listed for a course (without full section tree).
    pub fn resources(&self, courseid: i64) -> Result<Value, String> {
        let ids = json!({ "courseids": [courseid] });
        let pages = self.call("mod_page_get_pages_by_courses", &ids)?;
        let files = self.call("mod_resource_get_resources_by_courses", &ids)?;
        let urls = self.call("mod_url_get_urls_by_courses", &ids)?;
        let folders = self.call("mod_folder_get_folders_by_courses", &ids)?;
        let books = self.call("mod_book_get_books_by_courses", &ids)?;

        let map_named = |raw: &Value, key: &str, kind: &str| {
            raw.get(key)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|item| {
                    json!({
                        "kind": kind,
                        "id": item.get("id"),
                        "cmid": item.get("coursemodule"),
                        "name": item.get("name"),
                        "intro": truncate(
                            &plain_text(item.get("intro").and_then(Value::as_str).unwrap_or("")),
                            300,
                        ),
                        "content": item.get("content").map(|value| {
                            json!(truncate(&plain_text(value.as_str().unwrap_or("")), 2_000))
                        }),
                        "externalurl": item.get("externalurl"),
                        "contentfiles": item.get("contentfiles"),
                    })
                })
                .collect::<Vec<_>>()
        };

        let mut items = Vec::new();
        items.extend(map_named(&pages, "pages", "page"));
        items.extend(map_named(&files, "resources", "file"));
        items.extend(map_named(&urls, "urls", "url"));
        items.extend(map_named(&folders, "folders", "folder"));
        items.extend(map_named(&books, "books", "book"));
        // Map each activity to the section that actually contains it, including
        // activities placed inside a mod_subsection. Best effort: the resource
        // list stays usable when course contents are unavailable.
        let section_index = match self.content_snapshot(courseid) {
            Ok((contents, _)) => {
                let mut map = std::collections::HashMap::new();
                index_sections(&contents, &mut map);
                Some(map)
            }
            Err(_) => None,
        };
        for item in &mut items {
            if let Some((sectionid, section)) = item["cmid"]
                .as_i64()
                .and_then(|id| section_index.as_ref().and_then(|map| map.get(&id)))
            {
                item["sectionid"] = json!(sectionid);
                item["section"] = json!(section);
            }
        }
        items.sort_by(|left, right| {
            let left_name = left.get("name").and_then(Value::as_str).unwrap_or("");
            let right_name = right.get("name").and_then(Value::as_str).unwrap_or("");
            left_name.cmp(right_name)
        });
        Ok(json!({
            "courseid": courseid,
            "count": items.len(),
            "sectionDataAvailable": section_index.is_some(),
            "resources": items
        }))
    }
}

fn index_sections(sections: &Value, map: &mut std::collections::HashMap<i64, (i64, String)>) {
    for section in sections.as_array().into_iter().flatten() {
        let sectionid = section["id"].as_i64().unwrap_or(0);
        let name = section["name"].as_str().unwrap_or("").to_string();
        for module in section["modules"].as_array().into_iter().flatten() {
            if let Some(cmid) = module["id"].as_i64() {
                map.insert(cmid, (sectionid, name.clone()));
            }
            if let Some(children) = module["subsections"].as_array() {
                index_sections(&Value::Array(children.clone()), map);
            }
        }
    }
}
