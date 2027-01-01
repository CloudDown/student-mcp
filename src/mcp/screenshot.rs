//! Separate, read-only browser capture; never dispatches the documented action.
use super::{
    accounts::{self, Call},
    tool_error,
};
use crate::config::Settings;
use crate::services::Service;
use base64::Engine;
use serde_json::{json, Value};

pub(super) fn student_screenshot(settings: &Settings, args: &Value) -> Value {
    let Some(service) = args
        .get("service")
        .and_then(Value::as_str)
        .and_then(Service::from_id)
    else {
        return tool_error("Provide a connected service (moodle, omnivox, brightspace, canvas, ecoledirecte or pronote).");
    };
    let scoped = match accounts::select(settings, service, args, Call::Screenshot) {
        Ok(Some(scoped)) => scoped,
        Ok(None) => return tool_error("Screenshot needs a connected service."),
        Err(message) => return tool_error(&message),
    };
    let page = args
        .get("page")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if page.is_some_and(|value| value.len() > 2048 || value.chars().any(char::is_control)) {
        return tool_error(
            "Provide page as a same-origin path or URL, without control characters.",
        );
    }
    let selector = args
        .get("selector")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if selector.is_some_and(|value| value.len() > 500 || value.chars().any(char::is_control)) {
        return tool_error("Provide selector as a CSS selector, without control characters.");
    }
    let full_page = match args.get("full_page") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        Some(_) => return tool_error("Provide full_page as a boolean."),
    };
    let Some(config) = service.connection(&scoped) else {
        return tool_error(&format!("{} is not configured.", service.label()));
    };
    let (origin, token) = config.credentials();
    let token = if service == Service::Moodle {
        scoped.moodle_profile().unwrap_or("")
    } else {
        token
    };
    if !crate::browser::is_profile(token) {
        return tool_error(if service == Service::Moodle {
            "A saved browser session is required for screenshots. Disconnect and reconnect Moodle with Sign in; manual API tokens still support PDF images."
        } else {
            "Screenshots require browser sign-in. For this account, disconnect it and choose Sign in again; an API token or cookie session cannot render the web interface."
        });
    }
    let connection = crate::browser::Connection::new(service, origin, token);
    let service = service.id();
    match connection.screenshot(page, selector, full_page) {
        Ok(shot) => {
            let display = &shot.page;
            let crop = if full_page {
                "full page"
            } else {
                shot.selector.as_deref().unwrap_or("auto main content")
            };
            let text = format!(
                "Screenshot of {service} ({display}), {crop}, {}x{}. It may contain personal school data; share it only when the student asked. No school action was performed.",
                shot.width, shot.height
            );
            let image = base64::engine::general_purpose::STANDARD.encode(&shot.png);
            json!({
                "content": [
                    {"type": "text", "text": text},
                    {"type": "image", "data": image, "mimeType": "image/png"}
                ],
                "structuredContent": {
                    "service": service,
                    "page": display,
                    "selector": shot.selector,
                    "width": shot.width,
                    "height": shot.height,
                    "bytes": shot.png.len(),
                    "readOnly": true
                },
                "isError": false
            })
        }
        Err(message) => tool_error(&message),
    }
}
