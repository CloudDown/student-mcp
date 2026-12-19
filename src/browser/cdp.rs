//! Loopback browser connections, command replies and interleaved events.
use super::{progress, Browser, DriverState, Service};
use serde_json::{json, Value};
use std::{
    fs,
    net::TcpStream,
    path::Path,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket};

// While Chromium starts, the port file, list endpoint and page target can each
// become available at different times. Only this discovery step is retried.
fn page_endpoint(agent: &ureq::Agent, active_port: &Path) -> Option<(u16, String)> {
    let text = fs::read_to_string(active_port).ok()?;
    let port = text.lines().next()?.parse::<u16>().ok()?;
    let targets = agent
        .get(&format!("http://127.0.0.1:{port}/json/list"))
        .call()
        .ok()?
        .into_json::<Vec<Value>>()
        .ok()?;
    let page = targets.iter().find(|target| target["type"] == "page")?;
    Some((port, page["webSocketDebuggerUrl"].as_str()?.to_owned()))
}

fn open_socket(port: u16, ws: &str) -> Result<WebSocket<TcpStream>, String> {
    let url = url::Url::parse(ws).map_err(|_| "Invalid browser endpoint.")?;
    if url.scheme() != "ws" || url.host_str() != Some("127.0.0.1") || url.port() != Some(port) {
        return Err("Invalid browser endpoint.".into());
    }
    let stream = TcpStream::connect(("127.0.0.1", port)).map_err(|_| "Cannot reach browser.")?;
    stream.set_read_timeout(Some(Duration::from_secs(35))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(35))).ok();
    // A configured 100 MiB file becomes ~134 MiB as base64, above tungstenite's
    // default 16 MiB frame limit. Each request still enforces the active limit.
    let config = tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(160 << 20))
        .max_frame_size(Some(160 << 20));
    let (socket, _) = tungstenite::client::client_with_config(ws, stream, Some(config))
        .map_err(|_| "Cannot connect to browser.")?;
    Ok(socket)
}

impl Browser {
    pub(super) fn connect(&mut self, cancelled: &AtomicBool) -> Result<(), String> {
        match self.kind {
            super::discovery::BrowserKind::Chromium => self.cdp_connect(cancelled),
            super::discovery::BrowserKind::Firefox => self.bidi_connect(cancelled),
            super::discovery::BrowserKind::Safari => self.safari_connect(cancelled),
        }
    }

    fn cdp_connect(&mut self, cancelled: &AtomicBool) -> Result<(), String> {
        let active_port = self.dir.join("DevToolsActivePort");
        let until = Instant::now() + Duration::from_secs(15);
        let agent = ureq::AgentBuilder::new()
            .redirects(0)
            .timeout(Duration::from_secs(2))
            .build();
        loop {
            progress::check_cancelled(cancelled)?;
            if self.child.try_wait().ok().flatten().is_some() {
                return Err(
                    "Browser exited. Check that a desktop display is available for sign-in.".into(),
                );
            }
            if let Some((port, ws)) = page_endpoint(&agent, &active_port) {
                let socket = open_socket(port, &ws)?;
                if let DriverState::Cdp { socket: slot } = &mut self.driver {
                    *slot = Some(socket);
                }
                break;
            }
            if Instant::now() >= until {
                return Err("Browser did not start in time.".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        self.cdp_call("Page.enable", json!({}))?;
        self.cdp_call("Runtime.enable", json!({}))?;
        self.cdp_call("Network.enable", json!({}))?;
        Ok(())
    }

    pub(super) fn send(&mut self, method: &str, params: Value) -> Result<u64, String> {
        match self.kind {
            super::discovery::BrowserKind::Chromium => self.cdp_send(method, params),
            super::discovery::BrowserKind::Firefox => self.bidi_send(method, params),
            super::discovery::BrowserKind::Safari => self.safari_send(method, params),
        }
    }

    pub(super) fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        match self.kind {
            super::discovery::BrowserKind::Chromium => self.cdp_call(method, params),
            super::discovery::BrowserKind::Firefox => self.bidi_call(method, params),
            super::discovery::BrowserKind::Safari => self.safari_call(method, params),
        }
    }

    pub(super) fn evaluate(&mut self, expression: String) -> Result<Value, String> {
        match self.kind {
            super::discovery::BrowserKind::Chromium => self.cdp_evaluate(expression),
            super::discovery::BrowserKind::Firefox => self.bidi_evaluate(expression),
            super::discovery::BrowserKind::Safari => self.safari_evaluate(expression),
        }
    }

    fn cdp_socket(&mut self) -> Result<&mut WebSocket<TcpStream>, String> {
        match &mut self.driver {
            DriverState::Cdp {
                socket: Some(socket),
            } => Ok(socket),
            _ => Err("Browser closed.".into()),
        }
    }

    pub(super) fn cdp_send(&mut self, method: &str, params: Value) -> Result<u64, String> {
        self.sequence += 1;
        let sequence = self.sequence;
        self.cdp_socket()?
            .send(Message::Text(
                json!({"id":sequence,"method":method,"params":params})
                    .to_string()
                    .into(),
            ))
            .map_err(|_| "Browser connection lost. Verify action state before retrying.")?;
        Ok(sequence)
    }

    pub(super) fn cdp_call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.cdp_send(method, params)?;
        let until = Instant::now() + Duration::from_secs(35);
        loop {
            let remaining = until.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(
                    "Browser request timed out. Verify action state before retrying.".into(),
                );
            }
            let socket = self.cdp_socket()?;
            socket.get_mut().set_read_timeout(Some(remaining)).ok();
            let message = socket.read().map_err(|_| {
                "Browser connection lost or timed out. Verify action state before retrying."
            })?;
            let Message::Text(text) = message else {
                continue;
            };
            let value: Value = serde_json::from_str(&text).map_err(|_| "Invalid browser reply.")?;
            if value["method"] == "Fetch.requestPaused" {
                self.handle_moodle_redirect(&value["params"])?;
            }
            if value["id"].as_u64() == Some(id) {
                if value.get("error").is_some() {
                    return Err(
                        "Browser operation failed. The page may have navigated or closed.".into(),
                    );
                }
                return Ok(value["result"].clone());
            }
            if self.profile.service == Service::Omnivox {
                self.handle_mobile_event(&value)?;
            }
        }
    }

    pub(super) fn cdp_evaluate(&mut self, expression: String) -> Result<Value, String> {
        let result = self.cdp_call(
            "Runtime.evaluate",
            json!({"expression":expression,"awaitPromise":true,"returnByValue":true,"timeout":30000}),
        )?;
        if result.get("exceptionDetails").is_some() {
            return Err(
                "Browser page could not complete the request. Verify action state before retrying."
                    .into(),
            );
        }
        Ok(result["result"]["value"].clone())
    }
}
