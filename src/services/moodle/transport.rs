//! Token login, authenticated Moodle Web Services and the fixed agent policies.
use super::MoodleClient;
use crate::redact::scrub;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const MOBILE_SERVICE: &str = "moodle_mobile_app";
const TIMEOUT: Duration = Duration::from_secs(30);

pub(super) fn agent() -> ureq::Agent {
    // A 307/308 would replay the token or password onto the next host.
    // School WAFs (AWS/Cloudflare) challenge ureq's default User-Agent.
    ureq::AgentBuilder::new()
        .timeout(TIMEOUT)
        .redirects(0)
        .user_agent(crate::session::BROWSER_UA)
        .build()
}

fn token_login_agent() -> ureq::Agent {
    // School Moodle sites often 301/302 token.php (http→https, trailing slash).
    // Follow those for the login POST only; Web Service calls stay at redirects(0).
    ureq::AgentBuilder::new()
        .timeout(TIMEOUT)
        .user_agent(crate::session::BROWSER_UA)
        .build()
}

pub(super) fn download_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(TIMEOUT)
        .redirects(0)
        .user_agent(crate::session::BROWSER_UA)
        .build()
}

/// Encode key/value pairs as application/x-www-form-urlencoded (Moodle expects that).
fn urlencoded(pairs: &[(String, String)]) -> String {
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    for (key, value) in pairs {
        serializer.append_pair(key, value);
    }
    serializer.finish()
}

fn token_from_json(result: &Value) -> Result<Option<String>, String> {
    if let Some(token) = result
        .get("token")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|token| !token.is_empty())
    {
        return Ok(Some(token.to_string()));
    }
    if result.get("errorcode").and_then(Value::as_str) == Some("invalidlogin") {
        return Err("Moodle refused the login. Check your credentials; with SSO or two-factor authentication, ask your school's Moodle support for a token.".into());
    }
    Ok(None)
}

fn token_from_response(response: ureq::Response) -> Result<Option<String>, String> {
    match response.into_json() {
        Ok(result) => token_from_json(&result),
        // HTML/login pages are not a hard failure: try the GET fallback.
        Err(_) => Ok(None),
    }
}

/// Ask Moodle for a mobile-app token. The password is never stored.
/// POST keeps it out of the URL; some school stacks only mint a token on GET, so that is the fallback.
pub fn request_mobile_token(site: &str, username: &str, password: &str) -> Result<String, String> {
    let base = crate::config::normalize_moodle_url(site)?;
    if username.trim().is_empty() || password.is_empty() {
        return Err("Enter your Moodle username and password.".into());
    }
    let form = urlencoded(&[
        ("username".into(), username.trim().to_string()),
        ("password".into(), password.to_string()),
        ("service".into(), MOBILE_SERVICE.to_string()),
    ]);
    match token_login_agent()
        .post(&format!("{base}/login/token.php"))
        .set("Content-Type", "application/x-www-form-urlencoded")
        .send_string(&form)
    {
        Ok(response) => {
            if let Some(token) = token_from_response(response)? {
                return Ok(token);
            }
        }
        Err(ureq::Error::Status(_, response)) => {
            if let Some(token) = token_from_response(response)? {
                return Ok(token);
            }
        }
        Err(_) => {
            return Err(
                "Cannot reach Moodle. Check the site address and your Internet connection.".into(),
            );
        }
    }
    // Some school stacks only mint a token on GET. Do not follow redirects:
    // the password is in the query string.
    let response = agent()
        .get(&format!("{base}/login/token.php?{form}"))
        .call()
        .map_err(error_for_transport)?;
    if (300..400).contains(&response.status()) {
        return Err("Moodle redirected the login request. Check the site address.".into());
    }
    token_from_response(response)?.ok_or_else(|| {
        "Moodle did not provide a mobile token. Check mobile service access with your school, or use the existing-token option.".into()
    })
}

impl MoodleClient {
    /// One Web Service call; arrays become courseids[0]= form entries.
    pub fn call(&self, function: &str, args: &Value) -> Result<Value, String> {
        let started = Instant::now();
        let result = self.call_inner(function, args);
        crate::request_log::activity(
            "moodle.call",
            json!({
                "function": function,
                "ok": result.is_ok(),
                "ms": started.elapsed().as_millis() as u64,
                "bytes": result.as_ref().ok()
                    .and_then(|value| serde_json::to_vec(value).ok())
                    .map(|body| body.len())
                    .unwrap_or(0),
            }),
        );
        result
    }

    fn call_inner(&self, function: &str, args: &Value) -> Result<Value, String> {
        if !valid_function_name(function) {
            return Err("Invalid Moodle function name.".into());
        }
        validate_params(args)?;
        let mut form: Vec<(String, String)> = vec![
            ("wstoken".into(), self.token.clone()),
            ("wsfunction".into(), function.to_string()),
            ("moodlewsrestformat".into(), "json".into()),
        ];
        append_params(args, &mut form, "");
        let response = self
            .agent
            .post(&format!("{}/webservice/rest/server.php", self.base_url))
            .set("Content-Type", "application/x-www-form-urlencoded")
            .send_string(&urlencoded(&form))
            .map_err(error_for_transport)?;
        if let Some(error) = status_error(response.status()) {
            return Err(error);
        }
        let value: Value = response
            .into_json()
            .map_err(|_| "Moodle returned a non-JSON response.".to_string())?;
        let value = scrub(value, &self.token);
        if value.get("exception").is_some() || value.get("errorcode").is_some() {
            let code = value
                .get("errorcode")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            let message = value
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Request refused.");
            return Err(format!("Moodle error ({code}): {message}"));
        }
        Ok(value)
    }

    pub fn site_info(&self) -> Result<Value, String> {
        let info = self.call("core_webservice_get_site_info", &json!({}))?;
        if info.get("exception").is_some() || info.get("userid").and_then(Value::as_i64).is_none() {
            return Err("This token cannot access this Moodle site. Check its permissions and the site address.".into());
        }
        Ok(info)
    }
}

/// Keep caller arguments separate from the authenticated REST envelope. PHP
/// normalizes form keys, so reject bracket/space/dot aliases as well as duplicates;
/// callers must express arrays and objects as structured JSON instead.
fn validate_params(args: &Value) -> Result<(), String> {
    let object = args
        .as_object()
        .ok_or("Moodle arguments must be an object.")?;
    for key in object.keys() {
        if matches!(
            key.as_str(),
            "wstoken" | "wsfunction" | "moodlewsrestformat" | "wsusername" | "wspassword"
        ) {
            return Err(format!("Reserved Moodle parameter: {key}."));
        }
    }
    fn validate_keys(value: &Value) -> Result<(), String> {
        match value {
            Value::Object(map) => {
                for (key, child) in map {
                    if key.is_empty()
                        || !key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                    {
                        return Err("Invalid Moodle parameter name; use JSON objects and arrays for nested parameters.".into());
                    }
                    validate_keys(child)?;
                }
            }
            Value::Array(items) => {
                for child in items {
                    validate_keys(child)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    validate_keys(args)
}

fn valid_function_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    match bytes.next() {
        Some(byte) if byte.is_ascii_alphabetic() => {}
        _ => return false,
    }
    name.len() <= 200 && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn status_error(status: u16) -> Option<String> {
    if (300..400).contains(&status) {
        Some(
            "Moodle redirected the request. Use the site address that serves the Web Service directly."
                .into(),
        )
    } else if !(200..300).contains(&status) {
        Some(format!("Moodle returned HTTP error {status}."))
    } else {
        None
    }
}

pub(super) fn error_for_transport(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(code, _) if (300..400).contains(&code) => {
            "Moodle redirected the request. Use the site address that serves the Web Service directly.".into()
        }
        ureq::Error::Status(code, _) => format!("Moodle returned HTTP error {code}."),
        _ => "Cannot reach Moodle. Check the site address and your Internet connection.".into(),
    }
}

/// Moodle REST expects form fields such as courseids[0] and options[name].
pub fn append_params(value: &Value, form: &mut Vec<(String, String)>, key: &str) {
    match value {
        Value::Null => {}
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                append_params(item, form, &format!("{key}[{index}]"));
            }
        }
        Value::Object(map) => {
            for (child, item) in map {
                let child_key = if key.is_empty() {
                    child.clone()
                } else {
                    format!("{key}[{child}]")
                };
                append_params(item, form, &child_key);
            }
        }
        other => {
            let text = match other {
                Value::Bool(true) => "1".to_string(),
                Value::Bool(false) => "0".to_string(),
                Value::Number(number) => number.to_string(),
                Value::String(text) => text.clone(),
                _ => return,
            };
            let key = if key.is_empty() {
                "unnamed".to_string()
            } else {
                key.to_string()
            };
            form.push((key, text));
        }
    }
}
