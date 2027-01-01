//! Account-owned storage, exclusive access and session-cookie checkpoints.
use super::{Browser, Service, RECONNECT};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub(super) const PREFIX: &str = "browser-profile:";
const MOBILE_LOGIN: &str =
    "/intr/Module/Identification/Login/Mobile/LoginMobile.aspx?typeUtilisateur=Etudiant";

pub fn is_profile(token: &str) -> bool {
    token.starts_with(PREFIX)
}

pub(super) fn profile_path(token: &str) -> Result<PathBuf, String> {
    let id = token
        .strip_prefix(PREFIX)
        .ok_or("Invalid browser profile.")?;
    if id.len() != 32 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Invalid browser profile.".into());
    }
    #[cfg(not(test))]
    let root = crate::paths::layout().browsers_dir();
    #[cfg(test)]
    let root = crate::config::tests::override_config_path()
        .ok_or("Invalid browser profile.")?
        .with_extension("browsers");
    Ok(root.join(id))
}

pub(super) fn private_dir(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

pub(super) fn save(path: &Path, value: &impl Serialize) -> Result<(), String> {
    // These files are inside an owner-only directory and protected by the profile lock.
    let tmp = path.with_extension("tmp");
    let bytes = serde_json::to_vec(value).map_err(|_| "Cannot encode browser state.")?;
    fs::write(&tmp, bytes).map_err(|_| "Cannot save browser state.")?;
    #[cfg(windows)]
    if path.exists() {
        fs::remove_file(path).map_err(|_| "Cannot replace browser state.")?;
    }
    fs::rename(tmp, path).map_err(|_| "Cannot replace browser state.".into())
}

#[derive(Serialize, Deserialize)]
pub(super) struct Profile {
    pub(super) service: Service,
    pub(super) origin: String,
    pub(super) home: String,
    pub(super) mobile: Value,
    #[serde(default)]
    pub(super) identity: Option<String>,
    #[serde(default)]
    pub(super) storage: BTreeMap<String, String>,
    /// Service-specific session snapshot (Pronote protocol state).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) session: Option<Value>,
}

pub(super) fn wait_for_profile(
    lock: &File,
    cancelled: &AtomicBool,
    timeout: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    loop {
        if cancelled.load(Ordering::SeqCst) {
            return Err("Browser sign-in cancelled.".into());
        }
        match lock.try_lock_exclusive() {
            Ok(()) => return Ok(()),
            Err(error) if error.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {}
            Err(_) => {
                return Err("Cannot lock browser profile. Check its storage permissions.".into())
            }
        }
        if Instant::now() >= deadline {
            return Err("This account's browser is still busy after waiting. Finish its sign-in or wait for the current tool, then try again.".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Keep the returned lock alive until the child has exited.
pub(super) fn open(
    token: &str,
    service: Service,
    origin: &str,
    visible: bool,
    cancelled: &AtomicBool,
) -> Result<(PathBuf, File, Profile), String> {
    let dir = profile_path(token)?;
    private_dir(dir.parent().unwrap()).map_err(|_| "Cannot create browser storage.")?;
    private_dir(&dir).map_err(|_| "Cannot create browser profile.")?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("profile.lock"))
        .map_err(|_| "Cannot lock browser profile.")?;
    // A normal tool can take longer than 30s (startup + school request).
    // Queue behind it without launching another Chrome. Keep a deadline so
    // an abandoned interactive sign-in cannot block all callers forever.
    wait_for_profile(&lock, cancelled, Duration::from_secs(120))?;
    let metadata = dir.join("session.json");
    let profile = if metadata.exists() {
        let profile: Profile = serde_json::from_slice(
            &fs::read(&metadata).map_err(|_| "Cannot read browser profile.")?,
        )
        .map_err(|_| "Browser profile is invalid; reconnect using a new account.")?;
        if profile.service != service || profile.origin != origin {
            return Err("Browser profile belongs to another site or service.".into());
        }
        profile
    } else if visible {
        let profile = Profile {
            service,
            origin: origin.into(),
            home: format!(
                "{origin}{}",
                match service {
                    Service::Omnivox => MOBILE_LOGIN,
                    Service::Canvas => "/login/canvas",
                    Service::Brightspace => "/d2l/home",
                    Service::Moodle => "/", // SSO navigates directly to launch.php.
                    Service::EcoleDirecte => "/login",
                    Service::Pronote => "/pronote/eleve.html",
                }
            ),
            mobile: json!({"device":crate::config::random_hex(20),"code":"","info":{}}),
            identity: None,
            storage: BTreeMap::new(),
            session: None,
        };
        save(&metadata, &profile)?;
        profile
    } else {
        return Err(RECONNECT.into());
    };
    Ok((dir, lock, profile))
}

impl Browser {
    pub(super) fn restore_cookies(&mut self) -> Result<(), String> {
        // Chrome and Firefox discard session-only cookies on a clean exit.
        // Restore those explicitly; persistent cookies remain in the profile.
        // Safari automation starts from a clean session, so it restores all
        // cookies and the saved localStorage entries.
        let cookies = match fs::read(self.dir.join("cookies.json")) {
            Ok(bytes) => serde_json::from_slice::<Vec<Value>>(&bytes)
                .map_err(|_| "Invalid saved browser cookies.")?,
            Err(_) => Vec::new(),
        };
        if self.kind == super::discovery::BrowserKind::Safari {
            let origin = self.profile.origin.clone();
            let storage = self.profile.storage.clone();
            self.safari_restore(&origin, &cookies, &storage)?;
        } else if !cookies.is_empty() {
            self.call("Network.setCookies", json!({"cookies":cookies}))?;
        }
        Ok(())
    }

    pub(super) fn checkpoint(&mut self) -> Result<(), String> {
        if self.kind == super::discovery::BrowserKind::Safari {
            self.profile.storage = self.safari_storage();
        }
        let result = self.call("Network.getAllCookies", json!({}))?;
        let cookies: Vec<Value> = result["cookies"]
            .as_array()
            .ok_or("Cannot save browser cookies.")?
            .iter()
            .filter(|c| c["session"] == true && c.get("partitionKey").is_none())
            .map(|c| {
                let mut out = serde_json::Map::new();
                for key in [
                    "name", "value", "domain", "path", "secure", "httpOnly", "sameSite",
                ] {
                    if let Some(value) = c.get(key) {
                        out.insert(key.into(), value.clone());
                    }
                }
                Value::Object(out)
            })
            .collect();
        save(&self.dir.join("cookies.json"), &cookies)?;
        save(&self.dir.join("session.json"), &self.profile)
    }
}

/// Read and update a service session snapshot while holding the profile lock.
pub(crate) fn with_saved_session<T>(
    token: &str,
    service: Service,
    action: impl FnOnce(&mut Value) -> Result<T, String>,
) -> Result<T, String> {
    if !is_profile(token) {
        return Err("This account has no saved browser session. Reconnect it in the app.".into());
    }
    let dir = profile_path(token)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join("profile.lock"))
        .map_err(|_| "Cannot open browser profile lock.")?;
    lock.lock_exclusive()
        .map_err(|_| "Browser profile is busy. Wait for the current operation, then try again.")?;
    let bytes = fs::read(dir.join("session.json"))
        .map_err(|_| "Browser profile is missing. Reconnect this account in the app.")?;
    let mut profile: Profile = serde_json::from_slice(&bytes)
        .map_err(|_| "Browser profile is invalid; reconnect this account.")?;
    if profile.service != service {
        return Err("Browser profile belongs to another service.".into());
    }
    let session = profile
        .session
        .as_mut()
        .ok_or("Saved browser session is unavailable. Reconnect this account in the app.")?;
    let result = action(session)?;
    save(&dir.join("session.json"), &profile)?;
    Ok(result)
}

pub fn remove(token: &str) -> Result<(), String> {
    if !is_profile(token) {
        return Ok(());
    }
    let dir = profile_path(token)?;
    if !dir.exists() {
        return Ok(());
    }
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join("profile.lock"))
        .map_err(|_| "Cannot open browser profile lock.")?;
    lock.try_lock_exclusive().map_err(|_| {
        "Browser is busy. Close sign-in or wait for the current tool, then disconnect again."
    })?;
    // Windows cannot remove an open lock file. Keep that tiny file and directory.
    for entry in fs::read_dir(&dir).map_err(|_| "Cannot clear browser profile.")? {
        let entry = entry.map_err(|_| "Cannot clear browser profile.")?;
        if entry.file_name() == "profile.lock" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        }
        .map_err(|_| "Cannot clear browser profile.")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn profile_wait_serializes_callers_and_can_be_cancelled_or_expire() {
        crate::config::tests::with_temp_config(|| {
            let path = crate::config::config_path().with_extension("profile-lock-test");
            let first = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(&path)
                .unwrap();
            first.lock_exclusive().unwrap();
            let second = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&path)
                .unwrap();
            let (tx, rx) = mpsc::channel();
            let worker = std::thread::spawn(move || {
                let result =
                    wait_for_profile(&second, &AtomicBool::new(false), Duration::from_secs(2));
                tx.send(result).unwrap();
            });
            assert!(rx.recv_timeout(Duration::from_millis(80)).is_err());
            drop(first);
            assert!(rx.recv_timeout(Duration::from_secs(2)).unwrap().is_ok());
            worker.join().unwrap();

            let owner = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&path)
                .unwrap();
            owner.lock_exclusive().unwrap();
            let waiting = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&path)
                .unwrap();
            let start = Instant::now();
            assert!(
                wait_for_profile(&waiting, &AtomicBool::new(true), Duration::from_secs(120))
                    .unwrap_err()
                    .contains("cancelled")
            );
            assert!(start.elapsed() < Duration::from_secs(1));
            assert!(
                wait_for_profile(&waiting, &AtomicBool::new(false), Duration::from_millis(20))
                    .unwrap_err()
                    .contains("busy")
            );
        });
    }

    #[test]
    fn profile_ids_cannot_escape_account_storage() {
        for token in [
            "browser-profile:../secret",
            "browser-profile:/etc/passwd",
            "browser-profile:",
            "cookie",
        ] {
            assert!(profile_path(token).is_err());
        }
        crate::config::tests::with_temp_config(|| {
            let a = profile_path(&format!("{PREFIX}{}", "a".repeat(32))).unwrap();
            let b = profile_path(&format!("{PREFIX}{}", "b".repeat(32))).unwrap();
            assert_ne!(a, b);
            assert_eq!(a.parent(), b.parent());
        });
    }
}
