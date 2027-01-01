//! Sign-in is complete only after the selected school confirms access.
use super::{moodle, Browser, Reply, Service, ACCOUNT_CHANGED, RECONNECT};
use serde_json::{json, Value};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

impl Browser {
    pub(super) fn wait_ready(
        &mut self,
        cancelled: &AtomicBool,
        duration: Duration,
    ) -> Result<(), String> {
        let until = Instant::now() + duration;
        while Instant::now() < until {
            if cancelled.load(Ordering::SeqCst) {
                return Err("Cancelled".into());
            }
            if self.child.try_wait().ok().flatten().is_some() {
                return Err("Sign-in browser was closed.".into());
            }
            match self.probe() {
                Ok(()) => {
                    self.checkpoint()?;
                    return Ok(());
                }
                Err(error) if error == ACCOUNT_CHANGED || error == moodle::MANUAL_REQUIRED => {
                    return Err(error)
                }
                Err(_) => {}
            }
            std::thread::sleep(Duration::from_millis(750));
        }
        Err(if self.moodle_sso.is_some() {
            moodle::UNAVAILABLE
        } else {
            RECONNECT
        }
        .into())
    }

    pub(super) fn probe(&mut self) -> Result<(), String> {
        if self.moodle_sso.is_some() {
            if self
                .moodle_sso
                .as_ref()
                .is_some_and(|sso| sso.manual_required())
            {
                return Err(moodle::MANUAL_REQUIRED.into());
            }
            // Also support Moodle's confirmation page, which renders a link
            // instead of an HTTP redirect. Read only the configured school page.
            let site = serde_json::to_string(&self.profile.origin).unwrap();
            let link = self.evaluate(format!("location.href.startsWith({site} + '/admin/tool/mobile/launch.php') ? document.querySelector('a[href^=\"moodlemobile://token=\"]')?.getAttribute('href') : null"))?;
            let sso = self.moodle_sso.as_mut().unwrap();
            if sso.manual_required() {
                return Err(moodle::MANUAL_REQUIRED.into());
            }
            if sso.token.is_none() {
                if let Some(link) = link.as_str() {
                    sso.accept(link)?;
                }
            }
            return if sso.token.is_some() {
                Ok(())
            } else {
                Err(RECONNECT.into())
            };
        }
        let location = self.evaluate("location.href".into())?;
        let url = url::Url::parse(location.as_str().unwrap_or("")).map_err(|_| RECONNECT)?;
        let origin = url.origin().ascii_serialization();
        match self.profile.service {
            Service::Omnivox => self.probe_omnivox(url, origin),
            Service::Canvas => self.probe_canvas(url, origin),
            Service::Brightspace => self.probe_brightspace(url, origin),
            Service::Moodle => self.verify_moodle_session(),
            Service::EcoleDirecte => self.probe_ecoledirecte(url, origin),
            Service::Pronote => self.probe_pronote(url, origin),
        }
    }

    pub(super) fn verify_moodle_session(&mut self) -> Result<(), String> {
        let base = serde_json::to_string(&self.profile.origin).unwrap();
        // Moodle exposes userId in M.cfg, but userid in Web Service responses.
        let identity = self.evaluate(format!(
            "location.href.startsWith({base} + '/') && !document.querySelector('input[type=password],input[autocomplete=one-time-code]') \
             ? String(window.M?.cfg?.userId ?? window.M?.cfg?.userid ?? '') : ''"
        ))?;
        let id = identity
            .as_str()
            .filter(|s| s.parse::<u64>().is_ok_and(|id| id > 0))
            .ok_or(RECONNECT)?;
        if self.profile.identity.as_deref() != Some(id) {
            return Err(ACCOUNT_CHANGED.into());
        }
        Ok(())
    }

    fn probe_omnivox(&mut self, url: url::Url, origin: String) -> Result<(), String> {
        if !crate::config::is_omnivox_host(&origin)
            || url.scheme() != "https"
            || !url.path().starts_with("/Mobl/")
        {
            return Err(RECONNECT.into());
        }
        let ready = self.evaluate(
            "Boolean(window.Skytech?.Commun?.Utils?.HttpRequestWorker?.PostJSON)".into(),
        )?;
        if ready != true {
            return Err(RECONNECT.into());
        }
        // Official MFA may hand the login to another Omnivox subdomain.
        let previous = self.profile.origin.clone();
        self.profile.origin = origin;
        let result = self
            .request(
                "POST",
                "/Mobl/LeaCommun/GetDefaultModel",
                Some(br#"{"AnSession":""}"#),
                Some("application/json"),
                false,
                2 * 1024 * 1024,
            )
            .and_then(Reply::json);
        if !result.as_ref().is_ok_and(|v| v["ListeCours"].is_array()) {
            self.profile.origin = previous;
            return Err(RECONNECT.into());
        }
        let mut home = url;
        home.set_fragment(None);
        self.profile.home = home.to_string();
        Ok(())
    }

    fn probe_canvas(&mut self, url: url::Url, origin: String) -> Result<(), String> {
        if origin != self.profile.origin
            || (url.scheme() != "https" && !origin.starts_with("http://127.0.0.1"))
        {
            return Err(RECONNECT.into());
        }
        if url.path().contains("login") {
            // Some Canvas instances only expose institutional SSO and
            // return 404 on the local /login/canvas page. Fall back to
            // Canvas's /login discovery page, which redirects to that SSO.
            if url.path().ends_with("/login/canvas") {
                if let Ok(status) = self.evaluate(
                    "performance.getEntriesByType('navigation')[0]?.responseStatus".into(),
                ) {
                    if status.as_u64() == Some(404) {
                        let target = format!("{}/login", self.profile.origin.trim_end_matches('/'));
                        let _ = self.call("Page.navigate", json!({"url": target}));
                    }
                }
            }
            return Err(RECONNECT.into());
        }
        let user = self
            .request(
                "GET",
                "/api/v1/users/self",
                None,
                None,
                false,
                2 * 1024 * 1024,
            )?
            .json()?;
        if user.get("id").is_none_or(Value::is_null) {
            return Err(RECONNECT.into());
        }
        self.profile.home = format!("{origin}/");
        Ok(())
    }

    fn probe_brightspace(&mut self, url: url::Url, origin: String) -> Result<(), String> {
        if origin != self.profile.origin
            || !url.path().starts_with("/d2l/")
            || url.path().contains("login")
        {
            return Err(RECONNECT.into());
        }
        let user = self
            .request(
                "GET",
                "/d2l/api/lp/1.49/users/whoami",
                None,
                None,
                false,
                2 * 1024 * 1024,
            )?
            .json()?;
        let identity = user
            .get("Identifier")
            .filter(|v| !v.is_null())
            .ok_or(RECONNECT)?
            .to_string();
        if self
            .profile
            .identity
            .as_ref()
            .is_some_and(|known| known != &identity)
        {
            return Err(ACCOUNT_CHANGED.into());
        }
        let courses = self
            .request(
                "GET",
                "/d2l/api/lp/1.49/enrollments/myenrollments/?orgUnitTypeId=3",
                None,
                None,
                false,
                2 * 1024 * 1024,
            )?
            .json()?;
        if !courses["Items"].is_array() {
            return Err(RECONNECT.into());
        }
        self.profile.identity = Some(identity);
        Ok(())
    }
}
