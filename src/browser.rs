//! Account-owned browser profiles. Only the local configuration UI can open
//! an interactive login; MCP calls resume saved sessions without showing windows
//! when the selected installed browser supports headless mode.
use crate::services::Service;
use discovery::{BrowserExecutable, BrowserKind};
use serde_json::{json, Value};
use std::{
    fs::{self, File},
    net::TcpStream,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{atomic::AtomicBool, Mutex},
    time::{Duration, Instant},
};
use tungstenite::WebSocket;

mod bidi;
mod cdp;
mod discovery;
mod ecoledirecte;
mod login;
mod moodle;
mod omnivox;
mod probe;
mod profile;
mod progress;
mod pronote;
mod request;
mod safari;
mod screenshot;
#[cfg(test)]
mod tests;

pub(crate) use login::Login;
use profile::Profile;
pub(crate) use profile::{is_profile, remove};
pub(crate) fn with_pronote_session<T>(
    token: &str,
    action: impl FnOnce(&mut Value) -> Result<T, String>,
) -> Result<T, String> {
    profile::with_saved_session(token, Service::Pronote, action)
}
pub(crate) use request::Reply;
pub(crate) use screenshot::Screenshot;

const RECONNECT: &str =
    "Browser session needs attention. Open student-mcp, disconnect this account and sign in again.";
const ACCOUNT_CHANGED: &str = "The browser is signed into a different account. Add it as a new account, or disconnect this one before reconnecting.";

enum DriverState {
    Cdp {
        socket: Option<WebSocket<TcpStream>>,
    },
    Bidi(bidi::State),
    Safari(safari::State),
}

/// Lazy, per-tool session: one browser covers all calls made by a connector.
/// The OS profile lock also serializes independent stdio and HTTP processes.
pub struct Connection {
    service: Service,
    origin: String,
    token: String,
    browser: Mutex<Option<Browser>>,
}

impl Connection {
    pub fn new(service: Service, origin: &str, token: &str) -> Self {
        Self {
            service,
            origin: origin.into(),
            token: token.into(),
            browser: Mutex::new(None),
        }
    }

    pub fn enabled(&self) -> bool {
        is_profile(&self.token)
    }

    pub fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
        content_type: Option<&str>,
        binary: bool,
        limit: usize,
    ) -> Result<Reply, String> {
        self.with_browser(|browser| {
            browser.request(method, path, body, content_type, binary, limit)
        })
    }

    /// Single-attempt Omnivox writes must not use PostJSON's challenge replay.
    pub fn mobile_write(&self, path: &str, body: &Value) -> Result<Reply, String> {
        if self.service != Service::Omnivox {
            return Err("Mobile writes are only supported for Omnivox.".into());
        }
        self.with_browser(|browser| browser.mobile_write(path, body))
    }

    /// Read the final-grades / Cote R page from Léa. The SID and frame host
    /// come from the authenticated NotesFinales model, never from the caller.
    pub fn omnivox_notes(&self) -> Result<String, String> {
        if self.service != Service::Omnivox {
            return Err("Final grades are only available for Omnivox.".into());
        }
        self.with_browser(|browser| browser.omnivox_notes())
    }

    /// Capture the authenticated interface. Same-origin only; sign-in and MFA
    /// pages are refused so a screenshot cannot expose credentials.
    pub fn screenshot(
        &self,
        page: Option<&str>,
        selector: Option<&str>,
        full_page: bool,
    ) -> Result<Screenshot, String> {
        self.with_browser(|browser| browser.screenshot(page, selector, full_page))
    }

    fn with_browser<T>(
        &self,
        action: impl FnOnce(&mut Browser) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut guard = self
            .browser
            .lock()
            .map_err(|_| "Browser session unavailable.")?;
        if guard.is_none() {
            let mut browser = Browser::launch(&self.token, self.service, &self.origin, false)?;
            browser.wait_ready(&AtomicBool::new(false), Duration::from_secs(25))?;
            *guard = Some(browser);
        }
        action(guard.as_mut().unwrap())
    }
}

struct Browser {
    kind: BrowserKind,
    driver: DriverState,
    child: Child,
    _lock: File,
    dir: PathBuf,
    profile: Profile,
    sequence: u64,
    mobile_contexts: omnivox::MobileContexts,
    moodle_sso: Option<moodle::Sso>,
}

fn free_port() -> Result<u16, String> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))
        .map_err(|_| "Cannot reserve a local browser port.")?;
    listener
        .local_addr()
        .map(|address| address.port())
        .map_err(|_| "Cannot reserve a local browser port.".into())
}

fn spawn_chromium(
    executable: &BrowserExecutable,
    dir: &std::path::Path,
    visible: bool,
) -> Result<(DriverState, Child), String> {
    // A new process must never attach to a stale debug endpoint.
    let active_port = dir.join("DevToolsActivePort");
    let _ = fs::remove_file(&active_port);
    let mut command = Command::new(&executable.path);
    command
        .arg(format!("--user-data-dir={}", dir.display()))
        .args([
            "--remote-debugging-port=0",
            "--remote-debugging-address=127.0.0.1",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-sync",
            "--disable-background-mode",
            "--disable-dev-shm-usage",
            "--disable-gpu",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if !visible {
        command.arg("--headless=new");
    }
    // GitHub-hosted Linux runners and container CI lack a user namespace
    // for Chrome's sandbox. Keep the sandbox for interactive desktops.
    if std::env::var_os("CI").is_some() {
        command.arg("--no-sandbox");
    }
    command.arg("about:blank");
    let child = command
        .spawn()
        .map_err(|_| "Cannot launch the installed Chrome/Chromium browser.")?;
    Ok((DriverState::Cdp { socket: None }, child))
}

impl Browser {
    fn launch(token: &str, service: Service, origin: &str, visible: bool) -> Result<Self, String> {
        Self::launch_cancellable(token, service, origin, visible, &AtomicBool::new(false))
    }

    fn launch_cancellable(
        token: &str,
        service: Service,
        origin: &str,
        visible: bool,
        cancelled: &AtomicBool,
    ) -> Result<Self, String> {
        progress::check_cancelled(cancelled)?;
        let executable = discovery::executable()?;
        let kind = executable.kind;
        if matches!(
            service,
            Service::Moodle | Service::EcoleDirecte | Service::Pronote
        ) && kind == BrowserKind::Safari
        {
            return Err(format!(
                "{} requires an installed Chromium or Firefox browser.",
                service.label()
            ));
        }
        let (dir, lock, profile) = profile::open(token, service, origin, visible, cancelled)?;
        let mobile_login = service == Service::Moodle && (visible || profile.identity.is_none());
        let (driver, child) = match kind {
            BrowserKind::Chromium => spawn_chromium(&executable, &dir, visible)?,
            BrowserKind::Firefox => {
                let (state, child) = bidi::launch(&executable, &dir, visible)?;
                (DriverState::Bidi(state), child)
            }
            BrowserKind::Safari => {
                let (state, child) = safari::launch(&executable)?;
                (DriverState::Safari(state), child)
            }
        };
        let mut browser = Self {
            kind,
            driver,
            child,
            _lock: lock,
            dir,
            profile,
            sequence: 0,
            mobile_contexts: omnivox::MobileContexts::default(),
            moodle_sso: mobile_login.then(|| moodle::Sso::new(origin)),
        };
        browser.connect(cancelled)?;
        browser.restore_cookies()?;
        if service == Service::Omnivox {
            browser.install_mobile_bridge(origin, visible)?;
        }
        if service == Service::Pronote {
            browser.install_pronote_capture()?;
        }
        let home = if let Some(sso) = &browser.moodle_sso {
            let home = sso.launch_url();
            if kind != BrowserKind::Safari {
                browser.call("Fetch.enable", json!({"patterns":[{"urlPattern":format!("{origin}/admin/tool/mobile/launch.php*"),"requestStage":"Response"}]}))?;
            }
            home
        } else {
            browser.profile.home.clone()
        };
        browser.call("Page.navigate", json!({"url":home}))?;
        Ok(browser)
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            match self.kind {
                BrowserKind::Chromium | BrowserKind::Firefox => {
                    let _ = self.checkpoint();
                    let _ = self.send("Browser.close", json!({}));
                    let until = Instant::now() + Duration::from_secs(3);
                    while self.child.try_wait().ok().flatten().is_none() && Instant::now() < until {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                }
                BrowserKind::Safari => {
                    let _ = self.checkpoint();
                    let _ = self.safari_close();
                }
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
