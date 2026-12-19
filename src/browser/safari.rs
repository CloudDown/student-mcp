//! Safari automation through Apple's installed safaridriver (macOS).
//! Safari has no headless mode and no preload/network-interception APIs.
use super::{progress, Browser, DriverState};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::Path,
    process::{Child, Command, Stdio},
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

pub(super) struct State {
    port: u16,
    session: Option<String>,
    last_loader: Option<String>,
}

impl State {
    fn new(port: u16) -> Self {
        Self {
            port,
            session: None,
            last_loader: None,
        }
    }
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(Duration::from_secs(2))
        .timeout_read(timeout)
        .timeout_write(timeout)
        .build()
}

pub(super) fn launch(executable: &super::BrowserExecutable) -> Result<(State, Child), String> {
    if !cfg!(target_os = "macos") {
        return Err("Safari browser sign-in is only available on macOS.".into());
    }
    let default_driver = Path::new("/usr/bin/safaridriver");
    let driver = if executable
        .path
        .file_name()
        .is_some_and(|name| name == "safaridriver")
    {
        executable.path.clone()
    } else if default_driver.is_file() {
        default_driver.to_path_buf()
    } else {
        return Err(
            "Safari automation is unavailable: /usr/bin/safaridriver was not found.".into(),
        );
    };
    let port = super::free_port()?;
    let child = Command::new(&driver)
        .arg("--port")
        .arg(port.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Cannot launch Safari automation (safaridriver).")?;
    Ok((State::new(port), child))
}

fn webdriver_error(body: &Value) -> Option<String> {
    let value = body.get("value")?;
    value.get("error")?;
    let message = value["message"]
        .as_str()
        .unwrap_or("Safari automation request failed.");
    Some(message.to_string())
}

impl Browser {
    fn safari_state(&self) -> Result<&State, String> {
        match &self.driver {
            DriverState::Safari(state) => Ok(state),
            _ => Err("Browser closed.".into()),
        }
    }

    fn safari_state_mut(&mut self) -> Result<&mut State, String> {
        match &mut self.driver {
            DriverState::Safari(state) => Ok(state),
            _ => Err("Browser closed.".into()),
        }
    }

    fn safari_raw(
        &mut self,
        method: &str,
        path: &str,
        body: Option<Value>,
        timeout: Duration,
    ) -> Result<Value, String> {
        let port = self.safari_state()?.port;
        let url = format!("http://127.0.0.1:{port}{path}");
        let request = agent(timeout).request(method, &url);
        let response = match body {
            Some(body) => request.send_json(body),
            None => request.call(),
        };
        let value = match response {
            Ok(response) => response
                .into_json::<Value>()
                .map_err(|_| "Invalid Safari automation reply.".to_string())?,
            Err(ureq::Error::Status(_, response)) => {
                let body = response.into_json::<Value>().unwrap_or_else(|_| json!({}));
                return Err(webdriver_error(&body)
                    .unwrap_or_else(|| "Safari automation request failed.".into()));
            }
            Err(_) => return Err("Cannot reach Safari automation.".into()),
        };
        if let Some(error) = webdriver_error(&value) {
            return Err(error);
        }
        Ok(value["value"].clone())
    }

    fn safari_session_path(&self, suffix: &str) -> Result<(String, String), String> {
        let state = self.safari_state()?;
        let session = state
            .session
            .clone()
            .ok_or_else(|| "Safari session is not ready.".to_string())?;
        Ok((session.clone(), format!("/session/{session}{suffix}")))
    }

    fn safari_session_call(
        &mut self,
        method: &str,
        suffix: &str,
        body: Option<Value>,
        timeout: Duration,
    ) -> Result<Value, String> {
        let (_, path) = self.safari_session_path(suffix)?;
        self.safari_raw(method, &path, body, timeout)
    }

    pub(super) fn safari_connect(&mut self, cancelled: &AtomicBool) -> Result<(), String> {
        let port = self.safari_state()?.port;
        let until = Instant::now() + Duration::from_secs(15);
        loop {
            progress::check_cancelled(cancelled)?;
            if self.child.try_wait().ok().flatten().is_some() {
                return Err("Safari automation exited before sign-in started.".into());
            }
            let ready = agent(Duration::from_secs(2))
                .get(&format!("http://127.0.0.1:{port}/status"))
                .call()
                .is_ok();
            if ready {
                break;
            }
            if Instant::now() >= until {
                return Err("Safari automation did not start in time.".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let result = self
            .safari_raw(
                "POST",
                "/session",
                Some(json!({"capabilities":{"alwaysMatch":{"browserName":"safari"}}})),
                Duration::from_secs(60),
            )
            .map_err(|error| -> String {
                let lower = error.to_ascii_lowercase();
                if lower.contains("remote automation") || lower.contains("safari") {
                    "Cannot start Safari automation. Enable Safari → Settings → Developer → Allow Remote Automation (run safari driver once if macOS asks), then try again.".into()
                } else {
                    "Cannot start Safari automation. Enable Safari Remote Automation in Safari's Developer settings and try again.".into()
                }
            })?;
        let session = result["sessionId"]
            .as_str()
            .ok_or("Safari did not return an automation session.")?
            .to_string();
        self.safari_state_mut()?.session = Some(session);
        Ok(())
    }

    pub(super) fn safari_close(&mut self) -> Result<(), String> {
        let session = match &self.driver {
            DriverState::Safari(state) => state.session.clone(),
            _ => None,
        };
        let Some(session) = session else {
            return Ok(());
        };
        let result = self.safari_raw(
            "DELETE",
            &format!("/session/{session}"),
            None,
            Duration::from_secs(5),
        );
        if let DriverState::Safari(state) = &mut self.driver {
            state.session = None;
        }
        result.map(|_| ())
    }

    pub(super) fn safari_send(&mut self, method: &str, params: Value) -> Result<u64, String> {
        if method == "Browser.close" {
            let _ = self.safari_close();
            return Ok(self.sequence);
        }
        let _ = self.safari_call(method, params);
        Ok(self.sequence)
    }

    pub(super) fn safari_call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        match method {
            "Page.enable" | "Runtime.enable" | "Network.enable" | "Fetch.enable" => {
                Ok(json!({}))
            }
            "Page.navigate" => {
                let url = params["url"]
                    .as_str()
                    .ok_or("Invalid browser navigation address.")?;
                self.safari_session_call(
                    "POST",
                    "/url",
                    Some(json!({"url":url})),
                    Duration::from_secs(35),
                )?;
                self.sequence += 1;
                let loader = format!("safari-{}", self.sequence);
                self.safari_state_mut()?.last_loader = Some(loader.clone());
                Ok(json!({"loaderId":loader,"url":url}))
            }
            "Page.getFrameTree" => {
                let loader = self
                    .safari_state()?
                    .last_loader
                    .clone()
                    .map(Value::from)
                    .unwrap_or(Value::Null);
                Ok(json!({"frameTree":{"frame":{"loaderId":loader}}}))
            }
            "Page.captureScreenshot" => {
                let data = self.safari_session_call(
                    "GET",
                    "/screenshot",
                    None,
                    Duration::from_secs(20),
                )?;
                Ok(json!({"data":data}))
            }
            "Network.setCookies" => {
                if let Some(cookies) = params["cookies"].as_array() {
                    for cookie in cookies {
                        let _ = self.safari_add_cookie(cookie);
                    }
                }
                Ok(json!({}))
            }
            "Network.getAllCookies" => {
                let cookies = self.safari_session_call(
                    "GET",
                    "/cookie",
                    None,
                    Duration::from_secs(10),
                )?;
                let cookies = cookies
                    .as_array()
                    .map(|cookies| {
                        cookies
                            .iter()
                            .map(|cookie| {
                                let same_site = match cookie["sameSite"].as_str() {
                                    Some(value) if value.eq_ignore_ascii_case("strict") => {
                                        "Strict"
                                    }
                                    Some(value) if value.eq_ignore_ascii_case("lax") => "Lax",
                                    Some(value) if value.eq_ignore_ascii_case("none") => "None",
                                    _ => "Default",
                                };
                                json!({
                                    "name":cookie["name"],
                                    "value":cookie["value"],
                                    "domain":cookie["domain"],
                                    "path":cookie["path"],
                                    "secure":cookie["secure"],
                                    "httpOnly":cookie["httpOnly"],
                                    "sameSite":same_site,
                                    // Safari automation starts clean each session: persist all cookies.
                                    "session":true
                                })
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                Ok(json!({"cookies":cookies}))
            }
            "Network.setUserAgentOverride" | "Network.setExtraHTTPHeaders" => Err(
                "Safari does not support custom school request headers in browser sign-in.".into(),
            ),
            "Runtime.addBinding" | "Page.addScriptToEvaluateOnNewDocument" => Err(
                "Safari does not support the preload page bridge required by Omnivox browser sign-in."
                    .into(),
            ),
            "Browser.close" => {
                self.safari_close()?;
                Ok(json!({}))
            }
            _ => Err("Unsupported browser operation.".into()),
        }
    }

    pub(super) fn safari_evaluate(&mut self, expression: String) -> Result<Value, String> {
        let script = format!(
            "const done = arguments[arguments.length - 1];\n(async () => {{\n  try {{\n    const __studentValue = await ({expression});\n    done(JSON.stringify(__studentValue === undefined ? null : __studentValue));\n  }} catch (e) {{\n    done(JSON.stringify({{__studentError: String((e && e.message) || e)}}));\n  }}\n}})();"
        );
        let (session, path) = self.safari_session_path("/execute/async")?;
        let _ = session;
        let result = self.safari_raw(
            "POST",
            &path,
            Some(json!({"script":script,"args":[]})),
            Duration::from_secs(35),
        );
        let text = result.map_err(|_| {
            "Browser page could not complete the request. Verify action state before retrying."
                .to_string()
        })?;
        let text = text.as_str().ok_or("Invalid Safari evaluation result.")?;
        let value: Value =
            serde_json::from_str(text).map_err(|_| "Invalid Safari evaluation result.")?;
        if value.get("__studentError").is_some() {
            return Err(
                "Browser page could not complete the request. Verify action state before retrying."
                    .into(),
            );
        }
        Ok(value)
    }

    fn safari_add_cookie(&mut self, cookie: &Value) -> Result<(), String> {
        let name = cookie["name"].as_str().ok_or("Invalid browser cookie.")?;
        let value = cookie["value"].as_str().ok_or("Invalid browser cookie.")?;
        let mut domain = cookie["domain"].as_str().map(str::to_string);
        let mut path = cookie["path"].as_str().map(str::to_string);
        if domain.is_none() {
            if let Some(url) = cookie["url"]
                .as_str()
                .and_then(|url| url::Url::parse(url).ok())
            {
                domain = url.host_str().map(str::to_string);
                if path.is_none() {
                    path = Some(url.path().to_string());
                }
            }
        }
        let domain = domain.ok_or("Invalid browser cookie domain.")?;
        let domain = domain.trim_start_matches('.').to_string();
        let path = path
            .filter(|path| !path.is_empty())
            .unwrap_or_else(|| "/".into());
        let mut body = serde_json::Map::new();
        body.insert("name".into(), json!(name));
        body.insert("value".into(), json!(value));
        body.insert("domain".into(), json!(domain));
        body.insert("path".into(), json!(path));
        body.insert(
            "secure".into(),
            json!(cookie["secure"].as_bool().unwrap_or(false)),
        );
        body.insert(
            "httpOnly".into(),
            json!(cookie["httpOnly"].as_bool().unwrap_or(false)),
        );
        if let Some(same_site) = cookie["sameSite"].as_str() {
            let same_site = match same_site.to_ascii_lowercase().as_str() {
                "strict" => Some("Strict"),
                "lax" => Some("Lax"),
                "none" => Some("None"),
                _ => None,
            };
            if let Some(same_site) = same_site {
                body.insert("sameSite".into(), json!(same_site));
            }
        }
        let _ = self.safari_session_call(
            "POST",
            "/cookie",
            Some(json!({"cookie":body})),
            Duration::from_secs(10),
        )?;
        Ok(())
    }

    pub(super) fn safari_restore(
        &mut self,
        origin: &str,
        cookies: &[Value],
        storage: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        self.safari_call("Page.navigate", json!({"url":origin}))?;
        for cookie in cookies {
            let _ = self.safari_add_cookie(cookie);
        }
        for (key, value) in storage {
            let key = serde_json::to_string(key).map_err(|_| "Invalid saved browser storage.")?;
            let value =
                serde_json::to_string(value).map_err(|_| "Invalid saved browser storage.")?;
            let _ = self.safari_evaluate(format!("localStorage.setItem({key}, {value})"));
        }
        Ok(())
    }

    pub(super) fn safari_storage(&mut self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        let Ok(Value::String(text)) = self.safari_evaluate(
            "JSON.stringify(Object.fromEntries(Object.entries(localStorage)))".into(),
        ) else {
            return out;
        };
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text) else {
            return out;
        };
        for (key, value) in map {
            if let Some(value) = value.as_str() {
                out.insert(key, value.to_string());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webdriver_errors_are_read_from_value_message() {
        assert_eq!(
            webdriver_error(
                &json!({"value":{"error":"session not created","message":"Enable Remote Automation"}})
            ),
            Some("Enable Remote Automation".into())
        );
        assert_eq!(webdriver_error(&json!({"value":{"ready":true}})), None);
    }
}
