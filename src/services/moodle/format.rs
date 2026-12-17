//! Plain text and compact course metadata for Moodle responses.
use serde_json::{json, Value};

pub(super) fn compact_module_files(module: &Value) -> Vec<Value> {
    module
        .get("contents")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|file| {
            let filename = file.get("filename").and_then(Value::as_str).unwrap_or("");
            if filename.is_empty() || filename == "." {
                return None;
            }
            if file.get("type").and_then(Value::as_str) == Some("content") {
                return None;
            }
            let mut item = json!({ "filename": filename });
            if let Some(url) = file
                .get("fileurl")
                .cloned()
                .filter(|value| !value.is_null())
            {
                item["fileurl"] = url;
            }
            if let Some(size) = file
                .get("filesize")
                .cloned()
                .filter(|value| !value.is_null())
            {
                item["filesize"] = size;
            }
            if let Some(modified) = file
                .get("timemodified")
                .cloned()
                .filter(|value| value.as_i64().unwrap_or(0) > 0)
            {
                item["timemodified"] = modified;
            }
            if let Some(mime) = file
                .get("mimetype")
                .cloned()
                .filter(|value| !value.is_null())
            {
                item["mimetype"] = mime;
            }
            Some(item)
        })
        .collect()
}

pub(super) fn plain_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    let mut tag = String::new();
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' if in_tag => {
                in_tag = false;
                let name = tag
                    .trim_start_matches('/')
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_end_matches('/')
                    .to_ascii_lowercase();
                if matches!(
                    name.as_str(),
                    "p" | "br"
                        | "div"
                        | "li"
                        | "ul"
                        | "ol"
                        | "tr"
                        | "td"
                        | "th"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "section"
                ) {
                    out.push(' ');
                }
            }
            _ if in_tag => {
                if tag.len() < 64 {
                    tag.push(ch);
                }
            }
            '&' => {
                let mut entity = String::new();
                let mut terminated = false;
                while let Some(&next) = chars.peek() {
                    if next == ';' {
                        chars.next();
                        terminated = true;
                        break;
                    }
                    if entity.len() >= 10 || (!next.is_ascii_alphanumeric() && next != '#') {
                        break;
                    }
                    entity.push(next);
                    chars.next();
                }
                match entity.as_str() {
                    "nbsp" => out.push(' '),
                    "amp" => out.push('&'),
                    "lt" => out.push('<'),
                    "gt" => out.push('>'),
                    "quot" => out.push('"'),
                    "apos" | "#39" => out.push('\''),
                    other if other.starts_with('#') => {
                        let code = other.trim_start_matches('#');
                        let decoded = if let Some(hex) =
                            code.strip_prefix('x').or_else(|| code.strip_prefix('X'))
                        {
                            u32::from_str_radix(hex, 16).ok()
                        } else {
                            code.parse::<u32>().ok()
                        };
                        if let Some(decoded) = decoded.and_then(char::from_u32) {
                            out.push(decoded);
                        } else {
                            out.push('&');
                            out.push_str(other);
                            if terminated {
                                out.push(';');
                            }
                        }
                    }
                    _ => {
                        out.push('&');
                        out.push_str(&entity);
                        if terminated {
                            out.push(';');
                        }
                    }
                }
            }
            _ => out.push(ch),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn truncate(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let mut clipped: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    clipped.push('…');
    clipped
}
