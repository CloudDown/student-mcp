//! Firefox WebDriver BiDi connection and CDP-shaped compatibility calls.
use super::{progress, Browser, DriverState, Service};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    net::TcpStream,
    path::Path,
    process::{Child, Command, Stdio},
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket};

pub(super) struct State {
    pub(super) port: u16,
    pub(super) socket: Option<WebSocket<TcpStream>>,
    pub(super) context: Option<String>,
    committed_navigation: Option<String>,
    realms: HashMap<String, u64>,
    next_realm: u64,
}

impl State {
    pub(super) fn new(port: u16) -> Self {
        Self {
            port,
            socket: None,
            context: None,
            committed_navigation: None,
            realms: HashMap::new(),
            next_realm: 1,
        }
    }
}

fn socket_config() -> tungstenite::protocol::WebSocketConfig {
    tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(160 << 20))
        .max_frame_size(Some(160 << 20))
}

fn connect_socket(port: u16) -> Result<WebSocket<TcpStream>, String> {
    let stream = TcpStream::connect(("127.0.0.1", port)).map_err(|_| "Cannot reach Firefox.")?;
    stream.set_read_timeout(Some(Duration::from_secs(35))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(35))).ok();
    let (socket, _) = tungstenite::client::client_with_config(
        format!("ws://127.0.0.1:{port}/session"),
        stream,
        Some(socket_config()),
    )
    .map_err(|_| "Cannot connect to Firefox.")?;
    Ok(socket)
}

pub(super) fn launch(
    executable: &super::BrowserExecutable,
    dir: &Path,
    visible: bool,
) -> Result<(State, Child), String> {
    let port = super::free_port()?;
    // Dedicated profile: suppress first-run pages and background services.
    let prefs = concat!(
        "user_pref(\"browser.shell.checkDefaultBrowser\", false);\n",
        "user_pref(\"browser.aboutwelcome.enabled\", false);\n",
        "user_pref(\"browser.sessionstore.resume_from_crash\", false);\n",
        "user_pref(\"datareporting.policy.dataSubmissionEnabled\", false);\n",
        "user_pref(\"datareporting.healthreport.uploadEnabled\", false);\n",
        "user_pref(\"toolkit.telemetry.enabled\", false);\n",
        "user_pref(\"app.update.enabled\", false);\n",
        "user_pref(\"remote.active-protocols\", 1);\n",
    );
    fs::write(dir.join("user.js"), prefs).map_err(|_| "Cannot prepare the Firefox profile.")?;
    let mut command = Command::new(&executable.path);
    command
        .arg("--profile")
        .arg(dir)
        .arg("--remote-debugging-port")
        .arg(port.to_string())
        .arg("--no-remote")
        .arg("--new-instance")
        .args(["--width", "1280", "--height", "900"])
        .arg("about:blank")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if !visible {
        command.arg("--headless");
    }
    let child = command
        .spawn()
        .map_err(|_| "Cannot launch the installed Firefox browser.")?;
    Ok((State::new(port), child))
}

impl Browser {
    /// Send a BiDi command and pump events until its reply arrives.
    pub(super) fn bidi_command(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.sequence += 1;
        let id = self.sequence;
        let text = json!({"id":id,"method":method,"params":params}).to_string();
        let socket = self
            .bidi_state_mut()?
            .socket
            .as_mut()
            .ok_or("Browser closed.")?;
        socket
            .send(Message::Text(text.into()))
            .map_err(|_| "Browser connection lost. Verify action state before retrying.")?;
        let until = Instant::now() + Duration::from_secs(35);
        loop {
            let remaining = until.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(
                    "Browser request timed out. Verify action state before retrying.".into(),
                );
            }
            let message = {
                let socket = self
                    .bidi_state_mut()?
                    .socket
                    .as_mut()
                    .ok_or("Browser closed.")?;
                socket.get_mut().set_read_timeout(Some(remaining)).ok();
                socket.read().map_err(|_| {
                    "Browser connection lost or timed out. Verify action state before retrying."
                })?
            };
            let Message::Text(text) = message else {
                continue;
            };
            let value: Value = serde_json::from_str(&text).map_err(|_| "Invalid browser reply.")?;
            if value["type"] == "event" {
                self.handle_bidi_event(&value)?;
                continue;
            }
            if value["id"].as_u64() == Some(id) {
                if value["type"] == "error" {
                    return Err(format!(
                        "Browser operation failed ({}): {}. Verify action state before retrying.",
                        value["error"].as_str().unwrap_or("unknown"),
                        value["message"].as_str().unwrap_or("no details")
                    ));
                }
                return Ok(value["result"].clone());
            }
        }
    }

    fn bidi_state(&self) -> Result<&State, String> {
        match &self.driver {
            DriverState::Bidi(state) => Ok(state),
            _ => Err("Browser closed.".into()),
        }
    }

    fn bidi_state_mut(&mut self) -> Result<&mut State, String> {
        match &mut self.driver {
            DriverState::Bidi(state) => Ok(state),
            _ => Err("Browser closed.".into()),
        }
    }

    pub(super) fn bidi_connect(&mut self, cancelled: &AtomicBool) -> Result<(), String> {
        let port = self.bidi_state()?.port;
        let until = Instant::now() + Duration::from_secs(15);
        loop {
            progress::check_cancelled(cancelled)?;
            if self.child.try_wait().ok().flatten().is_some() {
                return Err(
                    "Browser exited. Check that a desktop display is available for sign-in.".into(),
                );
            }
            if let Ok(socket) = connect_socket(port) {
                self.bidi_state_mut()?.socket = Some(socket);
                break;
            }
            if Instant::now() >= until {
                return Err("Firefox did not start in time.".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        self.bidi_command("session.new", json!({"capabilities":{}}))?;
        // Subscribe to the events used by Mozilla SSO interception, Omnivox
        // bridge channels and screenshot navigation tracking.
        let events = [
            "browsingContext.navigationCommitted",
            "network.responseStarted",
            "script.message",
            "script.realmCreated",
            "script.realmDestroyed",
        ];
        for event in events {
            self.bidi_command("session.subscribe", json!({"events":[event]}))?;
        }
        let tree = self.bidi_command("browsingContext.getTree", json!({}))?;
        let contexts = tree["contexts"]
            .as_array()
            .ok_or("Firefox did not expose a browsing context.")?;
        let context = contexts
            .iter()
            .find_map(|context| context["context"].as_str())
            .ok_or("Firefox did not expose a browsing context.")?
            .to_string();
        self.bidi_state_mut()?.context = Some(context);
        Ok(())
    }

    pub(super) fn bidi_context(&self) -> Result<String, String> {
        self.bidi_state()?
            .context
            .clone()
            .ok_or_else(|| "Browser closed.".to_string())
    }

    pub(super) fn bidi_add_preload(
        &mut self,
        declaration: String,
        channel: &str,
    ) -> Result<(), String> {
        let context = self.bidi_context()?;
        self.bidi_command(
            "script.addPreloadScript",
            json!({
                "contexts":[context],
                "functionDeclaration":declaration,
                "arguments":[{"type":"channel","value":{"channel":channel}}]
            }),
        )?;
        Ok(())
    }

    pub(super) fn bidi_send(&mut self, method: &str, params: Value) -> Result<u64, String> {
        let context = self.bidi_state()?.context.clone();
        let Some((method, params)) = bidi_translate(method, params, context.as_deref())? else {
            return Ok(self.sequence);
        };
        self.bidi_command_no_wait(&method, params)
    }

    fn bidi_command_no_wait(&mut self, method: &str, params: Value) -> Result<u64, String> {
        self.sequence += 1;
        let id = self.sequence;
        let text = json!({"id":id,"method":method,"params":params}).to_string();
        let socket = self
            .bidi_state_mut()?
            .socket
            .as_mut()
            .ok_or("Browser closed.")?;
        socket
            .send(Message::Text(text.into()))
            .map_err(|_| "Browser connection lost. Verify action state before retrying.")?;
        Ok(id)
    }

    pub(super) fn bidi_call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        match method {
            "Page.enable" | "Runtime.enable" | "Network.enable" | "Runtime.addBinding" => {
                return Ok(json!({}));
            }
            "Network.setCookies" => {
                let cookies = params["cookies"]
                    .as_array()
                    .ok_or("Invalid browser cookies.")?;
                for cookie in cookies {
                    let cookie = browser_cookie_to_bidi(cookie)?;
                    self.bidi_command("storage.setCookie", json!({"cookie":cookie}))?;
                }
                return Ok(json!({}));
            }
            "Network.getAllCookies" => {
                let result = self.bidi_command("storage.getCookies", json!({}))?;
                let cookies = result["cookies"]
                    .as_array()
                    .map(|cookies| {
                        cookies
                            .iter()
                            .map(bidi_cookie_to_browser)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                return Ok(json!({"cookies":cookies}));
            }
            "Page.getFrameTree" => {
                let loader = self
                    .bidi_state()?
                    .committed_navigation
                    .clone()
                    .map(Value::from)
                    .unwrap_or(Value::Null);
                return Ok(json!({"frameTree":{"frame":{"loaderId":loader}}}));
            }
            "Page.navigate" => {
                let context = self.bidi_context()?;
                let url = params["url"]
                    .as_str()
                    .ok_or("Invalid browser navigation address.")?;
                let result = self.bidi_command(
                    "browsingContext.navigate",
                    json!({"context":context,"url":url,"wait":"none"}),
                );
                return Ok(match result {
                    Ok(result) => json!({
                        "loaderId":result["navigation"],
                        "url":result["url"]
                    }),
                    // A Moodle launch navigation blocked by our redirect
                    // interception ends with an expected network abort.
                    Err(_) => json!({"errorText":"navigation failed","url":url}),
                });
            }
            "Fetch.enable" => {
                let pattern = params["patterns"]
                    .as_array()
                    .and_then(|patterns| patterns.first())
                    .and_then(|pattern| pattern["urlPattern"].as_str())
                    .ok_or("Invalid browser intercept pattern.")?;
                let url_pattern = bidi_url_pattern(pattern)?;
                self.bidi_command(
                    "network.addIntercept",
                    json!({"phases":["responseStarted"],"urlPatterns":[url_pattern]}),
                )?;
                return Ok(json!({}));
            }
            _ => {}
        }
        let context = self.bidi_state()?.context.clone();
        let Some((method, params)) = bidi_translate(method, params, context.as_deref())? else {
            return Ok(json!({}));
        };
        self.bidi_command(&method, params)
    }

    pub(super) fn bidi_evaluate(&mut self, expression: String) -> Result<Value, String> {
        let context = self.bidi_context()?;
        let wrapped = format!(
            "(async () => {{ try {{ const __studentValue = await ({expression}); return JSON.stringify(__studentValue === undefined ? null : __studentValue); }} catch (e) {{ return JSON.stringify({{__studentError: String((e && e.message) || e)}}); }} }})()"
        );
        let result = self.bidi_command(
            "script.evaluate",
            json!({
                "expression":wrapped,
                "target":{"context":context},
                "awaitPromise":true,
                "resultOwnership":"none"
            }),
        )?;
        if result["type"] != "success" {
            return Err(
                "Browser page could not complete the request. Verify action state before retrying."
                    .into(),
            );
        }
        let text = result["result"]["value"]
            .as_str()
            .ok_or("Invalid browser evaluation result.")?;
        let value: Value =
            serde_json::from_str(text).map_err(|_| "Invalid browser evaluation result.")?;
        if value.get("__studentError").is_some() {
            return Err(
                "Browser page could not complete the request. Verify action state before retrying."
                    .into(),
            );
        }
        Ok(value)
    }

    fn handle_bidi_event(&mut self, event: &Value) -> Result<(), String> {
        let method = event["method"].as_str().unwrap_or("");
        let params = &event["params"];
        match method {
            "browsingContext.navigationCommitted" => {
                let context_matches = self
                    .bidi_state()
                    .ok()
                    .and_then(|state| state.context.as_deref())
                    .is_none_or(|context| params["context"].as_str() == Some(context));
                if context_matches {
                    if let Some(navigation) = params["navigation"].as_str() {
                        self.bidi_state_mut()?.committed_navigation = Some(navigation.to_string());
                    }
                }
            }
            "network.responseStarted" => {
                let headers = params["response"]["headers"]
                    .as_array()
                    .map(|headers| {
                        headers
                            .iter()
                            .filter_map(|header| {
                                let name = header["name"].as_str()?;
                                let value = header["value"]["value"].as_str()?;
                                Some(json!({"name":name,"value":value}))
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let cdp_event = json!({
                    "requestId": params["request"]["request"],
                    "responseHeaders": headers,
                    "responseStatusCode": params["response"]["status"]
                });
                self.handle_moodle_redirect(&cdp_event)?;
            }
            "script.realmCreated" if self.profile.service == Service::Omnivox => {
                if params["type"].as_str() != Some("window") {
                    return Ok(());
                }
                let Some(realm) = params["realm"].as_str() else {
                    return Ok(());
                };
                let id = {
                    let state = self.bidi_state_mut()?;
                    let id = *state.realms.entry(realm.to_string()).or_insert_with(|| {
                        let id = state.next_realm;
                        state.next_realm += 1;
                        id
                    });
                    id
                };
                let synthetic = json!({
                    "method":"Runtime.executionContextCreated",
                    "params":{"context":{"id":id,"origin":params["origin"],"auxData":{"isDefault":true}}}
                });
                self.handle_mobile_event(&synthetic)?;
            }
            "script.realmDestroyed" if self.profile.service == Service::Omnivox => {
                let Some(realm) = params["realm"].as_str() else {
                    return Ok(());
                };
                let id = self.bidi_state_mut()?.realms.remove(realm);
                if let Some(id) = id {
                    let synthetic = json!({
                        "method":"Runtime.executionContextDestroyed",
                        "params":{"executionContextId":id}
                    });
                    self.handle_mobile_event(&synthetic)?;
                }
            }
            "script.message" if self.profile.service == Service::Omnivox => {
                if params["channel"].as_str() != Some("studentMobileState") {
                    return Ok(());
                }
                let Some(realm) = params["source"]["realm"]
                    .as_str()
                    .or_else(|| params["realm"].as_str())
                else {
                    return Ok(());
                };
                let Some(payload) = params["data"]["value"].as_str() else {
                    return Ok(());
                };
                let Some(id) = self.bidi_state()?.realms.get(realm).copied() else {
                    return Ok(());
                };
                let synthetic = json!({
                    "method":"Runtime.bindingCalled",
                    "params":{"name":"studentMobileState","executionContextId":id,"payload":payload}
                });
                self.handle_mobile_event(&synthetic)?;
            }
            _ => {}
        }
        Ok(())
    }
}

fn bidi_translate(
    method: &str,
    params: Value,
    context: Option<&str>,
) -> Result<Option<(String, Value)>, String> {
    let context = || context.ok_or_else(|| "Browser closed.".to_string());
    let translated = match method {
        "Page.navigate" => {
            let url = params["url"]
                .as_str()
                .ok_or("Invalid browser navigation address.")?;
            (
                "browsingContext.navigate".into(),
                json!({"context":context()?,"url":url,"wait":"none"}),
            )
        }
        "Page.captureScreenshot" => {
            let mut body = json!({
                "context":context()?,
                "origin":"document",
                "format":{"type":"image/png"}
            });
            if let Some(clip) = params.get("clip") {
                body["clip"] = json!({
                    "type":"box",
                    "x":clip["x"],
                    "y":clip["y"],
                    "width":clip["width"],
                    "height":clip["height"]
                });
            }
            ("browsingContext.captureScreenshot".into(), body)
        }
        "Network.setUserAgentOverride" => (
            "emulation.setUserAgentOverride".into(),
            json!({"userAgent":params["userAgent"],"contexts":[context()?]}),
        ),
        "Network.setExtraHTTPHeaders" => {
            let headers = params["headers"]
                .as_object()
                .map(|headers| {
                    headers
                        .iter()
                        .map(|(name, value)| {
                            json!({"name":name,"value":{"type":"string","value":value}})
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            (
                "network.setExtraHeaders".into(),
                json!({"headers":headers,"contexts":[context()?]}),
            )
        }
        "Fetch.failRequest" => (
            "network.failRequest".into(),
            json!({"request":params["requestId"]}),
        ),
        "Fetch.continueRequest" => (
            "network.continueResponse".into(),
            json!({"request":params["requestId"]}),
        ),
        "Browser.close" => ("browser.close".into(), json!({})),
        _ => return Err("Unsupported browser operation.".into()),
    };
    Ok(Some(translated))
}

fn bidi_url_pattern(pattern: &str) -> Result<Value, String> {
    // BiDi URL patterns match URL components exactly (no wildcards). Omit
    // `search`, so launch.php matches with any Moodle passport query string.
    let base = pattern.strip_suffix('*').unwrap_or(pattern);
    let url = url::Url::parse(base).map_err(|_| "Invalid browser intercept pattern.")?;
    let mut out = serde_json::Map::new();
    out.insert("type".into(), json!("pattern"));
    out.insert("protocol".into(), json!(url.scheme()));
    if let Some(host) = url.host_str() {
        out.insert("hostname".into(), json!(host));
    }
    if let Some(port) = url.port() {
        out.insert("port".into(), json!(port.to_string()));
    }
    out.insert("pathname".into(), json!(url.path()));
    Ok(Value::Object(out))
}

fn browser_cookie_to_bidi(cookie: &Value) -> Result<Value, String> {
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
    let path = path
        .filter(|path| !path.is_empty())
        .unwrap_or_else(|| "/".into());
    let same_site = match cookie["sameSite"].as_str() {
        Some(value) if value.eq_ignore_ascii_case("strict") => "strict",
        Some(value) if value.eq_ignore_ascii_case("lax") => "lax",
        Some(value) if value.eq_ignore_ascii_case("none") => "none",
        _ => "default",
    };
    Ok(json!({
        "name":name,
        "value":{"type":"string","value":value},
        "domain":domain,
        "path":path,
        "secure":cookie["secure"].as_bool().unwrap_or(false),
        "httpOnly":cookie["httpOnly"].as_bool().unwrap_or(false),
        "sameSite":same_site
    }))
}

fn bidi_cookie_to_browser(cookie: &Value) -> Value {
    let value = cookie["value"]["value"]
        .as_str()
        .or_else(|| cookie["value"].as_str())
        .unwrap_or("");
    let same_site = match cookie["sameSite"].as_str() {
        Some("strict") => "Strict",
        Some("lax") => "Lax",
        Some("none") => "None",
        _ => "Default",
    };
    json!({
        "name":cookie["name"],
        "value":value,
        "domain":cookie["domain"],
        "path":cookie["path"],
        "secure":cookie["secure"],
        "httpOnly":cookie["httpOnly"],
        "sameSite":same_site,
        "session":cookie.get("expiry").is_none_or(Value::is_null)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_patterns_are_expanded_for_bidi() {
        let pattern =
            bidi_url_pattern("https://school.example/admin/tool/mobile/launch.php*").unwrap();
        assert_eq!(pattern["type"], "pattern");
        assert_eq!(pattern["protocol"], "https");
        assert_eq!(pattern["hostname"], "school.example");
        assert_eq!(pattern["pathname"], "/admin/tool/mobile/launch.php");
        assert!(pattern.get("search").is_none());
        let pattern =
            bidi_url_pattern("https://school.example:8443/moodle/admin/tool/mobile/launch.php*")
                .unwrap();
        assert_eq!(pattern["port"], "8443");
        assert_eq!(pattern["pathname"], "/moodle/admin/tool/mobile/launch.php");
    }

    #[test]
    fn cookie_shape_translates_between_bidi_and_webdriver_fields() {
        let bidi = browser_cookie_to_bidi(&json!({
            "name":"session","value":"abc","domain":".school.example","path":"/",
            "secure":true,"httpOnly":true,"sameSite":"Lax"
        }))
        .unwrap();
        assert_eq!(bidi["value"]["value"], "abc");
        assert_eq!(bidi["sameSite"], "lax");
        assert_eq!(bidi["domain"], ".school.example");
        let browser = bidi_cookie_to_browser(&json!({
            "name":"session","value":{"type":"string","value":"abc"},
            "domain":".school.example","path":"/","secure":true,"httpOnly":true,"sameSite":"lax"
        }));
        assert_eq!(browser["value"], "abc");
        assert_eq!(browser["sameSite"], "Lax");
        assert_eq!(browser["session"], true);
    }

    #[test]
    fn failed_translation_does_not_claim_success() {
        assert!(bidi_translate("Page.enable", json!({}), None).is_err());
        assert!(bidi_translate("Page.navigate", json!({}), Some("ctx")).is_err());
        let (method, params) = bidi_translate(
            "Page.navigate",
            json!({"url":"https://school.example"}),
            Some("ctx"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(method, "browsingContext.navigate");
        assert_eq!(params["wait"], "none");
    }
}
