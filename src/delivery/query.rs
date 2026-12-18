//! Shared file arguments. Credentials and effective limits are supplied by the caller.
use crate::arguments::json_positive_i64;
use serde_json::Value;

#[derive(Default, Clone)]
pub(crate) struct FileQuery {
    pub format: FileFormat,
    pub page_from: Option<u32>,
    pub page_to: Option<u32>,
    pub find: Option<String>,
    pub document_id: Option<String>,
    pub scope: Option<[u8; 32]>,
    pub limits: crate::resources::ResourceLimits,
    pub source: Option<crate::knowledge::Source>,
    pub refresh: bool,
    pub zoom: Option<[u32; 4]>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileFormat {
    #[default]
    File,
    Text,
    Images,
}

impl FileQuery {
    pub(crate) fn from_args(args: &Value) -> Result<Self, String> {
        let study = ["find", "page_from", "page_to", "zoom"]
            .iter()
            .any(|key| args.get(key).is_some_and(|value| !value.is_null()));
        let format = match args.get("format") {
            Some(Value::String(value)) => match value.as_str() {
                "file" => FileFormat::File,
                "text" => FileFormat::Text,
                "images" => FileFormat::Images,
                _ => return Err("format must be file, text or images.".into()),
            },
            None | Some(Value::Null) if study => FileFormat::Text,
            None | Some(Value::Null) => FileFormat::File,
            _ => return Err("format must be file, text or images.".into()),
        };
        if format == FileFormat::File && study {
            return Err("Use format=text or images when selecting pages or searching.".into());
        }
        let mut query = Self {
            format,
            page_from: optional_page_number(args.get("page_from"))?,
            page_to: optional_page_number(args.get("page_to"))?,
            find: args
                .get("find")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string),
            document_id: optional_document_id(args.get("document_id"))?,
            ..Default::default()
        };
        query.refresh = match args.get("refresh") {
            Some(Value::Bool(value)) => *value,
            None | Some(Value::Null) => false,
            _ => return Err("refresh must be a boolean.".into()),
        };
        if query.refresh && query.document_id.is_some() {
            return Err(
                "To refresh, use the school file identifiers instead of document_id.".into(),
            );
        }
        if !args["zoom"].is_null() {
            let [x, y, w, h]: [u32; 4] = serde_json::from_value(args["zoom"].clone())
                .map_err(|_| "Use zoom=[x,y,width,height] in whole percentages.")?;
            if w < 5
                || h < 5
                || x.saturating_add(w) > 100
                || y.saturating_add(h) > 100
                || query.page_from.is_none()
                || query.page_to.is_some() && query.page_to != query.page_from
            {
                return Err("Zoom requires one page_from and a rectangle inside 0–100% (minimum width and height 5%).".into());
            }
            query.page_to = query.page_from;
            query.zoom = Some([x, y, w, h]);
        }
        Ok(query)
    }
}

fn optional_document_id(value: Option<&Value>) -> Result<Option<String>, String> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(id))
            if id.len() == 32
                && id
                    .bytes()
                    .all(|ch| ch.is_ascii_digit() || (b'a'..=b'f').contains(&ch)) =>
        {
            Ok(Some(id.clone()))
        }
        _ => Err(
            "document_id must be a 32-character lowercase hex ID returned by this file tool."
                .into(),
        ),
    }
}

fn optional_page_number(value: Option<&Value>) -> Result<Option<u32>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let number = json_positive_i64(value).ok_or("Provide page_from/page_to as integers >= 1.")?;
    if number > u32::MAX as i64 {
        return Err("page_from/page_to is too large.".into());
    }
    Ok(Some(number as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn moodle_file_parses_section_search_and_page_bounds() {
        let query = FileQuery::from_args(&json!({
            "fileurl": "https://moodle.example/pluginfile.php/1/x.pdf",
            "find": "  3.3  ",
            "page_from": "25",
            "page_to": 30
        }))
        .unwrap();
        assert_eq!(query.find.as_deref(), Some("3.3"));
        assert_eq!(query.page_from, Some(25));
        assert_eq!(query.page_to, Some(30));
        let empty = FileQuery::from_args(&json!({"find": "   "})).unwrap();
        assert_eq!(empty.find, None);
        assert!(FileQuery::from_args(&json!({"page_from": 0})).is_err());
        assert!(FileQuery::from_args(&json!({"page_to": -1})).is_err());
        assert!(FileQuery::from_args(&json!({"document_id":"../private-file"})).is_err());
        assert!(FileQuery::from_args(&json!({"format":"file", "find":"needle"})).is_err());
        let id = "a".repeat(32);
        let query = FileQuery::from_args(&json!({"document_id":id, "page_from":2})).unwrap();
        assert_eq!(query.document_id.as_deref(), Some(id.as_str()));
        assert!(query.format == crate::delivery::FileFormat::Text);
        assert!(query.scope.is_none());
    }
}
