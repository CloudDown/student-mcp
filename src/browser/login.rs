//! Interactive sign-in worker, cancellation, and publication to the selected account.
use super::{discovery, is_profile, moodle, profile::PREFIX, progress, remove, Browser, Service};
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    time::Duration,
};

enum LoginResult {
    Connected { token: String, url: String },
    ManualRequired,
}

type LoginOutcome = Result<LoginResult, String>;

pub struct Login {
    service: Service,
    pub id: String,
    pub state: String,
    pub error: Option<String>,
    cancelled: Arc<AtomicBool>,
    result: mpsc::Receiver<LoginOutcome>,
    worker: Option<std::thread::JoinHandle<()>>,
    token: String,
    created: bool,
    origin: String,
    progress: Arc<Mutex<progress::Progress>>,
}

impl Login {
    pub fn start(
        service: &str,
        id: &str,
        origin: &str,
        previous: Option<&str>,
    ) -> Result<Self, String> {
        let service = Service::from_id(service).ok_or("Unknown school service.")?;
        let origin = match service {
            Service::Moodle => crate::config::normalize_moodle_url(origin)?,
            Service::Brightspace => crate::config::normalize_brightspace_url(origin)?,
            Service::Omnivox => {
                let origin = crate::config::normalize_omnivox_url(origin)?;
                if !crate::config::is_omnivox_host(&origin) {
                    return Err("Use your college's https://…omnivox.ca address.".into());
                }
                origin
            }
            Service::Canvas => crate::config::normalize_canvas_url(origin)?,
            Service::EcoleDirecte => crate::config::normalize_ecoledirecte_url(origin)?,
            Service::Pronote => crate::config::normalize_pronote_url(origin)?,
        };
        if !origin.starts_with("https://") {
            return Err("Browser login requires an HTTPS school address.".into());
        }
        // Validate browser availability before starting; the worker opens the
        // installed browser so the local UI and Cancel stay responsive.
        match discovery::system_browser()? {
            None => return Err(discovery::NO_BROWSER.into()),
            Some(browser)
                if browser.kind == discovery::BrowserKind::Safari
                    && service == Service::Omnivox =>
            {
                return Err(
                    "Omnivox browser sign-in requires Chrome, Chromium or Firefox; Safari does not support the mobile page bridge."
                        .into(),
                )
            }
            Some(browser)
                if browser.kind == discovery::BrowserKind::Safari
                    && matches!(service, Service::EcoleDirecte | Service::Pronote) =>
            {
                return Err(format!(
                    "{} browser sign-in requires Chrome, Chromium or Firefox. Connect on another installed browser.",
                    service.label()
                ))
            }
            Some(browser)
                if browser.kind == discovery::BrowserKind::Safari
                    && service == Service::Moodle =>
            {
                return Err(
                    "Moodle browser sign-in requires Chrome, Chromium or Firefox; Safari cannot intercept the Moodle mobile app callback. Choose Manual sign-in or another installed browser."
                        .into(),
                )
            }
            Some(_) => {}
        }
        let created = previous.filter(|s| is_profile(s)).is_none();
        let token = previous
            .filter(|s| is_profile(s))
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{PREFIX}{}", crate::config::random_hex(16)));
        let worker_token = token.clone();
        let worker_origin = origin.clone();
        let (tx, result) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let progress = Arc::new(Mutex::new(progress::Progress::default()));
        let worker_progress = progress.clone();
        let worker = std::thread::spawn(move || {
            let outcome = (|| {
                progress::check_cancelled(&stop)?;
                // Un Moodle sans service mobile répond 404/410 sur launch.php :
                // ne pas ouvrir de fenêtre et basculer vers la connexion manuelle.
                if service == Service::Moodle && moodle::Sso::new(&worker_origin).unavailable() {
                    return Ok(LoginResult::ManualRequired);
                }
                worker_progress.lock().unwrap().phase = "opening";
                let mut browser = Browser::launch_cancellable(
                    &worker_token,
                    service,
                    &worker_origin,
                    true,
                    &stop,
                )?;
                worker_progress.lock().unwrap().phase = "signin";
                if let Err(error) = browser.wait_ready(&stop, Duration::from_secs(300)) {
                    if error == moodle::MANUAL_REQUIRED {
                        return Ok(LoginResult::ManualRequired);
                    }
                    return Err(error);
                }
                if let Some(sso) = browser.moodle_sso.as_mut() {
                    let token = sso.token.take().ok_or(moodle::UNAVAILABLE)?;
                    let client = crate::moodle::MoodleClient::new(&crate::config::MoodleConfig {
                        base_url: worker_origin.clone(),
                        token: token.clone(),
                    });
                    let info = client.site_info()?;
                    browser.profile.identity = Some(info["userid"].to_string());
                    browser.profile.home = format!("{worker_origin}/my/");
                    browser.checkpoint()?;
                    progress::check_cancelled(&stop)?;
                    drop(browser);
                    return Ok(LoginResult::Connected {
                        token,
                        url: worker_origin,
                    });
                }
                Ok(LoginResult::Connected {
                    token: worker_token,
                    url: browser.profile.origin.clone(),
                })
            })();
            let _ = tx.send(outcome);
        });
        Ok(Self {
            service,
            id: id.into(),
            state: "waiting".into(),
            error: None,
            cancelled,
            result,
            worker: Some(worker),
            token,
            created,
            origin,
            progress,
        })
    }

    pub fn poll(&mut self) {
        if self.state != "waiting" {
            return;
        }
        let result = match self.result.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => Err("Sign-in worker stopped.".into()),
        };
        let result = match result {
            Ok(LoginResult::ManualRequired) => {
                self.state = "manual".into();
                self.error = Some(moodle::MANUAL_REQUIRED.into());
                return;
            }
            Ok(LoginResult::Connected { token, url }) => self.publish(token, url),
            Err(error) => Err(error),
        };
        match result {
            Ok(()) => self.state = "connected".into(),
            Err(error) => {
                self.state = "failed".into();
                self.error = Some(error);
            }
        }
    }

    fn publish(&self, token: String, url: String) -> Result<(), String> {
        let mut settings = crate::config::Settings::load().for_account(self.service.id(), &self.id);
        let previous = settings.moodle_profile().map(str::to_owned);
        let old_memory = crate::knowledge::Memory::scoped(&settings, self.service);
        match self.service {
            Service::Moodle => {
                settings.moodle = Some(crate::config::MoodleSettings {
                    url: Some(url),
                    token: Some(token),
                });
                settings.set_moodle_profile(Some(self.token.clone()));
            }
            Service::Brightspace => {
                settings.brightspace = Some(crate::config::BrightspaceSettings {
                    url: Some(url),
                    token: Some(token),
                });
            }
            Service::Omnivox => {
                settings.omnivox = Some(crate::config::OmnivoxSettings {
                    url: Some(url),
                    token: Some(token),
                    ..Default::default()
                })
            }
            Service::Canvas => {
                settings.canvas = Some(crate::config::CanvasSettings {
                    url: Some(url),
                    token: Some(token),
                });
            }
            Service::EcoleDirecte => {
                settings.ecoledirecte = Some(crate::config::EcoleDirecteSettings {
                    url: Some(url),
                    token: Some(token),
                });
            }
            Service::Pronote => {
                settings.pronote = Some(crate::config::PronoteSettings {
                    url: Some(url),
                    token: Some(token),
                });
            }
        }
        settings
            .save_service(self.service.id())
            .map_err(|_| "Cannot save connected account.".to_string())?;
        // A reused Canvas/Omnivox browser handle is not proof that the same
        // student signed in. Never hand the previous person's notes over.
        let current = crate::knowledge::Memory::scoped(&settings, self.service);
        if matches!(
            self.service,
            Service::Canvas | Service::Omnivox | Service::EcoleDirecte | Service::Pronote
        ) || old_memory != current
        {
            if let Some(memory) = old_memory {
                let _ = memory.clear();
            }
        }
        if self.service == Service::Moodle {
            if let Some(old) = previous.filter(|old| old != &self.token) {
                let _ = remove(&old);
            }
        }
        Ok(())
    }

    pub fn status(&self) -> Value {
        json!({"service":self.service,"id":self.id,"state":self.state,"error":self.error,"origin":self.origin,"progress":*self.progress.lock().unwrap()})
    }

    pub fn cancel(&mut self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.state = "cancelled".into();
    }

    pub fn running(&self) -> bool {
        self.worker
            .as_ref()
            .is_some_and(|worker| !worker.is_finished())
    }
}

impl Drop for Login {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::SeqCst);
        // On app shutdown, let the worker checkpoint/close Chrome before the
        // process exits. Cancel itself is asynchronous and keeps this handle.
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        // A cancelled/failed first sign-in leaves an unused profile; do not
        // retain its secrets. A re-login must never delete the saved profile.
        if self.created && self.state != "connected" {
            let _ = remove(&self.token);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn browser_login_rejects_incompatible_services_and_origins_before_launch() {
        for (service, origin) in [
            ("unknown", "https://school.example"),
            ("omnivox", "https://other.example"),
            ("brightspace", "http://school.example"),
            ("brightspace", "https://user:password@school.example"),
        ] {
            assert!(Login::start(service, "test", origin, None).is_err());
        }
    }

    #[test]
    fn cancelled_login_cannot_save_account() {
        crate::config::tests::with_temp_config(|| {
            let (tx, result) = mpsc::channel();
            let cancelled = Arc::new(AtomicBool::new(false));
            let login = Login {
                progress: Arc::new(Mutex::new(progress::Progress::default())),
                worker: None,
                service: Service::Brightspace,
                id: "new".into(),
                state: "waiting".into(),
                error: None,
                cancelled: cancelled.clone(),
                result,
                token: format!("{PREFIX}{}", "a".repeat(32)),
                created: true,
                origin: "https://school.example".into(),
            };
            drop(login);
            assert!(cancelled.load(Ordering::SeqCst));
            assert!(tx
                .send(Ok(LoginResult::Connected {
                    token: format!("{PREFIX}{}", "a".repeat(32)),
                    url: "https://school.example".into()
                }))
                .is_err());
            assert!(crate::config::Settings::load()
                .account_list("brightspace")
                .is_empty());
        });
    }

    #[test]
    fn login_completion_preserves_other_accounts_and_reports_save_errors() {
        crate::config::tests::with_temp_config(|| {
            let settings = crate::config::Settings {
                moodle: Some(crate::config::MoodleSettings {
                    url: Some("https://moodle.example".into()),
                    token: Some("existing".into()),
                }),
                ..Default::default()
            };
            settings.save().unwrap();
            let (tx, result) = mpsc::channel();
            let mut login = Login {
                progress: Arc::new(Mutex::new(progress::Progress::default())),
                worker: None,
                service: Service::Brightspace,
                id: "new".into(),
                state: "waiting".into(),
                error: None,
                cancelled: Arc::new(AtomicBool::new(false)),
                result,
                token: format!("{PREFIX}{}", "b".repeat(32)),
                created: true,
                origin: "https://school.example".into(),
            };
            let token = format!("{PREFIX}{}", "a".repeat(32));
            tx.send(Ok(LoginResult::Connected {
                token: token.clone(),
                url: "https://school.example".into(),
            }))
            .unwrap();
            login.poll();
            assert_eq!(login.state, "connected");
            assert!(!login.status().to_string().contains(&token));
            let saved = crate::config::Settings::load();
            assert_eq!(saved.moodle().unwrap().token, "existing");
            assert_eq!(
                saved
                    .for_account("brightspace", "new")
                    .brightspace()
                    .unwrap()
                    .token,
                token
            );
            fs::write(crate::config::config_path(), "broken config").unwrap();
            let (tx, result) = mpsc::channel();
            login.result = result;
            login.state = "waiting".into();
            tx.send(Ok(LoginResult::Connected {
                token,
                url: "https://school.example".into(),
            }))
            .unwrap();
            login.poll();
            assert_eq!(login.state, "failed");
            assert_eq!(
                fs::read_to_string(crate::config::config_path()).unwrap(),
                "broken config"
            );
        });
    }

    #[test]
    fn missing_moodle_mobile_endpoint_falls_back_to_manual_without_saving() {
        crate::config::tests::with_temp_config(|| {
            let (tx, result) = mpsc::channel();
            let mut login = Login {
                progress: Arc::new(Mutex::new(progress::Progress::default())),
                worker: None,
                service: Service::Moodle,
                id: "new".into(),
                state: "waiting".into(),
                error: None,
                cancelled: Arc::new(AtomicBool::new(false)),
                result,
                token: format!("{PREFIX}{}", "c".repeat(32)),
                created: true,
                origin: "https://moodle.univ-lille.fr".into(),
            };
            tx.send(Ok(LoginResult::ManualRequired)).unwrap();
            login.poll();
            assert_eq!(login.state, "manual");
            assert_eq!(login.error.as_deref(), Some(moodle::MANUAL_REQUIRED));
            let status = login.status();
            assert_eq!(status["state"], "manual");
            assert_eq!(status["origin"], "https://moodle.univ-lille.fr");
            assert!(crate::config::Settings::load()
                .account_list("moodle")
                .is_empty());
        });
    }
}
