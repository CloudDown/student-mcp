use getrandom::getrandom;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use url::Url;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_PORT: u16 = 8420;
pub const DEFAULT_RELAY_HOST: &str = "relay.student-mcp.win";
pub const DEFAULT_RELAY_PORT: u16 = 2222;
pub const DEFAULT_RELAY_DOMAIN: &str = "student-mcp.win";
pub const MAX_PERSONAL_INSTRUCTIONS: usize = 2000;

/// Validate and normalize one preference shared by every account. The limit
/// counts UTF-16 code units so the local UI and the server agree on emoji.
pub fn normalize_personal_instructions(input: &str) -> Result<Option<String>, String> {
    let text = input.replace("\r\n", "\n").replace('\r', "\n");
    if text
        .chars()
        .any(|ch| ch.is_control() && ch != '\n' && ch != '\t')
    {
        return Err(
            "Personal instructions cannot contain control characters other than line breaks and tabs."
                .into(),
        );
    }
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if text.encode_utf16().count() > MAX_PERSONAL_INSTRUCTIONS {
        return Err(format!(
            "Personal instructions must be at most {MAX_PERSONAL_INSTRUCTIONS} characters."
        ));
    }
    Ok(Some(text.to_string()))
}
static SAVE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

// Keep this file in place: unlinking it would let two processes lock different inodes.
fn lock_config() -> std::io::Result<std::fs::File> {
    #[cfg(test)]
    let path = config_path().with_extension("lock");
    #[cfg(not(test))]
    let path = crate::paths::layout().lock();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(path)?;
    fs2::FileExt::lock_exclusive(&file)?;
    Ok(file)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GatewaySettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_enabled: Option<bool>,
    /// SSH endpoint of the public relay; defaults to the project relay.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay_host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay_port: Option<u16>,
    /// Public suffix under which the relay derives stable user hostnames.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay_domain: Option<String>,
}

impl GatewaySettings {
    pub fn public_enabled(&self) -> bool {
        self.public_enabled.unwrap_or(true)
    }

    pub fn local_enabled(&self) -> bool {
        self.local_enabled.unwrap_or(true)
    }

    pub fn relay_host(&self) -> &str {
        self.relay_host
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(DEFAULT_RELAY_HOST)
    }

    pub fn relay_port(&self) -> u16 {
        self.relay_port.unwrap_or(DEFAULT_RELAY_PORT)
    }

    pub fn relay_domain(&self) -> &str {
        self.relay_domain
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(DEFAULT_RELAY_DOMAIN)
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MoodleSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

// Never include the web-service token when debugging settings.
impl std::fmt::Debug for MoodleSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MoodleSettings")
            .field("url", &self.url)
            .field("token", &self.token.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OmnivoxSettings {
    pub url: Option<String>,
    pub token: Option<String>,
    /// Mobile app device id used to rebuild the `OVX` user agent.
    pub device_id: Option<String>,
    /// Mobile session auth hash returned by /Mobl/App/Initialisation.
    pub auth_hash: Option<String>,
}

// Never include access keys when debugging settings.
impl std::fmt::Debug for OmnivoxSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OmnivoxSettings")
            .field("url", &self.url)
            .field("token", &"[redacted]")
            .field("device_id", &self.device_id)
            .field("auth_hash", &"[redacted]")
            .finish()
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BrightspaceSettings {
    pub url: Option<String>,
    pub token: Option<String>,
}

// Never include access tokens when debugging settings.
impl std::fmt::Debug for BrightspaceSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BrightspaceSettings")
            .field("url", &self.url)
            .field("token", &"[redacted]")
            .finish()
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CanvasSettings {
    pub url: Option<String>,
    pub token: Option<String>,
}

impl std::fmt::Debug for CanvasSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CanvasSettings")
            .field("url", &self.url)
            .field("token", &"[redacted]")
            .finish()
    }
}

#[derive(Clone)]
pub struct CanvasConfig {
    pub base_url: String,
    pub token: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EcoleDirecteSettings {
    pub url: Option<String>,
    pub token: Option<String>,
}

impl std::fmt::Debug for EcoleDirecteSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EcoleDirecteSettings")
            .field("url", &self.url)
            .field("token", &self.token.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PronoteSettings {
    pub url: Option<String>,
    pub token: Option<String>,
}

impl std::fmt::Debug for PronoteSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PronoteSettings")
            .field("url", &self.url)
            .field("token", &self.token.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

#[derive(Clone)]
pub struct EcoleDirecteConfig {
    pub base_url: String,
    pub token: String,
}

#[derive(Clone)]
pub struct PronoteConfig {
    pub base_url: String,
    pub token: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResourcePreferences {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_document_mib: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_mib: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_heavy_reads: Option<u8>,
}

impl ResourcePreferences {
    pub fn is_default(&self) -> bool {
        self.max_document_mib.is_none()
            && self.cache_mib.is_none()
            && self.max_heavy_reads.is_none()
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct MoodleProfile {
    token: String,
    binding: [u8; 32],
}

impl std::fmt::Debug for MoodleProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[private browser session]")
    }
}

/// Only the local setup page needs this checkpoint. No account data or link is stored in it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Onboarding {
    #[serde(default)]
    pub deferred: bool,
    #[serde(flatten)]
    pub step: OnboardingStep,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub(crate) enum OnboardingStep {
    #[default]
    Choose,
    Web {
        assistant: String,
    },
    Local,
    TryWeb {
        assistant: String,
    },
    TryLocal {
        assistant: String,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub gateway: GatewaySettings,
    pub moodle: Option<MoodleSettings>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub(crate) moodle_profiles: std::collections::BTreeMap<String, MoodleProfile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omnivox: Option<OmnivoxSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brightspace: Option<BrightspaceSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canvas: Option<CanvasSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ecoledirecte: Option<EcoleDirecteSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pronote: Option<PronoteSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    /// Language selected in the local settings interface.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Absent on existing installations and once setup is complete.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) onboarding: Option<Onboarding>,
    /// Optional personal preferences shared by all accounts and services.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub personal_instructions: Option<String>,
    /// Temporary `/s/` file-link lifetime in hours. Default 24; clamped to 1–168.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_ttl_hours: Option<u64>,
    /// Explicit document limits. Omitted fields follow the machine's automatic profile.
    #[serde(default, skip_serializing_if = "ResourcePreferences::is_default")]
    pub resources: ResourcePreferences,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accounts: Vec<Account>,
    /// Connected services can be temporarily hidden from MCP without deleting credentials.
    /// Legacy: on load, expanded into `disabled_accounts` for every account of that service.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disabled_services: Vec<String>,
    /// Accounts hidden from assistants, keyed by `service/id` (including legacy accounts).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disabled_accounts: Vec<String>,
    /// User-chosen profile labels, keyed by service/account ID (including legacy accounts).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub account_names: std::collections::BTreeMap<String, String>,
    #[serde(skip)]
    pub account_scope: Option<(String, String)>,
    /// Set when the file on disk could not be read or parsed. Saves refuse to
    /// replace that file, so a bad edit cannot wipe stored credentials.
    #[serde(skip)]
    pub config_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub service: String,
    pub moodle: Option<MoodleSettings>,
    pub omnivox: Option<OmnivoxSettings>,
    pub brightspace: Option<BrightspaceSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canvas: Option<CanvasSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ecoledirecte: Option<EcoleDirecteSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pronote: Option<PronoteSettings>,
}

#[derive(Debug, Clone)]
pub struct Gateway {
    pub port: u16,
    pub token: String,
}

#[derive(Debug, Clone)]
pub struct MoodleConfig {
    pub base_url: String,
    pub token: String,
}

#[derive(Clone)]
pub struct OmnivoxConfig {
    pub base_url: String,
    pub token: String,
    pub device_id: Option<String>,
    pub auth_hash: Option<String>,
}

#[derive(Clone)]
pub struct BrightspaceConfig {
    pub base_url: String,
    pub token: String,
}

impl Settings {
    pub fn personal_instructions(&self) -> Option<String> {
        normalize_personal_instructions(self.personal_instructions.as_deref()?)
            .ok()
            .flatten()
    }

    pub fn set_personal_instructions(input: &str) -> Result<Self, String> {
        let value = normalize_personal_instructions(input)?;
        Self::update(move |settings| settings.personal_instructions = value)
            .map_err(|error| error.to_string())
    }

    pub fn link_ttl_seconds(&self) -> u64 {
        self.link_ttl_hours.unwrap_or(24).clamp(1, 168) * 60 * 60
    }

    pub fn account_list(&self, service: &str) -> Vec<(String, String)> {
        let mut list = Vec::new();
        let url = match service {
            "moodle" => self.moodle().map(|c| c.base_url),
            "omnivox" => self.omnivox().map(|c| c.base_url),
            "brightspace" => self.brightspace().map(|c| c.base_url),
            "canvas" => self.canvas().map(|c| c.base_url),
            "ecoledirecte" => self.ecoledirecte().map(|c| c.base_url),
            "pronote" => self.pronote().map(|c| c.base_url),
            _ => None,
        };
        if let Some(url) = url {
            list.push((service.to_string(), url));
        }
        for account in &self.accounts {
            if account.service == service {
                let url = match service {
                    "moodle" => account.moodle.as_ref().and_then(|c| c.url.clone()),
                    "omnivox" => account.omnivox.as_ref().and_then(|c| c.url.clone()),
                    "brightspace" => account.brightspace.as_ref().and_then(|c| c.url.clone()),
                    "canvas" => account.canvas.as_ref().and_then(|c| c.url.clone()),
                    "ecoledirecte" => account.ecoledirecte.as_ref().and_then(|c| c.url.clone()),
                    "pronote" => account.pronote.as_ref().and_then(|c| c.url.clone()),
                    _ => None,
                };
                if let Some(url) = url {
                    list.push((account.id.clone(), url));
                }
            }
        }
        list
    }

    fn has_accounts(&self) -> bool {
        [
            "moodle",
            "omnivox",
            "brightspace",
            "canvas",
            "ecoledirecte",
            "pronote",
        ]
        .iter()
        .any(|service| !self.account_list(service).is_empty())
    }

    fn moodle_binding(&self) -> Option<(String, [u8; 32])> {
        use sha2::{Digest, Sha256};
        let config = self.moodle()?;
        let id = self
            .account_scope
            .as_ref()
            .map_or("moodle", |(_, id)| id.as_str());
        let hash = Sha256::digest(serde_json::to_vec(&(id, config.base_url, config.token)).ok()?);
        Some((id.into(), hash.into()))
    }

    pub(crate) fn moodle_profile(&self) -> Option<&str> {
        let (id, binding) = self.moodle_binding()?;
        self.moodle_profiles
            .get(&id)
            .filter(|saved| saved.binding == binding)
            .map(|saved| saved.token.as_str())
    }

    pub(crate) fn set_moodle_profile(&mut self, token: Option<String>) {
        if let Some((id, binding)) = self.moodle_binding() {
            if let Some(token) = token {
                self.moodle_profiles
                    .insert(id, MoodleProfile { token, binding });
            } else {
                self.moodle_profiles.remove(&id);
            }
        }
    }

    pub fn for_account(&self, service: &str, id: &str) -> Self {
        let mut scoped = self.clone();
        if id != service {
            let account = self
                .accounts
                .iter()
                .find(|a| a.id == id && a.service == service);
            match service {
                "moodle" => scoped.moodle = account.and_then(|a| a.moodle.clone()),
                "omnivox" => scoped.omnivox = account.and_then(|a| a.omnivox.clone()),
                "brightspace" => scoped.brightspace = account.and_then(|a| a.brightspace.clone()),
                "canvas" => scoped.canvas = account.and_then(|a| a.canvas.clone()),
                "ecoledirecte" => {
                    scoped.ecoledirecte = account.and_then(|a| a.ecoledirecte.clone())
                }
                "pronote" => scoped.pronote = account.and_then(|a| a.pronote.clone()),
                _ => {}
            }
        }
        scoped.account_scope = Some((service.into(), id.into()));
        scoped
    }

    pub fn account_name(&self, service: &str, id: &str) -> Option<&str> {
        self.account_names
            .get(&format!("{service}/{id}"))
            .map(String::as_str)
    }

    /// Rename only metadata in the latest config; never replace credentials from a stale view.
    pub fn rename_account(service: &str, id: &str, name: &str) -> Result<Self, String> {
        let name = name.trim();
        if name.chars().count() > 80 || name.chars().any(char::is_control) {
            return Err(
                "Use an account name of at most 80 characters, without control characters.".into(),
            );
        }
        let _guard = SAVE_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        let _file_guard = lock_config().map_err(|error| error.to_string())?;
        let mut settings = Self::load();
        if let Some(error) = &settings.config_error {
            return Err(error.clone());
        }
        if !settings
            .account_list(service)
            .iter()
            .any(|(known, _)| known == id)
        {
            return Err("Unknown account. Connect it before renaming its profile.".into());
        }
        let key = format!("{service}/{id}");
        if name.is_empty() {
            settings.account_names.remove(&key);
        } else {
            settings.account_names.insert(key, name.to_string());
        }
        settings
            .save_unlocked()
            .map_err(|error| error.to_string())?;
        Ok(settings)
    }

    /// Apply a confirmed resource proposal to the latest root config without
    /// replacing credentials or other concurrent changes.
    pub fn apply_resources(
        expected: ResourcePreferences,
        proposed: ResourcePreferences,
    ) -> Result<Self, String> {
        let _guard = SAVE_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        let _file_guard = lock_config().map_err(|error| error.to_string())?;
        let mut settings = Self::load();
        if let Some(error) = &settings.config_error {
            return Err(error.clone());
        }
        if settings.resources != expected {
            return Err(
                "Document limits changed after this proposal was created. Nothing changed; propose the change again."
                    .into(),
            );
        }
        settings.resources = proposed;
        settings
            .save_unlocked()
            .map_err(|error| format!("Cannot save document limits: {error}"))?;
        Ok(settings)
    }

    fn expand_disabled_services(&mut self) {
        if self.disabled_services.is_empty() {
            return;
        }
        let services = std::mem::take(&mut self.disabled_services);
        for service in services {
            for (id, _) in self.account_list(&service) {
                let key = format!("{service}/{id}");
                if !self.disabled_accounts.iter().any(|known| known == &key) {
                    self.disabled_accounts.push(key);
                }
            }
        }
    }

    pub fn load() -> Self {
        let path = config_path();
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(error) => {
                return Self {
                    config_error: Some(format!(
                        "Cannot read {}. It was left unchanged. {error}",
                        path.display()
                    )),
                    ..Self::default()
                };
            }
        };
        if text.trim().is_empty() {
            return Self::default();
        }
        match serde_json::from_str::<Self>(&text) {
            Ok(mut settings) => {
                settings.expand_disabled_services();
                settings
            }
            Err(error) => Self {
                config_error: Some(format!(
                    "Configuration file is not valid JSON and was left unchanged ({}): {error}",
                    path.display()
                )),
                ..Self::default()
            },
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let _guard = SAVE_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        let _file_guard = lock_config()?;
        self.save_unlocked()
    }

    /// Apply a small change to the latest root state, under the same lock as saves.
    pub fn update(edit: impl FnOnce(&mut Self)) -> std::io::Result<Self> {
        let _guard = SAVE_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        let _file_guard = lock_config()?;
        let mut settings = Self::load();
        edit(&mut settings);
        settings.save_unlocked()?;
        Ok(settings)
    }

    /// Persist only this service/account; a login must not overwrite UI preferences
    /// or credentials saved by another worker while the network request was running.
    pub fn save_service(&self, service: &str) -> std::io::Result<()> {
        let mut scoped = self.clone();
        if scoped.account_scope.is_none() {
            scoped.account_scope = Some((service.into(), service.into()));
        }
        scoped.save()
    }

    fn save_unlocked(&self) -> std::io::Result<()> {
        if let Some(message) = &self.config_error {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                message.clone(),
            ));
        }
        if let Some((service, id)) = &self.account_scope {
            let mut root = Self::load();
            if let Some(message) = root.config_error {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    message,
                ));
            }
            let had_accounts = root.has_accounts();
            if service == "moodle" {
                root.moodle_profiles.remove(id);
                if self.moodle_profile().is_some() {
                    root.moodle_profiles
                        .insert(id.clone(), self.moodle_profiles[id].clone());
                }
            }
            if id == service {
                match service.as_str() {
                    "moodle" => root.moodle = self.moodle.clone(),
                    "omnivox" => root.omnivox = self.omnivox.clone(),
                    "brightspace" => root.brightspace = self.brightspace.clone(),
                    "canvas" => root.canvas = self.canvas.clone(),
                    "ecoledirecte" => root.ecoledirecte = self.ecoledirecte.clone(),
                    "pronote" => root.pronote = self.pronote.clone(),
                    _ => {}
                }
            } else {
                root.accounts
                    .retain(|account| !(account.id == *id && account.service == *service));
                let account = Account {
                    id: id.clone(),
                    service: service.clone(),
                    moodle: (service == "moodle").then(|| self.moodle.clone()).flatten(),
                    omnivox: (service == "omnivox")
                        .then(|| self.omnivox.clone())
                        .flatten(),
                    brightspace: (service == "brightspace")
                        .then(|| self.brightspace.clone())
                        .flatten(),
                    canvas: (service == "canvas").then(|| self.canvas.clone()).flatten(),
                    ecoledirecte: (service == "ecoledirecte")
                        .then(|| self.ecoledirecte.clone())
                        .flatten(),
                    pronote: (service == "pronote")
                        .then(|| self.pronote.clone())
                        .flatten(),
                };
                if account.moodle.is_some()
                    || account.omnivox.is_some()
                    || account.brightspace.is_some()
                    || account.canvas.is_some()
                    || account.ecoledirecte.is_some()
                    || account.pronote.is_some()
                {
                    root.accounts.push(account);
                }
            }
            if !root
                .account_list(service)
                .iter()
                .any(|(known, _)| known == id)
            {
                let key = format!("{service}/{id}");
                root.account_names.remove(&key);
                root.disabled_accounts.retain(|known| known != &key);
            }
            // Browser sign-in, manual sign-in and MFA all commit the account here.
            // Keep the checkpoint in the same write even if the tab closed during login.
            if !root.has_accounts() {
                root.onboarding = None;
            } else if !had_accounts {
                root.onboarding = Some(Onboarding::default());
            }
            return root.save_unlocked();
        }
        let path = config_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|error| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, error.to_string())
        })? + "\n";
        write_private(&path, text.as_bytes())
    }

    /// Gateway settings. The public token is generated once and stored on the
    /// root config, including when this view is scoped to one account.
    /// A config that failed to load is never replaced.
    pub fn gateway(&self) -> Gateway {
        let port = self.gateway.port.unwrap_or(DEFAULT_PORT);
        if self.config_error.is_some() {
            return Gateway {
                port,
                token: String::new(),
            };
        }
        if let Some(token) = self.gateway.token.clone().filter(|token| !token.is_empty()) {
            return Gateway { port, token };
        }
        let _guard = SAVE_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        let Ok(_file_guard) = lock_config() else {
            return Gateway {
                port,
                token: String::new(),
            };
        };
        let mut root = Self::load();
        root.account_scope = None;
        let port = root.gateway.port.unwrap_or(port);
        if root.config_error.is_some() {
            return Gateway {
                port,
                token: String::new(),
            };
        }
        if let Some(token) = root.gateway.token.clone().filter(|token| !token.is_empty()) {
            return Gateway { port, token };
        }
        let generated = random_hex(24);
        root.gateway.token = Some(generated.clone());
        if root.save_unlocked().is_ok() {
            return Gateway {
                port,
                token: generated,
            };
        }
        if let Some(token) = Self::load().gateway.token.filter(|token| !token.is_empty()) {
            return Gateway { port, token };
        }
        Gateway {
            port,
            token: generated,
        }
    }

    pub fn moodle(&self) -> Option<MoodleConfig> {
        let moodle = self.moodle.as_ref()?;
        let base_url = moodle.url.clone()?.trim().to_string();
        let token = moodle.token.clone()?.trim().to_string();
        if base_url.is_empty() || token.is_empty() {
            return None;
        }
        Some(MoodleConfig {
            base_url: normalize_moodle_url(&base_url).ok()?,
            token,
        })
    }

    pub fn disable(&mut self, service: &str) {
        match service {
            "moodle" => self.moodle = None,
            "omnivox" => self.omnivox = None,
            "brightspace" => self.brightspace = None,
            "canvas" => self.canvas = None,
            "ecoledirecte" => self.ecoledirecte = None,
            "pronote" => self.pronote = None,
            _ => {}
        }
    }

    fn account_key(service: &str, id: &str) -> String {
        format!("{service}/{id}")
    }

    pub fn account_enabled(&self, service: &str, id: &str) -> bool {
        if self
            .disabled_services
            .iter()
            .any(|disabled| disabled == service)
        {
            return false;
        }
        let key = Self::account_key(service, id);
        !self.disabled_accounts.iter().any(|known| known == &key)
    }

    pub fn enabled_account_list(&self, service: &str) -> Vec<(String, String)> {
        self.account_list(service)
            .into_iter()
            .filter(|(id, _)| self.account_enabled(service, id))
            .collect()
    }

    /// True when at least one account of this platform is available to assistants.
    pub fn service_enabled(&self, service: &str) -> bool {
        !self.enabled_account_list(service).is_empty()
    }

    /// Persist one account's availability without touching saved credentials.
    pub fn set_account_enabled(service: &str, id: &str, enabled: bool) -> Result<Self, String> {
        if ![
            "moodle",
            "omnivox",
            "brightspace",
            "canvas",
            "ecoledirecte",
            "pronote",
        ]
        .contains(&service)
        {
            return Err("Unknown service".into());
        }
        Self::update(|settings| {
            settings.expand_disabled_services();
            let key = Self::account_key(service, id);
            if enabled {
                settings.disabled_accounts.retain(|known| known != &key);
            } else if !settings.disabled_accounts.iter().any(|known| known == &key) {
                settings.disabled_accounts.push(key);
            }
        })
        .map_err(|error| error.to_string())
    }

    pub fn services_active(&self) -> Vec<String> {
        [
            "moodle",
            "omnivox",
            "brightspace",
            "canvas",
            "ecoledirecte",
            "pronote",
        ]
        .into_iter()
        .filter(|id| self.service_enabled(id))
        .map(str::to_string)
        .collect()
    }

    pub fn omnivox(&self) -> Option<OmnivoxConfig> {
        let saved = self.omnivox.as_ref()?;
        let token = saved.token.as_deref()?.trim();
        if token.is_empty() {
            return None;
        }
        let base_url = normalize_omnivox_url(saved.url.as_deref()?).ok()?;
        if !is_omnivox_host(&base_url) && token.chars().any(char::is_whitespace) {
            return None;
        }
        Some(OmnivoxConfig {
            base_url,
            token: token.to_string(),
            device_id: saved
                .device_id
                .as_deref()
                .map(str::trim)
                .filter(|id| valid_device_id(id))
                .map(str::to_string),
            auth_hash: saved
                .auth_hash
                .as_deref()
                .map(str::trim)
                .filter(|hash| !hash.is_empty() && hash.len() <= 256)
                .filter(|hash| hash.bytes().all(|byte| byte.is_ascii_graphic()))
                .map(str::to_string),
        })
    }

    pub fn brightspace(&self) -> Option<BrightspaceConfig> {
        let saved = self.brightspace.as_ref()?;
        let token = saved.token.as_deref()?.trim();
        if token.is_empty() {
            return None;
        }
        Some(BrightspaceConfig {
            base_url: normalize_brightspace_url(saved.url.as_deref()?).ok()?,
            token: token.to_string(),
        })
    }

    pub fn canvas(&self) -> Option<CanvasConfig> {
        let saved = self.canvas.as_ref()?;
        let token = saved.token.as_deref()?.trim();
        if token.is_empty() {
            return None;
        }
        Some(CanvasConfig {
            base_url: normalize_canvas_url(saved.url.as_deref()?).ok()?,
            token: token.to_string(),
        })
    }

    pub fn ecoledirecte(&self) -> Option<EcoleDirecteConfig> {
        let saved = self.ecoledirecte.as_ref()?;
        let token = saved.token.as_deref()?.trim();
        if token.is_empty() {
            return None;
        }
        Some(EcoleDirecteConfig {
            base_url: normalize_ecoledirecte_url(saved.url.as_deref()?).ok()?,
            token: token.to_string(),
        })
    }

    pub fn pronote(&self) -> Option<PronoteConfig> {
        let saved = self.pronote.as_ref()?;
        let token = saved.token.as_deref()?.trim();
        if token.is_empty() {
            return None;
        }
        Some(PronoteConfig {
            base_url: normalize_pronote_url(saved.url.as_deref()?).ok()?,
            token: token.to_string(),
        })
    }
}

pub fn is_ecoledirecte_origin(url: &str) -> bool {
    Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_ascii_lowercase))
        .is_some_and(|host| {
            host == "www.ecoledirecte.com"
                || host == "ecoledirecte.com"
                || host == "127.0.0.1"
                || host == "localhost"
        })
}

pub fn is_omnivox_host(url: &str) -> bool {
    Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_ascii_lowercase))
        .is_some_and(|host| host == "omnivox.ca" || host.ends_with(".omnivox.ca"))
}

fn valid_device_id(id: &str) -> bool {
    id.len() == 40 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn config_path() -> PathBuf {
    // Test override is process-global and mutex-guarded (see with_temp_config).
    // Checked before env vars so parallel tests never race on set_var/remove_var.
    #[cfg(test)]
    return tests::override_config_path()
        .expect("config access requires with_temp_config in tests");
    #[cfg(not(test))]
    {
        if let Some(path) = crate::paths::current_env().config_override {
            if !path.trim().is_empty() {
                return PathBuf::from(path);
            }
        }
        crate::paths::layout().config_file
    }
}

pub fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    // A failed read used to leave the buffer full of zeros and publish that
    // value as the connector secret. Refuse to run rather than mint a guessable token.
    if let Err(error) = getrandom(&mut buffer) {
        panic!("OS random number generator unavailable: {error}");
    }
    buffer.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Public MCP endpoint for a given origin: the token in the path is the secret.
pub fn mcp_endpoint(origin: &str, token: &str) -> String {
    format!("{}/mcp/{}", origin.trim_end_matches('/'), token)
}

/// Compare the whole token. A mismatch does not return at the first different byte.
pub fn token_matches(expected: &str, provided: Option<&str>) -> bool {
    let Some(provided) = provided else {
        return false;
    };
    let a = expected.as_bytes();
    let b = provided.as_bytes();
    if a.is_empty() || b.is_empty() {
        return false;
    }
    // Bound the scan. Connector tokens are short; a multi-megabyte guess must
    // not pin the accept thread. Length still participates, so a longer equal
    // prefix cannot match.
    let mut diff = a.len() ^ b.len();
    let compared = a.len().max(b.len()).min(4096);
    for index in 0..compared {
        let left = a.get(index).copied().unwrap_or(0);
        let right = b.get(index).copied().unwrap_or(0);
        diff |= usize::from(left ^ right);
    }
    if a.len().max(b.len()) > 4096 {
        diff |= 1;
    }
    diff == 0
}

fn is_loopback_host(host: &str) -> bool {
    // `Url::host_str` returns IPv6 without brackets (`::1`, not `[::1]`).
    let host = host.trim_matches(['[', ']']);
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
}

fn parse_site_url(input: &str) -> Result<Url, String> {
    let trimmed = input.trim().trim_end_matches('/');
    let parsed = Url::parse(trimmed)
        .or_else(|_| Url::parse(&format!("https://{trimmed}")))
        .map_err(|_| "The site address is not a valid URL.".to_string())?;
    if parsed.username() != ""
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err("The address must not contain credentials, a query or a fragment.".to_string());
    }
    let localhost = parsed.host_str().is_some_and(is_loopback_host);
    if parsed.scheme() != "https" && !(parsed.scheme() == "http" && localhost) {
        return Err("The address must use HTTPS (HTTP is only allowed for localhost).".to_string());
    }
    Ok(parsed)
}

pub fn normalize_moodle_url(input: &str) -> Result<String, String> {
    let mut url = parse_site_url(input)?;
    let lower = url.as_str().to_lowercase();
    let suffix = "/webservice/rest/server.php";
    if lower.ends_with(suffix) && url.as_str().len() >= suffix.len() {
        // Case-insensitive suffix cut: rebuild from the prefix.
        let original = url.as_str();
        let cut = &original[..original.len() - suffix.len()];
        url = Url::parse(cut).map_err(|_| "The site address is not a valid URL.".to_string())?;
    }
    let mut form = url.origin().ascii_serialization();
    let path = url.path().trim_end_matches('/').to_string();
    form.push_str(&path);
    Ok(form)
}

pub fn normalize_omnivox_url(input: &str) -> Result<String, String> {
    let url = parse_site_url(input)?;
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    if host == "omnivox.ca" || host.ends_with(".omnivox.ca") {
        return Ok(url.origin().ascii_serialization());
    }
    match url.path().trim_end_matches('/') {
        "" | "/mcp" | "/tools" => {}
        _ => return Err("Use the Omnivox MCP root address, e.g. http://127.0.0.1:3000.".into()),
    }
    Ok(url.origin().ascii_serialization())
}

pub fn normalize_brightspace_url(input: &str) -> Result<String, String> {
    let url = parse_site_url(input)?;
    if !matches!(url.path().trim_end_matches('/'), "" | "/d2l" | "/d2l/home") {
        return Err("Use your Brightspace site address, e.g. https://mycourses.mcgill.ca.".into());
    }
    Ok(url.origin().ascii_serialization())
}

pub fn normalize_canvas_url(input: &str) -> Result<String, String> {
    let url = parse_site_url(input)?;
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    if host == "127.0.0.1" || host == "localhost" || host == "::1" {
        return Ok(url.origin().ascii_serialization());
    }
    match url.path().trim_end_matches('/') {
        "" | "/login" | "/login/canvas" | "/courses" => {}
        _ => return Err("Use your Canvas site address, e.g. https://zonecours2.hec.ca.".into()),
    }
    Ok(url.origin().ascii_serialization())
}

pub fn normalize_ecoledirecte_url(input: &str) -> Result<String, String> {
    let url = parse_site_url(input)?;
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    if host == "www.ecoledirecte.com"
        || host == "ecoledirecte.com"
        || host == "127.0.0.1"
        || host == "localhost"
    {
        if host == "www.ecoledirecte.com" || host == "ecoledirecte.com" {
            return Ok("https://www.ecoledirecte.com".into());
        }
        return Ok(url.origin().ascii_serialization());
    }
    Err("Use your EcoleDirecte address, https://www.ecoledirecte.com.".into())
}

pub fn normalize_pronote_url(input: &str) -> Result<String, String> {
    let url = parse_site_url(input)?;
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    if !(url.scheme() == "https" || host == "127.0.0.1" || host == "localhost") {
        return Err("Use your school Pronote address, https://…/pronote/.".into());
    }
    let path = url.path().trim_end_matches('/');
    if path.is_empty() || path == "/pronote" || path.starts_with("/pronote/") {
        return Ok(url.origin().ascii_serialization());
    }
    Err("Use your school Pronote address, e.g. https://etab.index-education.net/pronote/.".into())
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_private_with_permissions(path, bytes, None)
}

/// Write a private file atomically. A caller that replaces an existing file can
/// pass its permissions so the temporary 0600 copy does not narrow them.
pub(crate) fn write_private_with_permissions(
    path: &Path,
    bytes: &[u8],
    permissions: Option<std::fs::Permissions>,
) -> std::io::Result<()> {
    use std::io::Write;
    let temp = path.with_extension(format!("json.tmp-{}", random_hex(8)));
    let result = (|| {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        if let Some(permissions) = permissions {
            std::fs::set_permissions(&temp, permissions)?;
        }
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn link_ttl_hours_defaults_to_24_and_is_clamped() {
        let default: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(default.link_ttl_seconds(), 24 * 60 * 60);
        let two: Settings = serde_json::from_str(r#"{"link_ttl_hours":2}"#).unwrap();
        assert_eq!(two.link_ttl_seconds(), 2 * 60 * 60);
    }

    #[test]
    fn personal_instructions_have_one_shared_validated_value() {
        assert_eq!(
            normalize_personal_instructions("  Réponds en français.\r\nCite les pages.\r ")
                .unwrap(),
            Some("Réponds en français.\nCite les pages.".into())
        );
        assert_eq!(normalize_personal_instructions(" \n\t ").unwrap(), None);
        assert!(normalize_personal_instructions("ligne 1\n\tligne 2").is_ok());
        for input in ["secret\u{0}", "secret\u{7}", "secret\u{7f}", "secret\u{85}"] {
            let error = normalize_personal_instructions(input).unwrap_err();
            assert!(error.contains("control characters"));
            assert!(!error.contains("secret"));
        }
        assert!(normalize_personal_instructions(&"a".repeat(MAX_PERSONAL_INSTRUCTIONS)).is_ok());
        let error = normalize_personal_instructions(&"a".repeat(MAX_PERSONAL_INSTRUCTIONS + 1))
            .unwrap_err();
        assert!(error.contains("at most 2000 characters"));
        assert!(normalize_personal_instructions(&"😀".repeat(1000)).is_ok());
        assert!(normalize_personal_instructions(&"😀".repeat(1001)).is_err());

        let manually_edited = Settings {
            personal_instructions: Some("x".repeat(MAX_PERSONAL_INSTRUCTIONS + 1)),
            ..Settings::default()
        };
        assert!(manually_edited.personal_instructions().is_none());

        with_temp_config(|| {
            let saved =
                Settings::set_personal_instructions("  Priorité aux cours.\r\nCiter les pages. ")
                    .unwrap();
            assert_eq!(
                saved.personal_instructions().as_deref(),
                Some("Priorité aux cours.\nCiter les pages.")
            );
            let mut scoped = saved.for_account("moodle", "extra");
            scoped.moodle = Some(MoodleSettings {
                url: Some("https://school.example".into()),
                token: Some("fixture-token".into()),
            });
            scoped.save_service("moodle").unwrap();
            let loaded = Settings::load();
            assert_eq!(
                loaded.personal_instructions().as_deref(),
                Some("Priorité aux cours.\nCiter les pages.")
            );
            Settings::set_personal_instructions("").unwrap();
            assert!(Settings::load().personal_instructions().is_none());
            let disk: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(config_path()).unwrap()).unwrap();
            assert!(disk.get("personal_instructions").is_none());
        });
    }

    // Process-global so worker threads spawned during a test still hit the
    // same temp file as the test body (save/load from jobs, checks, …).
    static CONFIG_OVERRIDE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);
    static CONFIG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    pub(crate) fn override_config_path() -> Option<PathBuf> {
        CONFIG_OVERRIDE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub(crate) fn with_temp_config<T>(test: impl FnOnce() -> T) -> T {
        let _guard = CONFIG_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let dir = std::env::temp_dir().join(format!(
            "student-mcp-{}-{}",
            std::process::id(),
            random_hex(8)
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("settings.json");
        *CONFIG_OVERRIDE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(path);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(test));
        *CONFIG_OVERRIDE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        std::fs::remove_dir_all(dir).ok();
        match result {
            Ok(value) => value,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }

    #[test]
    fn profile_names_persist_without_changing_accounts_or_credentials() {
        with_temp_config(|| {
            let original = serde_json::json!({
                "gateway": {"public_enabled": false},
                "moodle": {"url": "https://school.example", "token": "legacy-secret"},
                "accounts": [{"id":"second", "service":"brightspace", "moodle":null,
                    "omnivox":null, "brightspace":{"url":"https://school.example", "token":"other-secret"}}]
            });
            std::fs::write(config_path(), original.to_string()).unwrap();
            assert_eq!(Settings::load().account_name("moodle", "moodle"), None);
            let stale = Settings::load().for_account("brightspace", "second");
            Settings::rename_account("moodle", "moodle", "  Léa  ").unwrap();
            Settings::rename_account("brightspace", "second", "Alex").unwrap();
            // A login that began before the rename must preserve the latest metadata.
            stale.save_service("brightspace").unwrap();
            let saved = Settings::load();
            assert_eq!(saved.account_name("moodle", "moodle"), Some("Léa"));
            assert_eq!(saved.account_name("brightspace", "second"), Some("Alex"));
            assert_eq!(saved.moodle().unwrap().token, "legacy-secret");
            assert_eq!(
                saved
                    .for_account("brightspace", "second")
                    .brightspace()
                    .unwrap()
                    .token,
                "other-secret"
            );
            assert!(!saved.gateway.public_enabled());
            assert_eq!(saved.account_list("brightspace")[0].0, "second");

            let before = std::fs::read(config_path()).unwrap();
            for (service, id, name) in [
                ("moodle", "missing", "Alex"),
                ("canvas", "second", "Alex"),
                ("moodle", "moodle", "a\nb"),
                ("moodle", "moodle", &"é".repeat(81)),
            ] {
                assert!(Settings::rename_account(service, id, name).is_err());
                assert_eq!(std::fs::read(config_path()).unwrap(), before);
            }
            Settings::rename_account("moodle", "moodle", " ").unwrap();
            assert_eq!(Settings::load().account_name("moodle", "moodle"), None);
            Settings::rename_account("moodle", "moodle", "Léa").unwrap();
            let mut legacy = Settings::load().for_account("moodle", "moodle");
            legacy.disable("moodle");
            legacy.save_service("moodle").unwrap();
            assert_eq!(Settings::load().account_name("moodle", "moodle"), None);
            assert_eq!(
                Settings::load().account_name("brightspace", "second"),
                Some("Alex")
            );
            let mut disconnected = Settings::load().for_account("brightspace", "second");
            disconnected.disable("brightspace");
            disconnected.save_service("brightspace").unwrap();
            let saved = Settings::load();
            assert!(saved.account_names.is_empty());
            assert!(saved.account_list("brightspace").is_empty());
            assert!(serde_json::to_value(saved)
                .unwrap()
                .get("account_names")
                .is_none());
        });
    }

    #[test]
    fn profile_rename_refuses_a_broken_config() {
        with_temp_config(|| {
            std::fs::write(config_path(), "not json").unwrap();
            assert!(Settings::rename_account("moodle", "moodle", "Alex").is_err());
            assert_eq!(std::fs::read_to_string(config_path()).unwrap(), "not json");
        });
    }

    #[test]
    fn scale_clamps_and_persists() {
        with_temp_config(|| {
            let mut settings = Settings::load();
            settings.scale = Some(1.5);
            let _ = settings.save();
            let reloaded = Settings::load();
            assert_eq!(reloaded.scale, Some(1.5));
        });
    }

    #[test]
    fn legacy_permissions_are_removed_without_losing_credentials() {
        with_temp_config(|| {
            std::fs::write(config_path(), r#"{"moodle":{"url":"https://school.example","token":"fixture","allow_write":false},"brightspace":{"url":"https://school.example","token":"fixture2","allow_write":true}}"#).unwrap();
            let settings = Settings::load();
            settings.save().unwrap();
            let text = std::fs::read_to_string(config_path()).unwrap();
            assert!(!text.contains("allow_write"));
            assert_eq!(Settings::load().moodle().unwrap().token, "fixture");
            assert_eq!(Settings::load().brightspace().unwrap().token, "fixture2");
        });
    }

    #[test]
    fn legacy_tool_settings_are_ignored_and_dropped_on_save() {
        with_temp_config(|| {
            std::fs::write(
                config_path(),
                r#"{"moodle":{"url":"https://school.example","token":"fixture","allow_write":true},"tools":{"advanced":false,"allow_changes":{"moodle/moodle":true}}}"#,
            )
            .unwrap();
            let settings = Settings::load();
            assert_eq!(settings.moodle().unwrap().token, "fixture");
            settings.save().unwrap();
            let text = std::fs::read_to_string(config_path()).unwrap();
            assert!(!text.contains("allow_write"));
            assert!(!text.contains("allow_changes"));
            assert!(!text.contains("\"tools\""));
            assert_eq!(Settings::load().moodle().unwrap().token, "fixture");
            assert!(crate::mcp::tool_definitions(&Settings::load())
                .iter()
                .any(|tool| tool["name"] == "moodle_api_call"));
        });
    }

    #[test]
    fn accounts_without_legacy_permissions_still_advertise_writes() {
        with_temp_config(|| {
            std::fs::write(
                config_path(),
                r#"{"moodle":{"url":"https://school.example","token":"fixture"}}"#,
            )
            .unwrap();
            let loaded = Settings::load();
            assert_eq!(loaded.moodle().unwrap().token, "fixture");
            assert!(crate::mcp::tool_definitions(&loaded)
                .iter()
                .any(|tool| tool["name"] == "moodle_api_call"));
            loaded.save().unwrap();
            assert!(!std::fs::read_to_string(config_path())
                .unwrap()
                .contains("allow_changes"));
        });
    }

    // Invoked in a separate test process by the regression below.
    #[test]
    fn config_writer_process() {
        let Ok(path) = std::env::var("STUDENT_MCP_TEST_LOCK_CONFIG") else {
            return;
        };
        let index = std::env::var("STUDENT_MCP_TEST_LOCK_INDEX").unwrap();
        let path = PathBuf::from(path);
        *CONFIG_OVERRIDE.lock().unwrap() = Some(path.clone());
        std::fs::write(path.with_extension(format!("ready-{index}")), b"ready").unwrap();
        Settings::update(|settings| {
            settings.accounts.push(Account {
                id: index,
                service: "moodle".into(),
                moodle: Some(MoodleSettings {
                    url: Some("https://school.example".into()),
                    token: Some("fixture".into()),
                }),
                omnivox: None,
                brightspace: None,
                canvas: None,
                ecoledirecte: None,
                pronote: None,
            });
        })
        .unwrap();
    }

    #[test]
    fn independent_processes_wait_for_config_transaction_and_preserve_updates() {
        with_temp_config(|| {
            Settings::default().save().unwrap();
            let lock = lock_config().unwrap();
            let mut children: Vec<_> = (0..4)
                .map(|index| {
                    std::process::Command::new(std::env::current_exe().unwrap())
                        .args([
                            "--exact",
                            "config::tests::config_writer_process",
                            "--nocapture",
                        ])
                        .env("STUDENT_MCP_TEST_LOCK_CONFIG", config_path())
                        .env("STUDENT_MCP_TEST_LOCK_INDEX", index.to_string())
                        .stdout(std::process::Stdio::null())
                        .spawn()
                        .unwrap()
                })
                .collect();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            for index in 0..4 {
                while !config_path()
                    .with_extension(format!("ready-{index}"))
                    .exists()
                {
                    assert!(
                        std::time::Instant::now() < deadline,
                        "child startup timeout"
                    );
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
            let blocked = children
                .iter_mut()
                .all(|child| child.try_wait().unwrap().is_none());
            drop(lock);
            for mut child in children {
                assert!(child.wait().unwrap().success());
            }
            assert!(blocked, "a writer bypassed the inter-process lock");
            assert_eq!(Settings::load().accounts.len(), 4);
        });
    }

    #[test]
    fn token_generates_once_and_persists() {
        with_temp_config(|| {
            let first = Settings::load().gateway();
            assert_eq!(first.token.len(), 48);
            let again = Settings::load().gateway();
            assert_eq!(first.token, again.token);
            assert_eq!(first.port, DEFAULT_PORT);
            // it is also on disk
            let text = std::fs::read_to_string(config_path()).unwrap();
            assert!(text.contains(&first.token));
        });
    }

    #[test]
    fn settings_roundtrip_and_disable() {
        with_temp_config(|| {
            let mut settings = Settings::load();
            settings.moodle = Some(MoodleSettings {
                url: Some("https://moodle.polymtl.ca".into()),
                token: Some("tok".into()),
            });
            settings.save().unwrap();
            let loaded = Settings::load();
            assert!(loaded.moodle().is_some());
            let mut settings = loaded;
            settings.disable("moodle");
            settings.save().unwrap();
            assert!(Settings::load().moodle().is_none());
        });
    }

    #[test]
    fn language_preference_survives_other_settings_updates() {
        with_temp_config(|| {
            Settings::update(|s| s.language = Some("fr".into())).unwrap();
            Settings::update(|s| s.gateway.local_enabled = Some(true)).unwrap();
            let loaded = Settings::load();
            assert_eq!(loaded.language.as_deref(), Some("fr"));
            assert_eq!(loaded.gateway.local_enabled, Some(true));
        });
    }

    #[test]
    fn service_can_be_toggled_without_removing_saved_credentials() {
        with_temp_config(|| {
            let mut settings = Settings::load();
            settings.omnivox = Some(OmnivoxSettings {
                url: Some("https://college.omnivox.ca".into()),
                token: Some("browser-profile:0123456789abcdef0123456789abcdef".into()),
                device_id: Some("a".repeat(40)),
                auth_hash: Some("private-auth-hash".into()),
            });
            settings.save().unwrap();

            let disabled = Settings::set_account_enabled("omnivox", "omnivox", false).unwrap();
            assert!(!disabled.service_enabled("omnivox"));
            assert!(disabled.services_active().is_empty());
            assert_eq!(
                disabled.omnivox.as_ref().unwrap().token.as_deref(),
                Some("browser-profile:0123456789abcdef0123456789abcdef")
            );
            assert!(disabled.omnivox().is_some());

            let reenabled = Settings::set_account_enabled("omnivox", "omnivox", true).unwrap();
            assert!(reenabled.service_enabled("omnivox"));
            assert_eq!(reenabled.services_active(), vec!["omnivox"]);
            assert_eq!(
                reenabled.omnivox.as_ref().unwrap().token,
                settings.omnivox.as_ref().unwrap().token
            );
        });
    }

    #[test]
    fn one_account_can_be_disabled_without_hiding_the_other() {
        with_temp_config(|| {
            let mut settings = Settings::load();
            settings.moodle = Some(MoodleSettings {
                url: Some("https://moodle.polymtl.ca".into()),
                token: Some("first".into()),
            });
            settings.accounts.push(Account {
                id: "second".into(),
                service: "moodle".into(),
                moodle: Some(MoodleSettings {
                    url: Some("https://moodle.umontreal.ca".into()),
                    token: Some("second".into()),
                }),
                omnivox: None,
                brightspace: None,
                canvas: None,
                ecoledirecte: None,
                pronote: None,
            });
            settings.save().unwrap();

            let disabled = Settings::set_account_enabled("moodle", "second", false).unwrap();
            assert!(disabled.account_enabled("moodle", "moodle"));
            assert!(!disabled.account_enabled("moodle", "second"));
            assert_eq!(disabled.services_active(), vec!["moodle"]);
            assert_eq!(disabled.enabled_account_list("moodle").len(), 1);

            let both_off = Settings::set_account_enabled("moodle", "moodle", false).unwrap();
            assert!(!both_off.service_enabled("moodle"));
            assert!(both_off.services_active().is_empty());
            assert!(both_off.moodle().is_some());
        });
    }

    #[test]
    fn legacy_disabled_services_apply_to_every_account_of_that_platform() {
        with_temp_config(|| {
            std::fs::write(
                config_path(),
                r#"{"moodle":{"url":"https://moodle.polymtl.ca","token":"first"},"disabled_services":["moodle"]}"#,
            )
            .unwrap();
            let loaded = Settings::load();
            assert!(!loaded.account_enabled("moodle", "moodle"));
            assert!(loaded.disabled_services.is_empty());
            assert!(loaded
                .disabled_accounts
                .iter()
                .any(|key| key == "moodle/moodle"));
            loaded.save().unwrap();
            let text = std::fs::read_to_string(config_path()).unwrap();
            assert!(!text.contains("disabled_services"));
            assert!(text.contains("moodle/moodle"));
        });
    }

    #[test]
    fn timing_safe_tokens() {
        assert!(!token_matches("abc", Some("ab")));
        assert!(!token_matches("abc", Some("abd")));
        assert!(token_matches("abc", Some("abc")));
        assert!(!token_matches("abc", None));
    }

    #[test]
    fn canvas_urls_accept_the_site_root_and_zonecours() {
        assert_eq!(
            normalize_canvas_url("zonecours2.hec.ca").unwrap(),
            "https://zonecours2.hec.ca"
        );
        assert_eq!(
            normalize_canvas_url("https://school.instructure.com/login/canvas").unwrap(),
            "https://school.instructure.com"
        );
        assert!(normalize_canvas_url("https://evil.example/not-canvas").is_err());
    }

    #[test]
    fn urls_normalize() {
        assert_eq!(
            normalize_moodle_url("moodle.polymtl.ca/").unwrap(),
            "https://moodle.polymtl.ca"
        );
        assert_eq!(
            normalize_moodle_url("https://moodle.polymtl.ca").unwrap(),
            "https://moodle.polymtl.ca"
        );
        assert!(normalize_moodle_url("ftp://moodle.polymtl.ca").is_err());
    }

    #[test]
    fn moodle_urls_preserve_installation_paths() {
        for input in [
            "https://school.example/moodle/",
            "school.example/moodle",
            "https://school.example/moodle/webservice/rest/server.php",
            "https://school.example/moodle/WEBSERVICE/REST/SERVER.PHP",
        ] {
            assert_eq!(
                normalize_moodle_url(input).unwrap(),
                "https://school.example/moodle"
            );
        }
    }

    #[test]
    fn multiple_accounts_keep_credentials_and_gateway_separate() {
        with_temp_config(|| {
            let mut original = Settings::default();
            original.gateway.token = Some("shared-link-token".into());
            original.moodle = Some(MoodleSettings {
                url: Some("https://first.example".into()),
                token: Some("first-token".into()),
            });
            original.save().unwrap();
            let mut second = original.for_account("moodle", "second-account");
            second.moodle = Some(MoodleSettings {
                url: Some("https://second.example".into()),
                token: Some("second-token".into()),
            });
            second.save().unwrap();
            let loaded = Settings::load();
            assert_eq!(loaded.account_list("moodle").len(), 2);
            assert_eq!(loaded.moodle().unwrap().token, "first-token");
            let mut selected = loaded.for_account("moodle", "second-account");
            assert_eq!(selected.moodle().unwrap().token, "second-token");
            selected.disable("moodle");
            selected.save().unwrap();
            let loaded = Settings::load();
            assert_eq!(loaded.account_list("moodle").len(), 1);
            assert_eq!(loaded.gateway.token.as_deref(), Some("shared-link-token"));
            assert_eq!(loaded.moodle().unwrap().token, "first-token");
        });
    }

    #[test]
    fn brightspace_settings_validate_roundtrip_and_disconnect() {
        for input in [
            "mycourses.mcgill.ca",
            "https://mycourses.mcgill.ca/d2l/home/",
        ] {
            assert_eq!(
                normalize_brightspace_url(input).unwrap(),
                "https://mycourses.mcgill.ca"
            );
        }
        for input in [
            "http://school.example",
            "https://user:password@school.example",
            "https://school.example/?token=secret",
            "https://school.example/unexpected",
        ] {
            assert!(normalize_brightspace_url(input).is_err());
        }
        with_temp_config(|| {
            let settings = Settings {
                brightspace: Some(BrightspaceSettings {
                    url: Some("https://school.example".into()),
                    token: Some("private-token".into()),
                }),
                ..Default::default()
            };
            settings.save().unwrap();
            let mut loaded = Settings::load();
            assert_eq!(loaded.brightspace().unwrap().token, "private-token");
            assert_eq!(loaded.services_active(), vec!["brightspace"]);
            assert!(!format!("{:?}", loaded.brightspace).contains("private-token"));
            loaded.disable("brightspace");
            loaded.save().unwrap();
            assert!(Settings::load().brightspace().is_none());
        });
    }

    #[test]
    fn omnivox_settings_validate_roundtrip_and_disconnect() {
        for (input, origin) in [
            ("http://127.0.0.1:3000", "http://127.0.0.1:3000"),
            ("http://127.0.0.1:3000/tools/", "http://127.0.0.1:3000"),
            ("http://localhost:3000/mcp", "http://localhost:3000"),
            ("https://omnivox.example.com", "https://omnivox.example.com"),
        ] {
            assert_eq!(normalize_omnivox_url(input).unwrap(), origin);
        }
        assert_eq!(
            normalize_omnivox_url("https://cegepmontpetit.omnivox.ca/Login/Account/Login").unwrap(),
            "https://cegepmontpetit.omnivox.ca"
        );
        for input in [
            "http://school.example",
            "https://127.0.0.1:3000/unexpected",
            "https://user:password@127.0.0.1:3000",
            "http://127.0.0.1:3000/?key=secret",
        ] {
            assert!(normalize_omnivox_url(input).is_err());
        }
        with_temp_config(|| {
            let settings = Settings {
                omnivox: Some(OmnivoxSettings {
                    url: Some("http://127.0.0.1:3000".into()),
                    token: Some("private-token".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            settings.save().unwrap();
            let mut loaded = Settings::load();
            assert_eq!(loaded.omnivox().unwrap().token, "private-token");
            assert_eq!(loaded.services_active(), vec!["omnivox"]);
            assert!(!format!("{:?}", loaded.omnivox).contains("private-token"));
            loaded.disable("omnivox");
            loaded.save().unwrap();
            assert!(Settings::load().omnivox().is_none());
        });
        with_temp_config(|| {
            let settings = Settings {
                omnivox: Some(OmnivoxSettings {
                    url: Some("https://cegepmontpetit.omnivox.ca".into()),
                    token: Some("SidLea=abc; Mobile=tok".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            settings.save().unwrap();
            assert_eq!(
                Settings::load().omnivox().unwrap().token,
                "SidLea=abc; Mobile=tok"
            );
        });
    }

    #[test]
    fn moodle_debug_redacts_the_token() {
        let settings = MoodleSettings {
            url: Some("https://moodle.example".into()),
            token: Some("private-token".into()),
        };
        let rendered = format!("{settings:?}");
        assert!(rendered.contains("https://moodle.example"));
        assert!(rendered.contains("[redacted]"));
        assert!(!rendered.contains("private-token"));
    }

    #[test]
    fn corrupt_config_is_left_unchanged() {
        with_temp_config(|| {
            let path = config_path();
            let original = b"{not json, \"token\":\"keep-me\"}";
            std::fs::write(&path, original).unwrap();
            let loaded = Settings::load();
            assert!(loaded.config_error.is_some());
            assert!(loaded.moodle().is_none());
            assert!(loaded.save().is_err());
            let _ = loaded.gateway();
            assert_eq!(std::fs::read(&path).unwrap(), original);
        });
    }

    #[test]
    fn concurrent_account_saves_preserve_preferences_and_other_accounts() {
        with_temp_config(|| {
            let stale = Settings::default();
            Settings::update(|settings| settings.scale = Some(1.7)).unwrap();
            std::thread::scope(|scope| {
                for index in 0..12 {
                    let mut account = stale.for_account("moodle", &format!("account-{index}"));
                    scope.spawn(move || {
                        account.moodle = Some(MoodleSettings {
                            url: Some("https://school.example".into()),
                            token: Some(format!("token-{index}")),
                        });
                        account.save_service("moodle").unwrap();
                    });
                }
            });
            let saved = Settings::load();
            assert_eq!(saved.scale, Some(1.7));
            assert_eq!(saved.account_list("moodle").len(), 12);
        });
    }

    #[test]
    fn empty_config_file_is_a_fresh_install() {
        with_temp_config(|| {
            std::fs::write(config_path(), " \n").unwrap();
            let loaded = Settings::load();
            assert!(loaded.config_error.is_none());
            assert!(loaded.gateway().token.len() == 48);
        });
    }

    #[test]
    fn gateway_token_from_a_scoped_view_is_stored_on_the_root() {
        with_temp_config(|| {
            let scoped = Settings::default().for_account("moodle", "extra");
            let gateway = scoped.gateway();
            assert_eq!(gateway.token.len(), 48);
            assert_eq!(
                Settings::load().gateway.token.as_deref(),
                Some(gateway.token.as_str())
            );
        });
    }

    #[test]
    fn saving_one_service_keeps_another_account_with_the_same_id() {
        with_temp_config(|| {
            let mut settings = Settings::default();
            settings.accounts.push(Account {
                id: "shared".into(),
                service: "omnivox".into(),
                moodle: None,
                omnivox: Some(OmnivoxSettings {
                    url: Some("http://127.0.0.1:3000".into()),
                    token: Some("ox-token".into()),
                    ..Default::default()
                }),
                brightspace: None,
                canvas: None,
                ecoledirecte: None,
                pronote: None,
            });
            settings.save().unwrap();
            let mut moodle = Settings::load().for_account("moodle", "shared");
            moodle.moodle = Some(MoodleSettings {
                url: Some("https://moodle.example".into()),
                token: Some("md-token".into()),
            });
            moodle.save().unwrap();
            let loaded = Settings::load();
            assert_eq!(
                loaded
                    .for_account("omnivox", "shared")
                    .omnivox()
                    .unwrap()
                    .token,
                "ox-token"
            );
            assert_eq!(
                loaded
                    .for_account("moodle", "shared")
                    .moodle()
                    .unwrap()
                    .token,
                "md-token"
            );
            assert_eq!(loaded.account_list("omnivox").len(), 1);
            assert_eq!(loaded.account_list("moodle").len(), 1);
        });
    }

    #[test]
    fn ipv6_loopback_is_a_local_http_address() {
        assert_eq!(
            normalize_omnivox_url("http://[::1]:3000").unwrap(),
            "http://[::1]:3000"
        );
        assert_eq!(
            normalize_omnivox_url("http://[::1]:3000/mcp").unwrap(),
            "http://[::1]:3000"
        );
        assert!(normalize_moodle_url("http://[::1]/moodle").is_ok());
        assert!(normalize_moodle_url("http://10.0.0.8").is_err());
    }

    #[test]
    fn token_compare_rejects_a_different_length_and_a_long_guess() {
        assert!(!token_matches("abcd", Some("abc")));
        assert!(!token_matches("abcd", Some(&"a".repeat(5000))));
        assert!(token_matches("abcd", Some("abcd")));
    }

    #[test]
    fn ecoledirecte_and_pronote_settings_validate_roundtrip_and_disconnect() {
        with_temp_config(|| {
            assert_eq!(
                normalize_ecoledirecte_url("https://www.ecoledirecte.com/login").unwrap(),
                "https://www.ecoledirecte.com"
            );
            assert_eq!(
                normalize_pronote_url("https://demo.index-education.net/pronote/eleve.html")
                    .unwrap(),
                "https://demo.index-education.net"
            );
            assert!(normalize_pronote_url("https://example.org/not-pronote").is_err());
            assert!(normalize_ecoledirecte_url("https://evil.example").is_err());

            let profile = "browser-profile:0123456789abcdef0123456789abcdef";
            let mut settings = Settings::default();
            settings.ecoledirecte = Some(EcoleDirecteSettings {
                url: Some("https://www.ecoledirecte.com".into()),
                token: Some(profile.into()),
            });
            settings.pronote = Some(PronoteSettings {
                url: Some("https://demo.index-education.net".into()),
                token: Some(profile.into()),
            });
            settings.save().unwrap();
            let loaded = Settings::load();
            assert_eq!(loaded.ecoledirecte().unwrap().token, profile);
            assert_eq!(
                loaded.pronote().unwrap().base_url,
                "https://demo.index-education.net"
            );
            assert_eq!(loaded.services_active(), vec!["ecoledirecte", "pronote"]);
            assert_eq!(
                loaded.account_list("ecoledirecte")[0].1,
                "https://www.ecoledirecte.com"
            );
            assert!(!format!("{:?}", loaded.ecoledirecte).contains("0123456789"));
            assert!(!format!("{:?}", loaded.pronote).contains("0123456789"));
            let mut disabled = loaded.clone();
            disabled.disable("ecoledirecte");
            disabled.save().unwrap();
            assert!(Settings::load().ecoledirecte().is_none());
            assert!(Settings::load().pronote().is_some());
        });
    }

    #[test]
    fn ecoledirecte_and_pronote_accounts_scope_and_persist_separately() {
        with_temp_config(|| {
            let profile = "browser-profile:9876543210abcdef9876543210abcdef";
            let mut first = Settings::default().for_account("pronote", "lycee");
            first.pronote = Some(PronoteSettings {
                url: Some("https://lycee.index-education.net".into()),
                token: Some(profile.into()),
            });
            first.save_service("pronote").unwrap();
            let mut second = Settings::default().for_account("ecoledirecte", "college");
            second.ecoledirecte = Some(EcoleDirecteSettings {
                url: Some("https://www.ecoledirecte.com".into()),
                token: Some(profile.into()),
            });
            second.save_service("ecoledirecte").unwrap();
            let loaded = Settings::load();
            assert_eq!(loaded.account_list("pronote").len(), 1);
            assert_eq!(loaded.account_list("ecoledirecte").len(), 1);
            assert_eq!(
                loaded
                    .for_account("pronote", "lycee")
                    .pronote()
                    .unwrap()
                    .base_url,
                "https://lycee.index-education.net"
            );
            assert_eq!(
                loaded
                    .for_account("ecoledirecte", "college")
                    .ecoledirecte()
                    .unwrap()
                    .base_url,
                "https://www.ecoledirecte.com"
            );
        });
    }
}
