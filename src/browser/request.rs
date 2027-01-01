//! Bound requests to the saved origin and the selected service's API paths.
use super::{Browser, Service, RECONNECT};
use base64::Engine;
use serde_json::{json, Value};

pub struct Reply {
    pub status: u16,
    pub mime: String,
    pub disposition: String,
    pub link: String,
    pub bytes: Vec<u8>,
}

impl Reply {
    pub fn json(self) -> Result<Value, String> {
        if !(200..300).contains(&self.status) {
            return Err(match self.status {
                401 => "School refused the session (HTTP 401). Reconnect with the browser if needed."
                    .into(),
                403 => {
                    "School denied access (HTTP 403). Check course permissions; reconnect if the session expired."
                        .into()
                }
                status => format!(
                    "School returned HTTP {status}. Check the session and course permissions."
                ),
            });
        }
        serde_json::from_slice(&self.bytes).map_err(|_| {
            "School did not return JSON. Reconnect with the browser if sign-in is required.".into()
        })
    }
}

impl Browser {
    pub(super) fn request(
        &mut self,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
        content_type: Option<&str>,
        binary: bool,
        limit: usize,
    ) -> Result<Reply, String> {
        let input = self.request_input(method, path, body, content_type, binary, limit)?;
        self.perform_request(input, binary, limit)
    }

    pub(super) fn mobile_write(&mut self, path: &str, body: &Value) -> Result<Reply, String> {
        if self.profile.service != Service::Omnivox {
            return Err("Mobile writes are only supported for Omnivox.".into());
        }
        let bytes = body.to_string();
        let limit = 2 * 1024 * 1024;
        let mut input = self.request_input(
            "POST",
            path,
            Some(bytes.as_bytes()),
            Some("application/json"),
            false,
            limit,
        )?;
        input["mobileWrite"] = json!(true);
        self.perform_request(input, false, limit)
    }

    fn request_input(
        &self,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
        content_type: Option<&str>,
        binary: bool,
        limit: usize,
    ) -> Result<Value, String> {
        let url = url::Url::parse(&self.profile.origin)
            .map_err(|_| "Invalid account origin.")?
            .join(path)
            .map_err(|_| "Invalid request path.")?;
        let allowed = match self.profile.service {
            Service::Omnivox => url.path().starts_with("/Mobl/"),
            Service::Canvas => {
                url.path().starts_with("/api/v1/") || url.path().starts_with("/files/")
            }
            Service::Brightspace => url.path().starts_with("/d2l/api/"),
            Service::Moodle => false, // Moodle uses a web-service token after SSO.
            Service::EcoleDirecte | Service::Pronote => false, // Dedicated service transport.
        };
        if url.origin().ascii_serialization() != self.profile.origin || !allowed {
            return Err("Browser requests are restricted to the connected school API.".into());
        }
        let mobile = self.profile.service == Service::Omnivox;
        // Omnivox's official worker takes a site-relative path, as the mobile
        // app does; Brightspace's fetch accepts the absolute same-origin URL.
        let target = if mobile {
            match url.query() {
                Some(query) => format!("{}?{query}", url.path()),
                None => url.path().to_string(),
            }
        } else {
            url.as_str().to_string()
        };
        let mut input = json!({"origin":self.profile.origin,"method":method,"path":target,"binary":binary,"limit":limit,"mobile":mobile,"contentType":content_type});
        if mobile {
            if method == "GET" && binary && body.is_none() {
                // Files are native GET downloads, not JSON calls. Keep the
                // profile's mobile UA/headers and same-origin redirect guard.
                input["mobile"] = json!(false);
            } else if method != "POST" || binary {
                return Err("Unsupported mobile request.".into());
            } else {
                input["body"] = serde_json::from_slice(body.unwrap_or(b"{}"))
                    .map_err(|_| "Invalid mobile request body.")?;
            }
        } else if let Some(body) = body {
            input["bodyBase64"] = json!(base64::engine::general_purpose::STANDARD.encode(body));
        }
        Ok(input)
    }

    fn perform_request(
        &mut self,
        input: Value,
        binary: bool,
        limit: usize,
    ) -> Result<Reply, String> {
        let value = self.evaluate(format!(
            "(async () => {{\n{}\nreturn await browserRequest({input});\n}})()",
            include_str!("../resources/browser/request.js")
        ))?;
        if let Some(error) = value["error"].as_str() {
            return Err(match error {
                "reconnect" | "redirect" => RECONNECT.into(),
                "challenge" => "Omnivox requested a new session challenge. The request was not replayed; refresh with a read tool before deciding whether to retry.".into(),
                "limit" => "School response exceeded the size limit.".into(),
                _ => "School request failed or timed out.".into(),
            });
        }
        let bytes = if binary {
            base64::engine::general_purpose::STANDARD
                .decode(value["base64"].as_str().ok_or("Missing browser file.")?)
                .map_err(|_| "Invalid browser file.")?
        } else {
            value["text"]
                .as_str()
                .ok_or("Missing browser response.")?
                .as_bytes()
                .to_vec()
        };
        if bytes.len() > limit {
            return Err("School response exceeded the size limit.".into());
        }
        Ok(Reply {
            status: value["status"].as_u64().ok_or("Missing HTTP status.")? as u16,
            mime: value["mime"].as_str().unwrap_or("").into(),
            disposition: value["disposition"].as_str().unwrap_or("").into(),
            link: value["link"].as_str().unwrap_or("").into(),
            bytes,
        })
    }
}
