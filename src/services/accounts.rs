//! Resolve a scoped account's connection and manage sign-in from the local UI.
use super::Service;
use crate::config::{
    BrightspaceConfig, CanvasConfig, EcoleDirecteConfig, MoodleConfig, OmnivoxConfig,
    PronoteConfig, Settings,
};
use crate::moodle::{request_mobile_token, MoodleClient};
use serde_json::Value;

/// Keep the configuration used to scope a document ID together with the
/// credentials used to fetch it, including Omnivox's mobile device identity.
pub(crate) enum ConnectionConfig {
    Moodle(MoodleConfig),
    Omnivox(OmnivoxConfig),
    Brightspace(BrightspaceConfig),
    Canvas(CanvasConfig),
    EcoleDirecte(EcoleDirecteConfig),
    Pronote(PronoteConfig),
}

impl Service {
    pub(crate) fn connection(self, settings: &Settings) -> Option<ConnectionConfig> {
        match self {
            Self::Moodle => settings.moodle().map(ConnectionConfig::Moodle),
            Self::Omnivox => settings.omnivox().map(ConnectionConfig::Omnivox),
            Self::Brightspace => settings.brightspace().map(ConnectionConfig::Brightspace),
            Self::Canvas => settings.canvas().map(ConnectionConfig::Canvas),
            Self::EcoleDirecte => settings.ecoledirecte().map(ConnectionConfig::EcoleDirecte),
            Self::Pronote => settings.pronote().map(ConnectionConfig::Pronote),
        }
    }
}

impl ConnectionConfig {
    pub(crate) fn credentials(&self) -> (&str, &str) {
        match self {
            Self::Moodle(c) => (&c.base_url, &c.token),
            Self::Omnivox(c) => (&c.base_url, &c.token),
            Self::Brightspace(c) => (&c.base_url, &c.token),
            Self::Canvas(c) => (&c.base_url, &c.token),
            Self::EcoleDirecte(c) => (&c.base_url, &c.token),
            Self::Pronote(c) => (&c.base_url, &c.token),
        }
    }
}

/// Configuration form flow: activate Moodle credentials, persisting only the token.
pub fn activate_moodle(
    settings: &mut Settings,
    url: &str,
    username: &str,
    password: &str,
    pasted_token: &str,
) -> Result<String, String> {
    let token = if pasted_token.trim().is_empty() {
        request_mobile_token(url, username, password)?
    } else {
        pasted_token.trim().to_string()
    };
    let base_url = crate::config::normalize_moodle_url(url)?;
    let client = MoodleClient::new(&MoodleConfig {
        base_url: base_url.clone(),
        token: token.clone(),
    });
    let info = client.site_info()?;
    let mut updated = settings.clone();
    updated.set_moodle_profile(None);
    updated.moodle = Some(crate::config::MoodleSettings {
        url: Some(base_url),
        token: Some(token),
    });
    updated.save_service("moodle").map_err(|error| {
        format!("Cannot save Moodle credentials to the private config file: {error}")
    })?;
    if let Some(profile) = settings.moodle_profile() {
        let _ = crate::browser::remove(profile);
    }
    let old = crate::knowledge::Memory::scoped(settings, Service::Moodle);
    if old != crate::knowledge::Memory::scoped(&updated, Service::Moodle) {
        if let Some(memory) = old {
            let _ = memory.clear();
        }
    }
    *settings = updated;
    Ok(format!(
        "Connected to {} as {}.",
        info.get("sitename")
            .and_then(Value::as_str)
            .unwrap_or("Moodle"),
        info.get("username").and_then(Value::as_str).unwrap_or("?")
    ))
}

pub fn disable_service(settings: &mut Settings, id: &str) -> Result<(), String> {
    let mut updated = settings.clone();
    updated.disable(id);
    updated.save_service(id).map_err(|error| {
        format!("Cannot save the disconnection. The service is still connected. {error}")
    })?;
    *settings = updated;
    Ok(())
}

/// Live connectivity check for one configured service, for the "manage" screen.
pub fn test_service(settings: &Settings, id: &str) -> Result<String, String> {
    let service = Service::from_id(id).ok_or("Unknown service.")?;
    let connection = service
        .connection(settings)
        .ok_or_else(|| format!("{} is not connected anymore.", service.label()))?;
    match connection {
        ConnectionConfig::Omnivox(config) => {
            let college = crate::config::is_omnivox_host(&config.base_url);
            crate::omnivox::OmnivoxClient::new(config).status()?;
            Ok(if college {
                "Omnivox connected.".into()
            } else {
                "Omnivox connected (through the MCP gateway).".into()
            })
        }
        ConnectionConfig::Brightspace(config) => {
            crate::brightspace::BrightspaceClient::new(config).whoami()?;
            Ok("Brightspace connected.".into())
        }
        ConnectionConfig::Moodle(config) => {
            let client = MoodleClient::new(&config);
            let info = client.site_info()?;
            Ok(format!(
                "{} · signed in as {} (Moodle {})",
                info.get("sitename")
                    .and_then(Value::as_str)
                    .unwrap_or("Moodle"),
                info.get("username").and_then(Value::as_str).unwrap_or("?"),
                info.get("release").and_then(Value::as_str).unwrap_or("?")
            ))
        }
        ConnectionConfig::Canvas(config) => {
            crate::canvas::CanvasClient::new(config).whoami()?;
            Ok("Canvas connected.".into())
        }
        ConnectionConfig::EcoleDirecte(config) => {
            crate::ecoledirecte::EcoleDirecteClient::new(config).whoami()?;
            Ok("EcoleDirecte connected.".into())
        }
        ConnectionConfig::Pronote(config) => {
            crate::pronote::PronoteClient::new(config).whoami()?;
            Ok("Pronote connected.".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MoodleSettings;
    use serde_json::json;

    #[test]
    fn moodle_activation_and_disconnect_report_save_failures() {
        crate::config::tests::with_temp_config(|| {
            // A directory at the destination fails on every OS, even as root.
            std::fs::create_dir(crate::config::config_path()).unwrap();
            let mut settings = Settings {
                moodle: Some(MoodleSettings {
                    url: Some("https://old.example".into()),
                    token: Some("old-token".into()),
                }),
                ..Default::default()
            };
            let original = serde_json::to_value(&settings).unwrap();
            let (url, worker) = crate::moodle::tests::server(vec![json!({"userid": 1})]);
            assert!(activate_moodle(&mut settings, &url, "", "", "new-token")
                .unwrap_err()
                .contains("Cannot save"));
            worker.join().unwrap();
            assert_eq!(serde_json::to_value(&settings).unwrap(), original);
            assert!(disable_service(&mut settings, "moodle").is_err());
            assert_eq!(serde_json::to_value(&settings).unwrap(), original);

            std::fs::remove_dir(crate::config::config_path()).unwrap();
            let (url, worker) = crate::moodle::tests::server(vec![json!({"userid": 1})]);
            activate_moodle(&mut settings, &url, "", "", "new-token").unwrap();
            worker.join().unwrap();
            assert_eq!(Settings::load().moodle().unwrap().token, "new-token");
            disable_service(&mut settings, "moodle").unwrap();
            assert!(Settings::load().moodle().is_none());
        });
    }

    #[test]
    fn connectivity_check_rejects_unconfigured_services_without_a_network_call() {
        let settings = Settings::default();
        assert!(test_service(&settings, "brightspace").is_err());
        assert!(test_service(&settings, "omnivox").is_err());
        assert!(test_service(&settings, "canvas").is_err());
        assert_eq!(
            test_service(&settings, "moodle").unwrap_err(),
            "Moodle is not connected anymore."
        );
        assert_eq!(
            test_service(&settings, "other").unwrap_err(),
            "Unknown service."
        );
    }
}
