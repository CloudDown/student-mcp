//! Placeholders in fixed, server-owned Brightspace and Canvas routes.
use serde_json::Value;

pub(super) fn parameters(path: &str) -> Vec<&str> {
    path.split('{')
        .skip(1)
        .filter_map(|s| s.split('}').next())
        .collect()
}

pub(super) fn id(args: &Value, key: &str) -> Result<i64, String> {
    args.get(key)
        .and_then(Value::as_i64)
        .filter(|v| *v > 0)
        .ok_or_else(|| format!("Provide integer {key} > 0."))
}
