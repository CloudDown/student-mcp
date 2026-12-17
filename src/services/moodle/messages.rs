//! Announcements, forums, notifications and private messages.
use super::{plain_text, truncate, unix_now, MoodleClient};
use serde_json::{json, Value};

impl MoodleClient {
    /// Course announcement forums (type=news) with recent discussion posts.
    pub fn announcements(
        &self,
        courseids: Option<Vec<i64>>,
        limit: usize,
    ) -> Result<Value, String> {
        let limit = limit.clamp(1, 50);
        let ids = match courseids {
            Some(ids) if !ids.is_empty() => ids,
            _ => {
                let courses = self.my_courses(false)?;
                current_or_favourite_course_ids(&courses)
            }
        };
        if ids.is_empty() {
            return Ok(json!({ "count": 0, "announcements": [] }));
        }
        let forums = self.call(
            "mod_forum_get_forums_by_courses",
            &json!({ "courseids": ids }),
        )?;
        let mut items = Vec::new();
        for forum in forums.as_array().cloned().unwrap_or_default() {
            let forum_type = forum.get("type").and_then(Value::as_str).unwrap_or("");
            if forum_type != "news" {
                continue;
            }
            let forum_id = match forum.get("id").and_then(Value::as_i64) {
                Some(id) => id,
                None => continue,
            };
            let course_id = forum.get("course").and_then(Value::as_i64);
            let discussions = self.call(
                "mod_forum_get_forum_discussions",
                &json!({ "forumid": forum_id, "perpage": limit as i64 }),
            )?;
            for discussion in discussions
                .get("discussions")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
            {
                let message = plain_text(
                    discussion
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or(""),
                );
                let discussion_id = discussion
                    .get("discussion")
                    .and_then(Value::as_i64)
                    .or_else(|| discussion.get("id").and_then(Value::as_i64));
                items.push(json!({
                    "id": discussion.get("id"),
                    "discussionid": discussion_id,
                    "forumid": forum_id,
                    "forum": forum.get("name"),
                    "courseid": course_id,
                    "name": plain_text(discussion.get("name").and_then(Value::as_str).unwrap_or("")),
                    "author": discussion.get("userfullname"),
                    "time": discussion.get("timemodified").or_else(|| discussion.get("created")),
                    "replies": discussion.get("numreplies"),
                    "message": truncate(&message, 4_000),
                }));
            }
        }
        items.sort_by(|left, right| {
            let left_time = left.get("time").and_then(Value::as_i64).unwrap_or(0);
            let right_time = right.get("time").and_then(Value::as_i64).unwrap_or(0);
            right_time.cmp(&left_time)
        });
        if items.len() > limit {
            items.truncate(limit);
        }
        Ok(json!({
            "count": items.len(),
            "announcements": items
        }))
    }

    pub fn forums(&self, courseids: Option<Vec<i64>>) -> Result<Value, String> {
        let ids = match courseids {
            Some(ids) if !ids.is_empty() => ids,
            _ => self
                .my_courses(false)?
                .get("courses")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|course| course.get("id").and_then(Value::as_i64))
                .collect(),
        };
        if ids.is_empty() {
            return Ok(json!({ "count": 0, "forums": [] }));
        }
        let forums = self.call(
            "mod_forum_get_forums_by_courses",
            &json!({ "courseids": ids }),
        )?;
        let items = forums
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|forum| {
                json!({
                    "id": forum.get("id"),
                    "courseid": forum.get("course"),
                    "name": forum.get("name"),
                    "type": forum.get("type"),
                    "intro": truncate(
                        &plain_text(forum.get("intro").and_then(Value::as_str).unwrap_or("")),
                        400,
                    ),
                    "numdiscussions": forum.get("numdiscussions"),
                    "cmid": forum.get("cmid"),
                })
            })
            .collect::<Vec<_>>();
        Ok(json!({ "count": items.len(), "forums": items }))
    }

    pub fn forum_discussions(&self, forumid: i64, limit: usize) -> Result<Value, String> {
        let limit = limit.clamp(1, 50) as i64;
        let raw = self.call(
            "mod_forum_get_forum_discussions",
            &json!({ "forumid": forumid, "perpage": limit }),
        )?;
        let discussions = raw
            .get("discussions")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|discussion| {
                let discussion_id = discussion
                    .get("discussion")
                    .and_then(Value::as_i64)
                    .or_else(|| discussion.get("id").and_then(Value::as_i64));
                json!({
                    "id": discussion.get("id"),
                    "discussionid": discussion_id,
                    "name": plain_text(discussion.get("name").and_then(Value::as_str).unwrap_or("")),
                    "author": discussion.get("userfullname"),
                    "time": discussion.get("timemodified").or_else(|| discussion.get("created")),
                    "replies": discussion.get("numreplies"),
                    "message": truncate(
                        &plain_text(discussion.get("message").and_then(Value::as_str).unwrap_or("")),
                        2_000,
                    ),
                })
            })
            .collect::<Vec<_>>();
        Ok(json!({
            "forumid": forumid,
            "count": discussions.len(),
            "discussions": discussions
        }))
    }

    pub fn forum_posts(&self, discussionid: i64) -> Result<Value, String> {
        let raw = self.call(
            "mod_forum_get_discussion_posts",
            &json!({ "discussionid": discussionid }),
        )?;
        let posts = raw
            .get("posts")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|post| {
                json!({
                    "id": post.get("id"),
                    "parent": post.get("parentid").or_else(|| post.get("parent")),
                    "author": post.get("author")
                        .and_then(|author| author.get("fullname"))
                        .or_else(|| post.get("userfullname")),
                    "time": post.get("timecreated").or_else(|| post.get("timemodified")),
                    "subject": plain_text(post.get("subject").and_then(Value::as_str).unwrap_or("")),
                    "message": truncate(
                        &plain_text(post.get("message").and_then(Value::as_str).unwrap_or("")),
                        6_000,
                    ),
                    "hasAttachments": post
                        .get("hasattachments")
                        .cloned()
                        .or_else(|| {
                            post.get("attachments").map(|value| {
                                json!(value.as_array().is_some_and(|items| !items.is_empty())
                                    || value.as_object().is_some_and(|object| !object.is_empty()))
                            })
                        }),
                })
            })
            .collect::<Vec<_>>();
        Ok(json!({
            "discussionid": discussionid,
            "forumid": raw.get("forumid"),
            "courseid": raw.get("courseid"),
            "count": posts.len(),
            "posts": posts
        }))
    }

    pub fn notifications(&self, limit: usize) -> Result<Value, String> {
        let limit = limit.clamp(1, 50) as i64;
        let userid = self.userid()?;
        let unread = self.call(
            "core_message_get_unread_notification_count",
            &json!({ "useridto": userid }),
        )?;
        let raw = self.call(
            "message_popup_get_popup_notifications",
            &json!({ "useridto": userid, "limit": limit }),
        )?;
        let notifications = raw
            .get("notifications")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|item| {
                json!({
                    "id": item.get("id"),
                    "subject": plain_text(item.get("subject").and_then(Value::as_str).unwrap_or("")),
                    "text": truncate(
                        &plain_text(item.get("text").and_then(Value::as_str).unwrap_or("")),
                        1_500,
                    ),
                    "time": item.get("timecreated"),
                    "read": item.get("read"),
                    "url": item.get("contexturl"),
                })
            })
            .collect::<Vec<_>>();
        Ok(json!({
            "unread": unread,
            "count": notifications.len(),
            "notifications": notifications
        }))
    }

    pub fn messages(&self, limit: usize) -> Result<Value, String> {
        let limit = limit.clamp(1, 50) as i64;
        let userid = self.userid()?;
        let counts = self.call(
            "core_message_get_unread_conversation_counts",
            &json!({ "userid": userid }),
        )?;
        let raw = self.call(
            "core_message_get_conversations",
            &json!({ "userid": userid, "limitfrom": 0, "limitnum": limit }),
        )?;
        let conversations = raw
            .get("conversations")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|conversation| {
                let members = conversation
                    .get("members")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|member| {
                        let id = member.get("id").and_then(Value::as_i64)?;
                        if id == userid {
                            return None;
                        }
                        Some(json!({
                            "id": id,
                            "fullname": member.get("fullname"),
                        }))
                    })
                    .collect::<Vec<_>>();
                let last = conversation.get("messages")
                    .and_then(Value::as_array)
                    .and_then(|messages| messages.first())
                    .cloned()
                    .unwrap_or(Value::Null);
                json!({
                    "id": conversation.get("id"),
                    "name": conversation.get("name"),
                    "type": conversation.get("type"),
                    "unread": conversation.get("unreadcount"),
                    "isfavourite": conversation.get("isfavourite"),
                    "members": members,
                    "lastMessage": plain_text(last.get("text").and_then(Value::as_str).unwrap_or("")),
                    "lastTime": last.get("timecreated"),
                })
            })
            .collect::<Vec<_>>();
        Ok(json!({
            "unreadCounts": counts,
            "count": conversations.len(),
            "conversations": conversations
        }))
    }

    pub fn conversation_messages(
        &self,
        conversationid: i64,
        limit: usize,
    ) -> Result<Value, String> {
        let limit = limit.clamp(1, 100) as i64;
        let raw = self.call(
            "core_message_get_conversation_messages",
            &json!({
                "currentuserid": self.userid()?,
                "convid": conversationid,
                "limitfrom": 0,
                "limitnum": limit
            }),
        )?;
        let messages = raw
            .get("messages")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|message| {
                json!({
                    "id": message.get("id"),
                    "useridfrom": message.get("useridfrom"),
                    "text": truncate(
                        &plain_text(message.get("text").and_then(Value::as_str).unwrap_or("")),
                        4_000,
                    ),
                    "time": message.get("timecreated"),
                })
            })
            .collect::<Vec<_>>();
        Ok(json!({
            "conversationid": conversationid,
            "count": messages.len(),
            "messages": messages
        }))
    }
}

fn current_or_favourite_course_ids(courses: &Value) -> Vec<i64> {
    let now = unix_now();
    courses
        .get("courses")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|course| {
            let id = course.get("id").and_then(Value::as_i64)?;
            let favourite = course
                .get("isfavourite")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let enddate = course.get("enddate").and_then(Value::as_i64).unwrap_or(0);
            if favourite || enddate > now {
                Some(id)
            } else {
                None
            }
        })
        .collect()
}
