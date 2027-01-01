//! Local configuration UI. This listener is never forwarded through the MCP tunnel.
use crate::{
    config::{mcp_endpoint, random_hex, token_matches, Settings},
    omnivox::{LoginOutcome, PendingLogin},
    services::Service,
    tray::{self, Command as TrayCommand},
    tunnel::Tunnel,
};
use serde_json::{json, Value};
use std::{
    io::Read,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};
use tiny_http::{Header, Method, Response, Server};

fn open_browser(url: &str) {
    use std::process::Stdio;
    #[cfg(target_os = "linux")]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(url);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg(url);
        command
    };
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("rundll32.exe");
        command.args(["url.dll,FileProtocolHandler", url]);
        command
    };
    // Browser diagnostics (Wayland, Vulkan, D-Bus…) belong nowhere in the
    // terminal: only the settings URL is printed.
    let result = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match result {
        Ok(mut child) => {
            let url = url.to_string();
            std::thread::spawn(move || {
                if !child.wait().is_ok_and(|status| status.success()) {
                    eprintln!("Browser could not open. Open {url} in your browser.");
                }
            });
        }
        Err(_) => eprintln!("Open {url} in your browser."),
    }
}

pub fn run(port: Option<u16>, _first_run: bool) {
    if let Err(error) = serve(port, true) {
        eprintln!("student-mcp: {error}");
    }
}

pub fn run_background(port: Option<u16>) {
    if let Err(error) = serve(port, false) {
        eprintln!("student-mcp: {error}");
    }
}

/// Discover a running local UI without changing configuration or opening a browser.
pub fn settings_url() -> Result<String, String> {
    let unavailable = "No running settings page found. Run student-mcp up first.";
    let bytes = std::fs::read(crate::config::config_path().with_extension("ui.json"))
        .map_err(|_| unavailable)?;
    let (port, key): (u16, String) = serde_json::from_slice(&bytes).map_err(|_| unavailable)?;
    if port == 0 || key.len() != 64 || !key.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(unavailable.into());
    }
    let origin = format!("http://127.0.0.1:{port}");
    let response = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(Duration::from_secs(2))
        .build()
        .get(&format!("{origin}/state"))
        .set("Authorization", &format!("Bearer {key}"))
        .call()
        .map_err(|_| unavailable)?;
    if response.status() != 200 {
        return Err(unavailable.into());
    }
    Ok(format!("{origin}/#{key}"))
}

fn serve(port: Option<u16>, open_window: bool) -> Result<(), String> {
    let settings = Settings::load();
    crate::share::set_ttl_seconds(settings.link_ttl_seconds());
    if let Some(error) = settings.config_error {
        return Err(error);
    }
    // Restore unexpired links so a restart does not invalidate them.
    crate::share::init_default();
    let gateway = settings.gateway();
    let instance = crate::config::config_path().with_extension("ui.json");
    let listener = match crate::http::bind(port.unwrap_or(gateway.port)) {
        Ok(listener) => listener,
        Err(error) => {
            if let Ok(url) = settings_url() {
                eprintln!("{url}");
                if open_window {
                    open_browser(&url);
                }
                return Ok(());
            }
            return Err(format!("Cannot start MCP: {error}"));
        }
    };
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let enabled = Arc::new(AtomicBool::new(settings.gateway.local_enabled()));
    let control = Arc::clone(&enabled);
    std::thread::spawn(move || {
        let _ = crate::http::serve_controlled(listener, control);
    });
    // The public relay needs a private loopback target independent of whether
    // the user exposes the local MCP endpoint. Never tunnel into the local
    // listener, whose availability is controlled by the Local Link switch.
    let tunnel_listener = crate::http::bind(0).map_err(|e| e.to_string())?;
    let tunnel_port = tunnel_listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .port();
    std::thread::spawn(move || {
        let _ = crate::http::serve_controlled(tunnel_listener, Arc::new(AtomicBool::new(true)));
    });
    crate::share::set_port(if settings.gateway.public_enabled() {
        tunnel_port
    } else {
        port
    });
    let server = Server::http("127.0.0.1:0").map_err(|e| e.to_string())?;
    let origin = format!("http://{}", server.server_addr());
    let secret = random_hex(32);
    // The MCP bind owns this instance. Replace only stale discovery data.
    let _ = std::fs::remove_file(&instance);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(&instance).map_err(|e| e.to_string())?;
    serde_json::to_writer(
        file,
        &(
            server
                .server_addr()
                .to_ip()
                .ok_or("Missing admin address")?
                .port(),
            &secret,
        ),
    )
    .map_err(|e| e.to_string())?;
    let config_url = format!("{origin}/#{secret}");
    eprintln!("{config_url}");
    if open_window {
        open_browser(&config_url);
    }
    let ui = SettingsListener {
        server,
        origin,
        secret,
        instance,
    };
    tray::run(move |commands| {
        serve_requests(
            ui,
            &gateway.token,
            port,
            tunnel_port,
            enabled,
            &config_url,
            commands,
        )
    })
}

fn manual_login(settings: &Settings, service: &str, id: &str) -> bool {
    let account = settings.for_account(service, id);
    match Service::from_id(service) {
        Some(Service::Canvas | Service::EcoleDirecte | Service::Pronote) | None => false,
        Some(Service::Moodle) => account.moodle().is_some() && account.moodle_profile().is_none(),
        Some(kind) => kind
            .connection(&account)
            .is_some_and(|connection| !crate::browser::is_profile(connection.credentials().1)),
    }
}

struct SettingsListener {
    server: Server,
    origin: String,
    secret: String,
    instance: PathBuf,
}

fn serve_requests(
    ui: SettingsListener,
    token: &str,
    port: u16,
    tunnel_port: u16,
    enabled: Arc<AtomicBool>,
    config_url: &str,
    commands: mpsc::Receiver<TrayCommand>,
) -> Result<(), String> {
    let SettingsListener {
        server,
        origin,
        secret,
        instance,
    } = ui;
    let mut tunnel = Tunnel::default();
    let mut pending: Option<(Settings, Box<PendingLogin>)> = None;
    let mut browser_login: Option<crate::browser::Login> = None;
    let mut action_job: Option<(mpsc::Receiver<ActionReply>, bool)> = None;
    let updater = crate::update::Updater::default();
    #[cfg(target_os = "linux")]
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut update_ready = None;
    loop {
        updater.check();
        if updater.status()["ready"] == true {
            let since = update_ready.get_or_insert_with(std::time::Instant::now);
            if since.elapsed() >= Duration::from_secs(3) {
                tunnel.stop();
                let _ = std::fs::remove_file(&instance);
                #[cfg(target_os = "linux")]
                {
                    use std::os::unix::process::CommandExt;
                    let error = std::process::Command::new(&executable)
                        .arg("up")
                        .arg(format!("--port={port}"))
                        .exec();
                    return Err(format!("Update installed; reopen student-mcp: {error}"));
                }
                #[cfg(not(target_os = "linux"))]
                return Ok(());
            }
        }
        if let Some((job, _)) = &action_job {
            match job.try_recv() {
                Ok((request, result, next_pending)) => {
                    pending = next_pending;
                    respond_action(request, result);
                    action_job = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => action_job = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(login) = browser_login.as_mut() {
            login.poll();
        }
        match commands.try_recv().ok() {
            Some(TrayCommand::Open) => open_browser(config_url),
            Some(TrayCommand::Quit) => {
                tunnel.stop();
                let _ = std::fs::remove_file(&instance);
                return Ok(());
            }
            None => {}
        }
        tunnel.poll();
        crate::share::set_origin(tunnel.origin().map(str::to_owned));
        let current = Settings::load();
        crate::share::set_ttl_seconds(current.link_ttl_seconds());
        crate::share::set_port(if current.gateway.public_enabled() {
            tunnel_port
        } else {
            port
        });
        if current.gateway.public_enabled()
            && !current.services_active().is_empty()
            && tunnel.state == crate::tunnel::State::Idle
        {
            tunnel.start(tunnel_port);
        }
        let Some(mut request) = server
            .recv_timeout(Duration::from_millis(250))
            .map_err(|e| e.to_string())?
        else {
            continue;
        };
        let path = request.url().to_string();
        let authorization = request
            .headers()
            .iter()
            .find(|h| h.field.equiv("Authorization"))
            .map(|h| h.value.as_str());
        let request_origin = request
            .headers()
            .iter()
            .find(|h| h.field.equiv("Origin"))
            .map(|h| h.value.as_str());
        let authorized = token_matches(
            &secret,
            authorization.and_then(|v| v.strip_prefix("Bearer ")),
        ) && request_origin.is_none_or(|value| value == origin);
        let (status, mime, body, stop) = if request.method() == &Method::Get && path == "/" {
            (
                200,
                "text/html; charset=utf-8",
                include_str!("resources/web/index.html").as_bytes().to_vec(),
                false,
            )
        } else if request.method() == &Method::Get && path.starts_with("/assets/") {
            let asset: Option<(&'static [u8], &'static str)> = match path.as_str() {
                "/assets/institution-search.js" => Some((
                    include_bytes!("../website/assets/institution-search.js"),
                    "text/javascript; charset=utf-8",
                )),
                "/assets/institutions.js" => Some((
                    include_bytes!("../website/assets/institutions.js"),
                    "text/javascript; charset=utf-8",
                )),
                "/assets/app-icon.png" => Some((
                    include_bytes!("resources/assets/app-icon-64.png"),
                    "image/png",
                )),
                "/assets/moodle.png" => Some((
                    include_bytes!("resources/assets/moodle-icon.png"),
                    "image/png",
                )),
                "/assets/omnivox.png" => Some((
                    include_bytes!("resources/assets/omnivox-icon.png"),
                    "image/png",
                )),
                "/assets/brightspace.png" => Some((
                    include_bytes!("resources/assets/brightspace-icon.png"),
                    "image/png",
                )),
                "/assets/canvas.png" => Some((
                    include_bytes!("resources/assets/canvas-icon.png"),
                    "image/png",
                )),
                "/assets/ecoledirecte.png" => Some((
                    include_bytes!("resources/assets/ecoledirecte-icon.png"),
                    "image/png",
                )),
                "/assets/pronote.png" => Some((
                    include_bytes!("resources/assets/pronote-icon.png"),
                    "image/png",
                )),
                "/assets/banner-ecoledirecte.webp" => Some((
                    include_bytes!("resources/assets/banner-ecoledirecte.webp"),
                    "image/webp",
                )),
                "/assets/banner-pronote.webp" => Some((
                    include_bytes!("resources/assets/banner-pronote.webp"),
                    "image/webp",
                )),
                "/assets/banner-moodle.webp" => Some((
                    include_bytes!("resources/assets/banner-moodle.webp"),
                    "image/webp",
                )),
                "/assets/banner-omnivox.webp" => Some((
                    include_bytes!("resources/assets/banner-omnivox.webp"),
                    "image/webp",
                )),
                "/assets/banner-brightspace.webp" => Some((
                    include_bytes!("resources/assets/banner-brightspace.webp"),
                    "image/webp",
                )),
                "/assets/banner-canvas.webp" => Some((
                    include_bytes!("resources/assets/banner-canvas.webp"),
                    "image/webp",
                )),
                "/assets/claude.png" => Some((
                    include_bytes!("resources/assets/claude-icon.png"),
                    "image/png",
                )),
                "/assets/grok.png" => Some((
                    include_bytes!("resources/assets/grok-icon.png"),
                    "image/png",
                )),
                "/assets/chatgpt.png" => Some((
                    include_bytes!("resources/assets/chatgpt-icon.png"),
                    "image/png",
                )),
                "/assets/gemini.png" => Some((
                    include_bytes!("resources/assets/gemini-icon.png"),
                    "image/png",
                )),
                "/assets/guide-claude-menu.mp4" => Some((
                    include_bytes!("resources/assets/guides/guide-claude-menu.mp4"),
                    "video/mp4",
                )),
                "/assets/guide-claude-menu.png" => Some((
                    include_bytes!("resources/assets/guides/guide-claude-menu.png"),
                    "image/png",
                )),
                "/assets/guide-claude-form.mp4" => Some((
                    include_bytes!("resources/assets/guides/guide-claude-form.mp4"),
                    "video/mp4",
                )),
                "/assets/guide-claude-form.png" => Some((
                    include_bytes!("resources/assets/guides/guide-claude-form.png"),
                    "image/png",
                )),
                "/assets/guide-claude-chat.mp4" => Some((
                    include_bytes!("resources/assets/guides/guide-claude-chat.mp4"),
                    "video/mp4",
                )),
                "/assets/guide-claude-chat.png" => Some((
                    include_bytes!("resources/assets/guides/guide-claude-chat.png"),
                    "image/png",
                )),
                "/assets/guide-grok-menu.mp4" => Some((
                    include_bytes!("resources/assets/guides/guide-grok-menu.mp4"),
                    "video/mp4",
                )),
                "/assets/guide-grok-menu.png" => Some((
                    include_bytes!("resources/assets/guides/guide-grok-menu.png"),
                    "image/png",
                )),
                "/assets/guide-grok-form.mp4" => Some((
                    include_bytes!("resources/assets/guides/guide-grok-form.mp4"),
                    "video/mp4",
                )),
                "/assets/guide-grok-form.png" => Some((
                    include_bytes!("resources/assets/guides/guide-grok-form.png"),
                    "image/png",
                )),
                "/assets/guide-grok-chat.mp4" => Some((
                    include_bytes!("resources/assets/guides/guide-grok-chat.mp4"),
                    "video/mp4",
                )),
                "/assets/guide-grok-chat.png" => Some((
                    include_bytes!("resources/assets/guides/guide-grok-chat.png"),
                    "image/png",
                )),
                "/assets/guide-gemini-menu.mp4" => Some((
                    include_bytes!("resources/assets/guides/guide-gemini-menu.mp4"),
                    "video/mp4",
                )),
                "/assets/guide-gemini-menu.png" => Some((
                    include_bytes!("resources/assets/guides/guide-gemini-menu.png"),
                    "image/png",
                )),
                "/assets/guide-gemini-form.mp4" => Some((
                    include_bytes!("resources/assets/guides/guide-gemini-form.mp4"),
                    "video/mp4",
                )),
                "/assets/guide-gemini-form.png" => Some((
                    include_bytes!("resources/assets/guides/guide-gemini-form.png"),
                    "image/png",
                )),
                "/assets/guide-gemini-chat.mp4" => Some((
                    include_bytes!("resources/assets/guides/guide-gemini-chat.mp4"),
                    "video/mp4",
                )),
                "/assets/guide-gemini-chat.png" => Some((
                    include_bytes!("resources/assets/guides/guide-gemini-chat.png"),
                    "image/png",
                )),
                "/assets/guide-chatgpt-menu.mp4" => Some((
                    include_bytes!("resources/assets/guides/guide-chatgpt-menu.mp4"),
                    "video/mp4",
                )),
                "/assets/guide-chatgpt-menu.png" => Some((
                    include_bytes!("resources/assets/guides/guide-chatgpt-menu.png"),
                    "image/png",
                )),
                "/assets/guide-chatgpt-form.mp4" => Some((
                    include_bytes!("resources/assets/guides/guide-chatgpt-form.mp4"),
                    "video/mp4",
                )),
                "/assets/guide-chatgpt-form.png" => Some((
                    include_bytes!("resources/assets/guides/guide-chatgpt-form.png"),
                    "image/png",
                )),
                "/assets/guide-chatgpt-chat.mp4" => Some((
                    include_bytes!("resources/assets/guides/guide-chatgpt-chat.mp4"),
                    "video/mp4",
                )),
                "/assets/guide-chatgpt-chat.png" => Some((
                    include_bytes!("resources/assets/guides/guide-chatgpt-chat.png"),
                    "image/png",
                )),
                "/assets/local-claude-code.png" => Some((
                    include_bytes!("resources/assets/local-claude-code.png"),
                    "image/png",
                )),
                "/assets/local-opencode.png" => Some((
                    include_bytes!("resources/assets/local-opencode.png"),
                    "image/png",
                )),
                "/assets/local-cursor.png" => Some((
                    include_bytes!("resources/assets/local-cursor.png"),
                    "image/png",
                )),
                "/assets/local-vscode.png" => Some((
                    include_bytes!("resources/assets/local-vscode.png"),
                    "image/png",
                )),
                "/assets/local-windsurf.png" => Some((
                    include_bytes!("resources/assets/local-windsurf.png"),
                    "image/png",
                )),
                "/assets/local-qwen.png" => Some((
                    include_bytes!("resources/assets/local-qwen.png"),
                    "image/png",
                )),
                "/assets/local-pi.png" => {
                    Some((include_bytes!("resources/assets/local-pi.png"), "image/png"))
                }
                "/assets/local-omp.png" => Some((
                    include_bytes!("resources/assets/local-omp.png"),
                    "image/png",
                )),
                "/assets/local-kiro.png" => Some((
                    include_bytes!("resources/assets/local-kiro.png"),
                    "image/png",
                )),
                "/assets/local-amp.png" => Some((
                    include_bytes!("resources/assets/local-amp.png"),
                    "image/png",
                )),
                "/assets/local-crush.png" => Some((
                    include_bytes!("resources/assets/local-crush.png"),
                    "image/png",
                )),
                "/assets/livres.webp" => {
                    Some((include_bytes!("resources/assets/livres.webp"), "image/webp"))
                }
                "/assets/crayon.webp" => {
                    Some((include_bytes!("resources/assets/crayon.webp"), "image/webp"))
                }
                "/assets/tuto/milo-sourire.webp" => Some((
                    include_bytes!("resources/assets/tuto/milo-sourire-256.webp"),
                    "image/webp",
                )),
                "/assets/tuto/milo-clin-doeil.webp" => Some((
                    include_bytes!("resources/assets/tuto/milo-clin-doeil-256.webp"),
                    "image/webp",
                )),
                "/assets/tuto/milo-curieux.webp" => Some((
                    include_bytes!("resources/assets/tuto/milo-curieux-256.webp"),
                    "image/webp",
                )),
                "/assets/tuto/milo-reflechi.webp" => Some((
                    include_bytes!("resources/assets/tuto/milo-reflechi-256.webp"),
                    "image/webp",
                )),
                "/assets/local-devin.png" => Some((
                    include_bytes!("resources/assets/local-devin.png"),
                    "image/png",
                )),
                "/assets/local-hermes.png" => Some((
                    include_bytes!("resources/assets/local-hermes.png"),
                    "image/png",
                )),
                "/assets/local-antigravity.png" => Some((
                    include_bytes!("resources/assets/local-antigravity.png"),
                    "image/png",
                )),
                "/assets/local-command-code.png" => Some((
                    include_bytes!("resources/assets/local-command-code.png"),
                    "image/png",
                )),
                "/assets/local-deepseek-harness.png" => Some((
                    include_bytes!("resources/assets/local-deepseek-harness.png"),
                    "image/png",
                )),
                "/assets/local-freebuff.png" => Some((
                    include_bytes!("resources/assets/local-freebuff.png"),
                    "image/png",
                )),
                "/assets/local-kilo.png" => Some((
                    include_bytes!("resources/assets/local-kilo.png"),
                    "image/png",
                )),
                "/assets/local-kimi.png" => Some((
                    include_bytes!("resources/assets/local-kimi.png"),
                    "image/png",
                )),
                "/assets/local-minimax-code.png" => Some((
                    include_bytes!("resources/assets/local-minimax-code.png"),
                    "image/png",
                )),
                "/assets/local-muse.png" => Some((
                    include_bytes!("resources/assets/local-muse.png"),
                    "image/png",
                )),
                "/assets/local-openclaw.png" => Some((
                    include_bytes!("resources/assets/local-openclaw.png"),
                    "image/png",
                )),
                "/assets/local-ori.png" => Some((
                    include_bytes!("resources/assets/local-ori.png"),
                    "image/png",
                )),
                "/assets/local-t3code.png" => Some((
                    include_bytes!("resources/assets/local-t3code.png"),
                    "image/png",
                )),
                _ => None,
            };
            if let Some((asset, mime)) = asset {
                (200, mime, asset.to_vec(), false)
            } else {
                (404, "text/plain", Vec::new(), false)
            }
        } else if request.method() == &Method::Get && path == "/app.css" {
            (
                200,
                "text/css; charset=utf-8",
                include_str!("resources/web/app.css").as_bytes().to_vec(),
                false,
            )
        } else if request.method() == &Method::Get && path == "/app.js" {
            (
                200,
                "text/javascript; charset=utf-8",
                include_str!("resources/web/app.js").as_bytes().to_vec(),
                false,
            )
        } else if request.method() == &Method::Get && path == "/changelog" {
            (
                200,
                "text/plain; charset=utf-8",
                include_str!("../CHANGELOG.md").as_bytes().to_vec(),
                false,
            )
        } else if !authorized {
            (
                401,
                "application/json",
                json!({"error":"Unauthorized"}).to_string().into_bytes(),
                false,
            )
        } else if request.method() == &Method::Get && path.starts_with("/tools/") {
            match crate::mcp::service_tool_definitions(&path["/tools/".len()..]) {
                Some(tools) => (
                    200,
                    "application/json",
                    json!({"tools":tools}).to_string().into_bytes(),
                    false,
                ),
                None => (404, "application/json", b"{}".to_vec(), false),
            }
        } else if request.method() == &Method::Get && path == "/state" {
            let mut accounts = Vec::new();
            for service in Service::ALL.into_iter().map(Service::id) {
                for (id, url) in current.account_list(service) {
                    accounts.push(json!({"service":service,"id":id,"name":current.account_name(service, &id),"url":url,"enabled":current.account_enabled(service, &id),"manual_login":manual_login(&current,service,&id)}));
                }
            }
            (200, "application/json", json!({"accounts":accounts,"onboarding":current.onboarding,"language":current.language,"personal_instructions":current.personal_instructions().unwrap_or_default(),"verification":pending.as_ref().map(|(_,p)| &p.prompt),"browser_login":browser_login.as_ref().map(crate::browser::Login::status),"link":mcp_endpoint(tunnel.origin().unwrap_or(&format!("http://127.0.0.1:{port}")), token),"local_link":mcp_endpoint(&format!("http://127.0.0.1:{port}"), token),"tunnel":format!("{:?}",tunnel.state),"public":current.gateway.public_enabled(),"local":enabled.load(Ordering::SeqCst),"autostart":crate::autostart::enabled().unwrap_or(false)}).to_string().into_bytes(),false)
        } else if request.method() == &Method::Get && path == "/assistants" {
            match crate::assistants::scan() {
                Ok(status) => (
                    200,
                    "application/json",
                    status.to_string().into_bytes(),
                    false,
                ),
                Err(error) => (
                    400,
                    "application/json",
                    json!({"error":error}).to_string().into_bytes(),
                    false,
                ),
            }
        } else if request.method() == &Method::Get && path.starts_with("/assistant/") {
            match crate::assistants::status(&path["/assistant/".len()..]) {
                Ok(status) => (
                    200,
                    "application/json",
                    status.to_string().into_bytes(),
                    false,
                ),
                Err(error) => (
                    400,
                    "application/json",
                    json!({"error":error}).to_string().into_bytes(),
                    false,
                ),
            }
        } else if request.method() == &Method::Get && path == "/update" {
            (
                200,
                "application/json",
                updater.status().to_string().into_bytes(),
                false,
            )
        } else if request.method() == &Method::Post && path == "/action" {
            let mut bytes = Vec::new();
            let read = request.as_reader().take(16_385).read_to_end(&mut bytes);
            let parsed = if read.is_err() || bytes.len() > 16_384 {
                Err("Request too large or unreadable".into())
            } else {
                serde_json::from_slice::<Value>(&bytes).map_err(|_| "Invalid JSON".to_string())
            };
            let result = parsed.and_then(|args| {
                let name = args["action"].as_str().unwrap_or("");
                if action_job
                    .as_ref()
                    .is_some_and(|(_, checking)| !action_allowed_during_job(name, *checking))
                {
                    return Err(
                        "A connection operation is in progress. Wait for it to finish.".into(),
                    );
                }
                if name == "update" {
                    if pending.is_some()
                        || browser_login
                            .as_ref()
                            .is_some_and(|login| login.state == "waiting" || login.running())
                    {
                        return Err("Finish or cancel sign-in before updating.".into());
                    }
                    updater.start()?;
                    return Ok(ActionDispatch::Reply(
                        json!({"message":"Downloading update…"}),
                    ));
                }
                if updater.status()["installing"] == true || updater.status()["ready"] == true {
                    return Err("An update is in progress.".into());
                }
                if background_action(name) {
                    if browser_login
                        .as_ref()
                        .is_some_and(|login| login.state == "waiting" || login.running())
                    {
                        return Err("Finish or cancel browser sign-in first.".into());
                    }
                    // Return the owned request to the loop after completion. The UI
                    // remains responsive and the existing action response contract
                    // stays synchronous for callers.
                    return Ok(ActionDispatch::Background(args));
                }
                action(
                    &args,
                    &mut pending,
                    &mut browser_login,
                    &enabled,
                    &mut tunnel,
                    tunnel_port,
                )
                .map(ActionDispatch::Reply)
            });
            let result = match result {
                Ok(ActionDispatch::Background(args)) => {
                    let checking = args["action"] == "check";
                    let next_pending = pending.take();
                    let (tx, rx) = mpsc::channel();
                    std::thread::spawn(move || {
                        let mut next_pending = next_pending;
                        let result = connection_action(&args, &mut next_pending);
                        let _ = tx.send((request, result, next_pending));
                    });
                    action_job = Some((rx, checking));
                    continue;
                }
                Ok(ActionDispatch::Reply(value)) => Ok(value),
                Err(error) => Err(error),
            };
            match result {
                Ok(value) => {
                    let stop = value["stop"] == true;
                    (
                        200,
                        "application/json",
                        value.to_string().into_bytes(),
                        stop,
                    )
                }
                Err(error) => (
                    400,
                    "application/json",
                    json!({"error":error}).to_string().into_bytes(),
                    false,
                ),
            }
        } else {
            (404, "application/json", b"{}".to_vec(), false)
        };
        let mut response = Response::from_data(body).with_status_code(status);
        for (name,value) in [("Content-Type",mime),("Cache-Control","no-store"),("Referrer-Policy","no-referrer"),("X-Content-Type-Options","nosniff"),("Content-Security-Policy","default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'")] {
            response.add_header(Header::from_bytes(name,value).unwrap());
        }
        let _ = request.respond(response);
        if stop {
            tunnel.stop();
            let _ = std::fs::remove_file(&instance);
            return Ok(());
        }
    }
}

type Pending = Option<(Settings, Box<PendingLogin>)>;
type ActionReply = (tiny_http::Request, Result<Value, String>, Pending);

enum ActionDispatch {
    Reply(Value),
    Background(Value),
}

fn background_action(action: &str) -> bool {
    matches!(
        action,
        "connect" | "check" | "verify" | "resend" | "disconnect"
    )
}

fn action_allowed_during_job(action: &str, checking: bool) -> bool {
    matches!(
        action,
        "stop"
            | "links"
            | "autostart"
            | "language"
            | "service_enabled"
            | "personal_instructions"
            | "onboarding"
    ) || (checking && matches!(action, "rename_account"))
}

fn respond_action(request: tiny_http::Request, result: Result<Value, String>) {
    let (status, value) = match result {
        Ok(value) => (200, value),
        Err(error) => (400, json!({"error": error})),
    };
    let mut response = Response::from_string(value.to_string()).with_status_code(status);
    for (name, value) in [
        ("Content-Type", "application/json"),
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
    ] {
        response.add_header(Header::from_bytes(name, value).unwrap());
    }
    let _ = request.respond(response);
}

fn save_personal_instructions(args: &Value) -> Result<Value, String> {
    let text = args
        .get("text")
        .and_then(Value::as_str)
        .ok_or("Provide personal instructions as text.")?;
    let updated = Settings::set_personal_instructions(text)?;
    Ok(json!({"personal_instructions":updated.personal_instructions().unwrap_or_default()}))
}

fn save_onboarding(args: &Value) -> Result<Value, String> {
    use crate::config::{Onboarding, OnboardingStep::*};
    let value = args.get("progress").ok_or("Missing setup progress.")?;
    let next: Option<Onboarding> =
        serde_json::from_value(value.clone()).map_err(|_| "Invalid setup progress.")?;
    if let Some(progress) = &next {
        let valid = match &progress.step {
            Choose | Local => true,
            Web { assistant } | TryWeb { assistant } => {
                matches!(assistant.as_str(), "chatgpt" | "claude" | "gemini" | "grok")
            }
            TryLocal { assistant } => crate::assistants::supports_local_setup(assistant),
        };
        if !valid {
            return Err("Unknown assistant.".into());
        }
    }
    let updated = Settings::update(|settings| {
        // A stale tab must not restart a completed journey or recreate it after disconnect.
        if settings.onboarding.is_some() {
            settings.onboarding = next;
        }
    })
    .map_err(|e| e.to_string())?;
    Ok(json!({"onboarding":updated.onboarding}))
}

fn action(
    args: &Value,
    pending: &mut Option<(Settings, Box<PendingLogin>)>,
    browser_login: &mut Option<crate::browser::Login>,
    enabled: &AtomicBool,
    tunnel: &mut Tunnel,
    port: u16,
) -> Result<Value, String> {
    let get = |key| args.get(key).and_then(Value::as_str).unwrap_or("");
    match get("action") {
        "assistant_setup" => return crate::assistants::configure(get("assistant")),
        "assistant_remove" => return crate::assistants::deconfigure(get("assistant")),
        "stop" => return Ok(json!({"stop":true})),
        "language" => {
            let language = get("language");
            if !["fr", "es", "en"].contains(&language) {
                return Err("Unsupported language.".into());
            }
            Settings::update(|s| s.language = Some(language.to_owned()))
                .map_err(|e| e.to_string())?;
            return Ok(json!({}));
        }
        "personal_instructions" => return save_personal_instructions(args),
        "onboarding" => return save_onboarding(args),
        "autostart" => {
            crate::autostart::set(args["enabled"] == true)?;
            return Ok(json!({}));
        }
        "links" => {
            let local = args["local"] == true;
            let public = args["public"] == true;
            Settings::update(|s| {
                s.gateway.local_enabled = Some(local);
                s.gateway.public_enabled = Some(public);
            })
            .map_err(|e| e.to_string())?;
            enabled.store(local, Ordering::SeqCst);
            // Only touch the public relay when that switch actually changes.
            // Restarting on a local-link toggle made the public card reload
            // through Starting and replayed its connecting animation.
            let public_running = !matches!(
                tunnel.state,
                crate::tunnel::State::Idle | crate::tunnel::State::Stopped
            );
            let retry =
                args["retry"] == true && matches!(tunnel.state, crate::tunnel::State::Failed(_));
            if public && (!public_running || retry) {
                tunnel.start(port);
            } else if !public && public_running {
                tunnel.stop();
            }
            return Ok(json!({}));
        }
        "cancel" => {
            *pending = None;
            if let Some(login) = browser_login.as_mut() {
                login.cancel();
            }
            return Ok(json!({"message":"Cancelled"}));
        }
        _ => {}
    }
    let service = get("service");
    let kind = Service::from_id(service).ok_or("Unknown service")?;
    if get("action") == "service_enabled" {
        let id = get("id");
        if !Settings::load()
            .account_list(service)
            .iter()
            .any(|(known, _)| known == id)
        {
            return Err("Connect this service before changing its enabled state.".into());
        }
        let updated = Settings::set_account_enabled(service, id, args["enabled"] == true)?;
        return Ok(json!({"enabled":updated.account_enabled(service, id)}));
    }
    if get("action") == "rename_account" {
        let name = args
            .get("name")
            .and_then(Value::as_str)
            .ok_or("Provide an account name.")?;
        let updated = Settings::rename_account(service, get("id"), name)?;
        return Ok(json!({"name":updated.account_name(service, get("id"))}));
    }
    let id = if get("id").is_empty() {
        random_hex(8)
    } else {
        get("id").to_owned()
    };
    if get("action") == "browser_connect" {
        if browser_login
            .as_ref()
            .is_some_and(|l| l.state == "waiting" || l.running())
        {
            return Err("Finish or cancel the current browser sign-in first.".into());
        }
        let config = kind.connection(&Settings::load().for_account(service, &id));
        let saved = config.as_ref().map(|c| c.credentials());
        let url = if get("url").is_empty() {
            saved.map(|(url, _)| url).unwrap_or("")
        } else {
            get("url")
        };
        let previous = saved
            .filter(|(old, _)| old.trim_end_matches('/') == url.trim_end_matches('/'))
            .map(|(_, token)| token);
        *browser_login = Some(crate::browser::Login::start(service, &id, url, previous)?);
        *pending = None;
        return Ok(json!({"browser_login":browser_login.as_ref().unwrap().status()}));
    }
    Err("Unknown action".into())
}

// Called only by the single connection worker, after the UI loop has checked
// that no interactive browser login is running. Owns the MFA challenge while
// working; never owns the UI server, tray or tunnel.
fn connection_action(args: &Value, pending: &mut Pending) -> Result<Value, String> {
    let get = |key| args.get(key).and_then(Value::as_str).unwrap_or("");
    if matches!(get("action"), "verify" | "resend") {
        let (settings, challenge) = pending.as_mut().ok_or("No pending verification")?;
        if get("action") == "resend" {
            challenge.resend()?;
            return Ok(json!({"verification":challenge.prompt,"message":"Code sent"}));
        }
        let message = challenge.verify(settings, get("code"))?;
        *pending = None;
        return Ok(json!({"message":message}));
    }
    let service = get("service");
    let kind = Service::from_id(service).ok_or("Unknown service")?;
    let id = if get("id").is_empty() {
        random_hex(8)
    } else {
        get("id").to_owned()
    };
    let mut settings = Settings::load().for_account(service, &id);
    if get("action") == "disconnect" {
        if kind == Service::Moodle {
            if let Some(profile) = settings.moodle_profile() {
                crate::browser::remove(profile)?;
            }
        } else {
            if let Some(config) = kind.connection(&settings) {
                let (_, token) = config.credentials();
                crate::browser::remove(token)?;
            }
        }
        if let Some(memory) = crate::knowledge::Memory::scoped(&settings, kind) {
            memory.clear().map_err(|_| crate::knowledge::UNAVAILABLE)?;
        }
        crate::services::accounts::disable_service(&mut settings, service)?;
        *pending = None;
        return Ok(json!({"message":"Disconnected"}));
    }
    if get("action") == "check" {
        return crate::services::accounts::test_service(&settings, service)
            .map(|message| json!({"message":message}));
    }
    if get("action") != "connect" {
        return Err("Unknown action".into());
    }
    *pending = None;
    let message = match kind {
        Service::Moodle => crate::services::accounts::activate_moodle(
            &mut settings,
            get("url"),
            get("username"),
            get("password"),
            get("token"),
        )?,
        Service::Brightspace => {
            crate::brightspace::activate(&mut settings, get("url"), get("token"))?
        }
        Service::Canvas => crate::canvas::activate(&mut settings, get("url"), get("token"))?,
        Service::EcoleDirecte | Service::Pronote => {
            return Err("Use browser sign-in for this service.".into())
        }
        Service::Omnivox => {
            if get("token").is_empty() {
                match crate::omnivox::activate_login(
                    &mut settings,
                    get("url"),
                    get("username"),
                    get("password"),
                )? {
                    LoginOutcome::Connected(message) => message,
                    LoginOutcome::VerificationRequired(challenge) => {
                        let reply = json!({"verification":challenge.prompt});
                        *pending = Some((settings, challenge));
                        return Ok(reply);
                    }
                }
            } else {
                crate::omnivox::activate(&mut settings, get("url"), get("token"))?
            }
        }
    };
    Ok(json!({"message":message}))
}

#[cfg(test)]
mod tests {
    use super::{action, action_allowed_during_job, manual_login};
    use crate::config::{
        config_path, tests::with_temp_config, Settings, MAX_PERSONAL_INSTRUCTIONS,
    };
    use crate::tunnel::Tunnel;
    use serde_json::{json, Value};
    use std::sync::atomic::AtomicBool;

    fn run_action(args: Value) -> Result<Value, String> {
        let mut pending = None;
        let mut browser_login = None;
        let mut tunnel = Tunnel::default();
        action(
            &args,
            &mut pending,
            &mut browser_login,
            &AtomicBool::new(true),
            &mut tunnel,
            0,
        )
    }

    #[test]
    fn service_can_be_toggled_during_any_job() {
        assert!(action_allowed_during_job("service_enabled", true));
        assert!(action_allowed_during_job("service_enabled", false));
        assert!(action_allowed_during_job("personal_instructions", true));
        assert!(action_allowed_during_job("personal_instructions", false));
        assert!(action_allowed_during_job("rename_account", true));
        assert!(!action_allowed_during_job("rename_account", false));
        assert!(!action_allowed_during_job("disconnect", true));
        assert!(!action_allowed_during_job("check", true));
        assert!(!action_allowed_during_job("advanced_tools", false));
        assert!(!action_allowed_during_job("allow_changes", true));
        assert!(!action_allowed_during_job("allow_changes", false));
    }

    #[test]
    fn onboarding_follows_the_first_account_only_and_survives_restarts() {
        with_temp_config(|| {
            let save =
                |progress: Value| run_action(json!({"action":"onboarding","progress":progress}));
            let checkpoint = || json!(Settings::load().onboarding);
            let mut first = Settings::load().for_account("moodle", "one");
            first.moodle = Some(
                serde_json::from_value(json!({
                    "url":"https://school.example","token":"fixture"
                }))
                .unwrap(),
            );
            first.save_service("moodle").unwrap();
            assert_eq!(checkpoint(), json!({"step":"choose","deferred":false}));
            let later = json!({"step":"web","assistant":"claude","deferred":true});
            save(later.clone()).unwrap();
            let mut second = Settings::load().for_account("moodle", "two");
            let account = first.moodle.clone();
            second.moodle = account.clone();
            second.save_service("moodle").unwrap();
            first.save_service("moodle").unwrap();
            assert_eq!(checkpoint(), later);
            for invalid in [
                json!({"step":"unknown"}),
                json!({"step":"web","assistant":"https://school.example"}),
                json!({"step":"try_local","assistant":"chatgpt"}),
            ] {
                assert!(save(invalid).is_err());
                assert_eq!(checkpoint(), later);
            }
            save(json!({"step":"try_local","assistant":"opencode","url":"ignored"})).unwrap();
            assert_eq!(
                checkpoint(),
                json!({"step":"try_local","assistant":"opencode","deferred":false})
            );
            save(Value::Null).unwrap();
            save(later).unwrap();
            second.save_service("moodle").unwrap();
            assert!(checkpoint().is_null());
            first.disable("moodle");
            first.save_service("moodle").unwrap();
            second.disable("moodle");
            second.save_service("moodle").unwrap();
            assert!(checkpoint().is_null());
            second.moodle = account;
            second.save_service("moodle").unwrap();
            assert_eq!(checkpoint()["step"], "choose");
            second.disable("moodle");
            second.save_service("moodle").unwrap();
            assert!(checkpoint().is_null());
        });
    }

    #[test]
    fn credential_editing_depends_on_the_selected_accounts_sign_in_method() {
        let profile = "browser-profile:0123456789abcdef0123456789abcdef";
        let mut settings: Settings = serde_json::from_value(json!({
            "moodle":{"url":"https://school.example","token":"mobile"},
            "omnivox":{"url":"https://college.omnivox.ca","token":profile},
            "brightspace":{"url":"https://school.brightspace.com","token":"cookie"},
            "accounts":[
                {"service":"brightspace","id":"other","brightspace":{"url":"https://school.brightspace.com","token":profile}},
                {"service":"omnivox","id":"college","omnivox":{"url":"https://college.omnivox.ca","token":"manual"}}
            ]
        }))
        .unwrap();
        assert!(manual_login(&settings, "moodle", "moodle"));
        settings.set_moodle_profile(Some(profile.into()));
        assert!(!manual_login(&settings, "moodle", "moodle"));
        assert!(!manual_login(&settings, "canvas", "canvas"));
        assert!(!manual_login(&settings, "omnivox", "omnivox"));
        assert!(manual_login(&settings, "omnivox", "college"));
        assert!(manual_login(&settings, "brightspace", "brightspace"));
        assert!(!manual_login(&settings, "brightspace", "other"));
    }

    #[test]
    fn personal_instructions_action_validates_persists_and_clears() {
        with_temp_config(|| {
            let saved = run_action(json!({
                "action": "personal_instructions",
                "text": "  Réponds en français.\r\nCite les pages.  "
            }))
            .unwrap();
            assert_eq!(
                saved["personal_instructions"],
                "Réponds en français.\nCite les pages."
            );
            assert_eq!(
                Settings::load().personal_instructions().as_deref(),
                Some("Réponds en français.\nCite les pages.")
            );

            let too_long = "a".repeat(MAX_PERSONAL_INSTRUCTIONS + 1);
            let before = std::fs::read_to_string(config_path()).unwrap();
            let error = run_action(json!({
                "action": "personal_instructions",
                "text": too_long
            }))
            .unwrap_err();
            assert!(error.contains("at most 2000 characters"));
            assert!(
                !error.contains(&too_long),
                "validation errors must not echo the text"
            );
            assert_eq!(std::fs::read_to_string(config_path()).unwrap(), before);

            let secret = "private-sentinel\u{0007}value";
            let error = run_action(json!({
                "action": "personal_instructions",
                "text": secret
            }))
            .unwrap_err();
            assert!(error.contains("control characters"));
            assert!(!error.contains("private-sentinel"));
            assert_eq!(std::fs::read_to_string(config_path()).unwrap(), before);

            assert!(run_action(json!({"action": "personal_instructions"})).is_err());
            assert_eq!(std::fs::read_to_string(config_path()).unwrap(), before);

            let cleared = run_action(json!({
                "action": "personal_instructions",
                "text": " \n\t "
            }))
            .unwrap();
            assert_eq!(cleared["personal_instructions"], "");
            assert!(Settings::load().personal_instructions().is_none());
            let disk: Value =
                serde_json::from_str(&std::fs::read_to_string(config_path()).unwrap()).unwrap();
            assert!(disk.get("personal_instructions").is_none());
        });
    }

    #[test]
    fn personal_instructions_never_reach_server_logs() {
        let sentinel = "student-private-preference-8472";
        with_temp_config(|| {
            struct Restore(Option<std::ffi::OsString>, std::path::PathBuf);
            impl Drop for Restore {
                fn drop(&mut self) {
                    if let Some(value) = self.0.take() {
                        std::env::set_var("STUDENT_MCP_TEST_LOG", value);
                    } else {
                        std::env::remove_var("STUDENT_MCP_TEST_LOG");
                    }
                    let _ = std::fs::remove_dir_all(&self.1);
                }
            }
            let dir = std::env::temp_dir().join(format!(
                "student-personal-log-{}-{}",
                std::process::id(),
                crate::config::random_hex(6)
            ));
            std::fs::create_dir_all(&dir).unwrap();
            let previous = std::env::var_os("STUDENT_MCP_TEST_LOG");
            std::env::set_var("STUDENT_MCP_TEST_LOG", dir.join("personal"));
            let _guard = Restore(previous, dir.clone());

            let saved = run_action(json!({
                "action": "personal_instructions",
                "text": format!("{sentinel}\nToujours vérifier les sources.")
            }))
            .unwrap();
            assert_eq!(
                saved["personal_instructions"],
                format!("{sentinel}\nToujours vérifier les sources.")
            );
            let settings = Settings::load();
            let init = crate::mcp::handle_message(
                &settings,
                &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            )
            .unwrap();
            assert!(init["result"]["instructions"]
                .as_str()
                .unwrap()
                .contains(sentinel));
            let status = crate::mcp::dispatch_tool(&settings, "student_status", &json!({}));
            assert!(!status.to_string().contains(sentinel));
            crate::request_log::record("POST", "/action", 200, None);
            for path in [
                crate::request_log::mcp_log_path(),
                crate::request_log::activity_log_path(),
            ] {
                let logged = std::fs::read_to_string(path).unwrap_or_default();
                assert!(
                    !logged.contains(sentinel),
                    "personal text leaked into a log"
                );
            }
        });
    }
}
