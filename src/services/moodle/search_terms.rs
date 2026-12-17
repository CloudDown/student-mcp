//! Course selection, search terms and mapping of the global Moodle fallback.
use super::{plain_text, truncate};
use serde_json::{json, Value};

pub(super) fn resolve_search_courses(
    courses: &[Value],
    query: &str,
    courseid: Option<i64>,
) -> Vec<Value> {
    if let Some(id) = courseid {
        let found = courses
            .iter()
            .find(|course| course.get("id").and_then(Value::as_i64) == Some(id))
            .cloned()
            .unwrap_or_else(|| json!({ "id": id }));
        return vec![found];
    }
    let tokens = search_tokens(query);
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut scored = courses
        .iter()
        .filter_map(|course| {
            let short = crate::delivery::pdf::normalize_text(
                course
                    .get("shortname")
                    .and_then(Value::as_str)
                    .unwrap_or(""),
            );
            let full = crate::delivery::pdf::normalize_text(
                course.get("fullname").and_then(Value::as_str).unwrap_or(""),
            );
            let short_tokens = normalize_tokens(&short);
            // "TP5" must not select a course merely because its code ends in 5.
            let named = tokens.iter().any(|token| {
                token.chars().any(char::is_alphabetic)
                    && (short_tokens.contains(token)
                        || (token.len() >= 3 && short.contains(token))
                        || (token.len() >= 4 && full.contains(token)))
            });
            if !named {
                return None;
            }
            let mut score = 0;
            for token in &tokens {
                if short_tokens.iter().any(|part| part == token) || short == *token {
                    score += 50;
                } else if token.len() >= 3 && short.contains(token) {
                    score += 20;
                } else if token.len() >= 4 && full.contains(token) {
                    score += 8;
                }
            }
            (score > 0).then_some((score, course))
        })
        .collect::<Vec<_>>();
    scored.sort_by_key(|right| std::cmp::Reverse(right.0));
    let best = scored.first().map(|(score, _)| *score).unwrap_or(0);
    scored
        .into_iter()
        .filter(|(score, _)| *score + 10 >= best)
        .map(|(_, course)| course.clone())
        .collect()
}

pub(super) fn leftover_search_tokens(query: &str, courses: &[Value]) -> Vec<String> {
    search_tokens(query)
        .into_iter()
        .filter(|token| {
            if is_filler_token(token) {
                return false;
            }
            !courses.iter().any(|course| {
                let short = crate::delivery::pdf::normalize_text(
                    course
                        .get("shortname")
                        .and_then(Value::as_str)
                        .unwrap_or(""),
                );
                let short_tokens = normalize_tokens(&short);
                let course_named = search_tokens(query).iter().any(|part| {
                    part.chars().any(char::is_alphabetic) && short_tokens.contains(part)
                });
                course_named
                    && (short.contains(token) || short_tokens.iter().any(|part| part == token))
            })
        })
        .collect()
}

pub(super) fn course_search_hit(course: &Value) -> Option<Value> {
    let id = course.get("id").and_then(Value::as_i64)?;
    let title = course
        .get("fullname")
        .or_else(|| course.get("shortname"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Some(json!({
        "title": title,
        "course": title,
        "courseid": id,
        "area": "course",
        "component": "core_course",
    }))
}

pub(super) fn map_global_search_results(raw: &Value) -> Vec<Value> {
    raw.get("results")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|item| {
            json!({
                "title": plain_text(item.get("title").and_then(Value::as_str).unwrap_or("")),
                "course": item.get("coursefullname"),
                "component": item.get("componentname"),
                "area": item.get("areaname"),
                "url": item.get("docurl").or_else(|| item.get("courseurl")),
                "timemodified": item.get("timemodified"),
                "content": truncate(
                    &plain_text(item.get("content").and_then(Value::as_str).unwrap_or("")),
                    500,
                ),
                "courseid": item.get("courseid"),
                "contentTruncated": plain_text(item.get("content").and_then(Value::as_str).unwrap_or("")).chars().count() > 500,
                "fileContentsRead": false,
            })
        })
        .collect()
}

#[cfg(test)]
pub(super) fn haystack_matches(name: &str, files: &[Value], leftover: &[String]) -> bool {
    if leftover.is_empty() {
        return false;
    }
    let mut haystack = name.to_string();
    for file in files {
        if let Some(filename) = file.get("filename").and_then(Value::as_str) {
            haystack.push(' ');
            haystack.push_str(filename);
        }
    }
    let hay = normalize_tokens(&haystack);
    if hay.is_empty() {
        return false;
    }
    let digits = leftover
        .iter()
        .filter(|token| token.chars().all(|ch| ch.is_ascii_digit()))
        .cloned()
        .collect::<Vec<_>>();
    let words = leftover
        .iter()
        .filter(|token| !token.chars().all(|ch| ch.is_ascii_digit()))
        .cloned()
        .collect::<Vec<_>>();
    if words.iter().any(|word| word == "td") && !digits.is_empty() {
        return digits.iter().all(|digit| td_number_in(&hay, digit));
    }
    leftover
        .iter()
        .all(|token| hay.iter().any(|part| part == token))
}

pub(super) fn td_number_in(hay: &[String], number: &str) -> bool {
    let mut index = 0;
    while index < hay.len() {
        if hay[index] == "td" {
            let mut look = index + 1;
            while look < hay.len() && hay[look] != "td" {
                if hay[look].chars().all(|ch| ch.is_ascii_digit()) {
                    if hay[look] == number {
                        return true;
                    }
                    break;
                }
                look += 1;
            }
        }
        index += 1;
    }
    false
}

fn search_tokens(text: &str) -> Vec<String> {
    normalize_tokens(text)
        .into_iter()
        .filter(|token| !is_stopword(token))
        .collect()
}

pub(super) fn normalize_tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let flush = |current: &mut String, tokens: &mut Vec<String>| {
        if current.is_empty() {
            return;
        }
        let chunk = std::mem::take(current);
        let mut piece = String::new();
        let mut digit = None;
        for ch in chunk.chars() {
            let is_digit = ch.is_ascii_digit();
            if let Some(was_digit) = digit {
                if was_digit != is_digit && !piece.is_empty() {
                    tokens.push(std::mem::take(&mut piece));
                }
            }
            digit = Some(is_digit);
            piece.push(ch);
        }
        if !piece.is_empty() {
            tokens.push(piece);
        }
    };
    for ch in crate::delivery::pdf::normalize_text(text).chars() {
        if ch.is_alphanumeric() {
            current.extend(ch.to_lowercase());
        } else {
            flush(&mut current, &mut tokens);
        }
    }
    flush(&mut current, &mut tokens);
    tokens
}

fn is_stopword(token: &str) -> bool {
    matches!(
        token,
        "le" | "la"
            | "les"
            | "du"
            | "de"
            | "des"
            | "un"
            | "une"
            | "et"
            | "ou"
            | "a"
            | "au"
            | "aux"
            | "en"
            | "d"
            | "l"
            | "the"
            | "of"
            | "for"
            | "to"
            | "my"
            | "mes"
            | "mon"
            | "ma"
            | "nos"
            | "fait"
            | "faire"
            | "moi"
            | "me"
            | "donne"
            | "trouve"
    )
}

fn is_filler_token(token: &str) -> bool {
    matches!(token, "fichier" | "file" | "cours" | "course" | "moodle")
}
