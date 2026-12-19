//! Select an installed browser. Nothing is downloaded or installed.
use std::{
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BrowserKind {
    Chromium,
    Firefox,
    Safari,
}

#[derive(Clone, Debug)]
pub(crate) struct BrowserExecutable {
    pub path: PathBuf,
    pub kind: BrowserKind,
}

pub(crate) const NO_BROWSER: &str = "No supported browser is installed. Install Chrome, Chromium, Edge, Brave, Firefox, LibreWolf or Safari (macOS), then try again.";

fn normalized_name(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
        .replace(['-', '_', ' '], "")
}

pub(crate) fn browser_kind(path: &Path) -> Option<BrowserKind> {
    let name = normalized_name(path);
    if name.contains("firefox")
        || name.contains("librewolf")
        || name.contains("waterfox")
        || name.contains("icecat")
        || name.contains("abrowser")
        || name.contains("floorp")
    {
        return Some(BrowserKind::Firefox);
    }
    if name.contains("safari") || name == "safaridriver" {
        return Some(BrowserKind::Safari);
    }
    if [
        "chrome",
        "chromium",
        "msedge",
        "edgedev",
        "brave",
        "vivaldi",
        "opera",
        "helium",
        "ungoogled",
        "thorium",
        "iridium",
        "cromite",
    ]
    .iter()
    .any(|marker| name.contains(marker))
    {
        return Some(BrowserKind::Chromium);
    }
    None
}

fn browser_at(path: PathBuf) -> Option<BrowserExecutable> {
    if !path.is_file() {
        return None;
    }
    let kind = browser_kind(&path)?;
    Some(BrowserExecutable {
        path: prefer_real_chromium(path, kind),
        kind,
    })
}

#[cfg(any(target_os = "linux", test))]
fn parse_desktop_exec(contents: &str) -> Option<String> {
    contents
        .lines()
        .find_map(|line| line.trim().strip_prefix("Exec=").and_then(split_command))
}

#[cfg(any(target_os = "windows", test))]
fn parse_reg_sz(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        line.split_once("REG_SZ")
            .map(|(_, value)| value.trim().to_string())
            .filter(|value| !value.is_empty())
    })
}

#[cfg(any(target_os = "linux", target_os = "windows", test))]
fn split_command(command: &str) -> Option<String> {
    let command = command.trim();
    if let Some(rest) = command.strip_prefix('"') {
        let end = rest.find('"')?;
        return Some(rest[..end].into());
    }
    command
        .split_whitespace()
        .next()
        .map(str::to_string)
        .filter(|value| !value.is_empty())
}

#[cfg(target_os = "linux")]
fn resolve_command(command: &str) -> Option<PathBuf> {
    let path = PathBuf::from(command);
    if path.is_absolute() {
        return path.is_file().then_some(path);
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(command))
        .find(|path| path.is_file())
}

fn prefer_real_chromium(path: PathBuf, kind: BrowserKind) -> PathBuf {
    if kind != BrowserKind::Chromium {
        return path;
    }
    let Ok(target) = path.canonicalize() else {
        return path;
    };
    let Some(dir) = target.parent() else {
        return path;
    };
    for name in [
        "helium",
        "chrome",
        "chrome.exe",
        "chromium",
        "msedge",
        "msedge.exe",
    ] {
        let candidate = dir.join(name);
        if candidate.is_file() && candidate != target {
            return candidate;
        }
    }
    path
}

fn command_stdout(bin: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(bin).args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .filter(|value| !value.is_empty())
}

#[cfg(target_os = "linux")]
fn linux_desktop_file(id: &str) -> Option<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = std::env::var_os("XDG_DATA_HOME") {
        dirs.push(PathBuf::from(home));
    } else if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share"));
    }
    dirs.push(PathBuf::from("/usr/share/omarchy"));
    if let Some(data) = std::env::var_os("XDG_DATA_DIRS") {
        dirs.extend(std::env::split_paths(&data));
    } else {
        dirs.extend([
            PathBuf::from("/usr/local/share"),
            PathBuf::from("/usr/share"),
        ]);
    }
    dirs.into_iter()
        .map(|dir| dir.join("applications").join(id))
        .find(|path| path.is_file())
}

fn default_https_browser() -> Option<BrowserExecutable> {
    #[cfg(target_os = "linux")]
    {
        let mut ids = Vec::new();
        for (bin, args) in [
            ("omarchy-cmd-default-browser", &[] as &[&str]),
            ("xdg-settings", &["get", "default-web-browser"]),
        ] {
            if let Some(id) = command_stdout(bin, args) {
                if id.ends_with(".desktop") && !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        for id in ids {
            let Some(file) = linux_desktop_file(&id) else {
                continue;
            };
            let Ok(text) = fs::read_to_string(file) else {
                continue;
            };
            let Some(command) = parse_desktop_exec(&text) else {
                continue;
            };
            let Some(path) = resolve_command(&command) else {
                continue;
            };
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if name.contains("omarchy-launch-browser") || name.contains("xdg-open") {
                continue;
            }
            if let Some(browser) = browser_at(path) {
                return Some(browser);
            }
        }
        None
    }
    #[cfg(target_os = "macos")]
    {
        let script = r#"ObjC.import("AppKit"); const app = $.NSWorkspace.sharedWorkspace.URLForApplicationToOpenURL($.NSURL.URLWithString("https:")); app ? app.path.js : """#;
        let path = command_stdout("osascript", &["-l", "JavaScript", "-e", script])?;
        let path = PathBuf::from(path.trim_end_matches('/'));
        let binary = if path.extension().is_some_and(|ext| ext == "app") {
            let macos = path.join("Contents/MacOS");
            [
                "Google Chrome",
                "Chromium",
                "Microsoft Edge",
                "Brave Browser",
                "Helium",
                "Vivaldi",
                "Opera",
                "Firefox",
                "LibreWolf",
                "Waterfox",
                "Safari",
            ]
            .into_iter()
            .map(|name| macos.join(name))
            .find(|candidate| candidate.is_file())
            .or_else(|| {
                fs::read_dir(macos)
                    .ok()?
                    .flatten()
                    .map(|e| e.path())
                    .find(|p| p.is_file())
            })?
        } else {
            path
        };
        browser_at(binary)
    }
    #[cfg(target_os = "windows")]
    {
        let progid = parse_reg_sz(&command_stdout(
            "reg",
            &[
                "query",
                r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice",
                "/v",
                "ProgId",
            ],
        )?)?;
        let command = parse_reg_sz(&command_stdout(
            "reg",
            &[
                "query",
                &format!(r"HKCR\{progid}\shell\open\command"),
                "/ve",
            ],
        )?)?;
        browser_at(PathBuf::from(split_command(&command)?))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        None
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::fs;

// Discovery never downloads anything: use an installed browser only.
pub(super) fn system_browser() -> Result<Option<BrowserExecutable>, String> {
    if let Some(path) = std::env::var_os("STUDENT_MCP_BROWSER") {
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            return Err(
                "STUDENT_MCP_BROWSER must be an absolute path to an installed browser.".into(),
            );
        }
        return browser_at(path).map(Some).ok_or_else(|| {
            format!(
                "STUDENT_MCP_BROWSER must point to Chrome, Chromium, Edge, Brave, Helium, Firefox, LibreWolf or Safari. {NO_BROWSER}"
            )
        });
    }
    let mut safari_default = None;
    if let Some(browser) = default_https_browser() {
        if browser.kind == BrowserKind::Safari {
            // Safari has no headless/preload/network interception. Prefer an
            // installed Chrome/Firefox when both exist; keep Safari as last
            // resort on Macs that only have Safari.
            safari_default = Some(browser);
        } else {
            return Ok(Some(browser));
        }
    }
    let mut candidates = vec![
        PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"),
        PathBuf::from("/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"),
        PathBuf::from("/Applications/Brave Browser.app/Contents/MacOS/Brave Browser"),
        PathBuf::from("/Applications/Helium.app/Contents/MacOS/Helium"),
        PathBuf::from("/Applications/Chromium.app/Contents/MacOS/Chromium"),
        PathBuf::from("/Applications/Firefox.app/Contents/MacOS/firefox"),
        PathBuf::from("/Applications/LibreWolf.app/Contents/MacOS/librewolf"),
        PathBuf::from("/Applications/Waterfox.app/Contents/MacOS/waterfox"),
        PathBuf::from("/Applications/Safari.app/Contents/MacOS/Safari"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        for name in [
            "Google Chrome",
            "Microsoft Edge",
            "Brave Browser",
            "Helium",
            "Chromium",
            "Firefox",
            "LibreWolf",
            "Waterfox",
            "Safari",
        ] {
            let macos =
                PathBuf::from(&home).join(format!("Applications/{name}.app/Contents/MacOS"));
            for binary in [
                name,
                "firefox",
                "librewolf",
                "waterfox",
                "Google Chrome",
                "Microsoft Edge",
                "Brave Browser",
                "Helium",
                "Chromium",
                "Safari",
            ] {
                candidates.push(macos.join(binary));
            }
        }
    }
    for root in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"] {
        if let Some(root) = std::env::var_os(root) {
            for name in [
                "Google/Chrome/Application/chrome.exe",
                "Microsoft/Edge/Application/msedge.exe",
                "BraveSoftware/Brave-Browser/Application/brave.exe",
                "Mozilla Firefox/firefox.exe",
                "LibreWolf/librewolf.exe",
                "Waterfox/waterfox.exe",
            ] {
                candidates.push(PathBuf::from(&root).join(name));
            }
        }
    }
    for fixed in ["/usr/lib/firefox/firefox", "/usr/lib64/firefox/firefox"] {
        candidates.push(PathBuf::from(fixed));
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for path in std::env::split_paths(&paths) {
            for name in [
                "helium-browser",
                "helium",
                "chromium",
                "chromium-browser",
                "google-chrome",
                "google-chrome-stable",
                "brave-browser",
                "vivaldi",
                "microsoft-edge",
                "microsoft-edge-stable",
                "chrome.exe",
                "msedge.exe",
                "brave.exe",
                "firefox",
                "firefox-esr",
                "firefox-bin",
                "librewolf",
                "waterfox",
                "zen",
                "zen-browser",
                "floorp",
                "org.mozilla.firefox",
            ] {
                candidates.push(path.join(name));
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            for dir in [".local/share/flatpak/exports/bin", ".local/bin"] {
                let base = PathBuf::from(&home).join(dir);
                for name in [
                    "org.mozilla.firefox",
                    "org.chromium.Chromium",
                    "com.google.Chrome",
                    "org.mozilla.firefox.desktop",
                ] {
                    candidates.push(base.join(name));
                }
            }
        }
        for dir in ["/var/lib/flatpak/exports/bin", "/snap/bin"] {
            for name in [
                "org.mozilla.firefox",
                "org.chromium.Chromium",
                "com.google.Chrome",
                "firefox",
            ] {
                candidates.push(PathBuf::from(dir).join(name));
            }
        }
    }
    if let Some(browser) = candidates.into_iter().find_map(browser_at) {
        return Ok(Some(browser));
    }
    // Safari automation is only usable when Apple's safaridriver is present.
    #[cfg(target_os = "macos")]
    if Path::new("/usr/bin/safaridriver").is_file() {
        if let Some(browser) = safari_default.or_else(|| {
            browser_at(PathBuf::from(
                "/Applications/Safari.app/Contents/MacOS/Safari",
            ))
        }) {
            return Ok(Some(browser));
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = safari_default;
    Ok(None)
}

pub(super) fn executable() -> Result<BrowserExecutable, String> {
    system_browser()?.ok_or_else(|| NO_BROWSER.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_accepts_chromium_firefox_and_safari_only() {
        assert_eq!(
            browser_kind(Path::new("/usr/bin/helium-browser")),
            Some(BrowserKind::Chromium)
        );
        assert_eq!(
            browser_kind(Path::new(
                r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"
            )),
            Some(BrowserKind::Chromium)
        );
        assert_eq!(
            browser_kind(Path::new(
                "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
            )),
            Some(BrowserKind::Chromium)
        );
        assert_eq!(
            browser_kind(Path::new("/usr/bin/firefox")),
            Some(BrowserKind::Firefox)
        );
        assert_eq!(
            browser_kind(Path::new("/usr/bin/librewolf")),
            Some(BrowserKind::Firefox)
        );
        assert_eq!(
            browser_kind(Path::new("/Applications/Safari.app/Contents/MacOS/Safari")),
            Some(BrowserKind::Safari)
        );
        assert_eq!(browser_kind(Path::new("/usr/bin/epiphany")), None);
        assert_eq!(
            parse_desktop_exec("[Desktop Entry]\nName=Browser\nExec=helium-browser %U\n"),
            Some("helium-browser".into())
        );
        assert_eq!(
            parse_desktop_exec("Exec=firefox %u\n"),
            Some("firefox".into())
        );
        assert_eq!(
            parse_desktop_exec("Exec=\"/opt/helium-browser-bin/helium-wrapper\" %U\n"),
            Some("/opt/helium-browser-bin/helium-wrapper".into())
        );
        assert_eq!(
            parse_desktop_exec("Name=Browser\nExec=omarchy-launch-browser %U\n"),
            Some("omarchy-launch-browser".into())
        );
        assert_eq!(
            parse_reg_sz("    ProgId    REG_SZ    ChromeHTML\r\n"),
            Some("ChromeHTML".into())
        );
        assert_eq!(
            split_command(
                r#""C:\Program Files\Google\Chrome\Application\chrome.exe" --single-argument %1"#
            ),
            Some(r"C:\Program Files\Google\Chrome\Application\chrome.exe".into())
        );
        if let Some(browser) = default_https_browser() {
            assert!(browser.path.is_file(), "{:?}", browser.path);
        }
    }
}
