//! Numeric argument conventions shared by the original platform tools.
use serde_json::Value;

pub(crate) fn json_i64(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| {
            let float = number.as_f64()?;
            if float.fract() == 0.0 && float >= i64::MIN as f64 && float <= i64::MAX as f64 {
                Some(float as i64)
            } else {
                None
            }
        }),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

pub(crate) fn json_positive_i64(value: &Value) -> Option<i64> {
    json_i64(value).filter(|value| *value > 0)
}

pub(crate) fn require_integer(args: &Value, key: &str) -> Result<i64, String> {
    if let Some(value) = args.get(key).and_then(json_positive_i64) {
        return Ok(value);
    }
    if key == "courseid"
        && args
            .get("courseids")
            .and_then(Value::as_array)
            .is_some_and(|ids| !ids.is_empty())
    {
        return Err(
            "This tool needs one courseid; courseids is accepted by bulk tools such as moodle_assignments and moodle_quizzes. Call this tool once per course."
                .into(),
        );
    }
    Err(format!("Provide an integer {key} > 0."))
}

pub(crate) fn optional_i64_list(value: Option<&Value>) -> Result<Option<Vec<i64>>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(items) = value.as_array() else {
        return Err("Provide courseids as an array of integers.".into());
    };
    if items.is_empty() {
        return Ok(None);
    }
    let mut ids = Vec::with_capacity(items.len());
    for item in items {
        let id = json_positive_i64(item)
            .ok_or_else(|| "Provide courseids as an array of integers > 0.".to_string())?;
        ids.push(id);
    }
    Ok(Some(ids))
}
