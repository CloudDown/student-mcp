//! Moodle mobile SSO wire format. MD5 is required by Moodle's protocol, not
//! used for password storage. Never persist the passport or private app token.
use base64::{engine::general_purpose::STANDARD, Engine};
use md5::{Digest, Md5};
use serde_json::{json, Value};

pub(super) struct Sso {
    site: String,
    passport: String,
    pub token: Option<String>,
    endpoint_missing: bool,
}

const INVALID: &str =
    "Moodle returned an invalid or unrelated sign-in response. Start browser sign-in again.";
pub(super) const UNAVAILABLE: &str = "Moodle browser sign-in did not finish. Check that your school allows the Moodle mobile app, or choose Manual sign-in to try your password.";
pub(super) const MANUAL_REQUIRED: &str =
    "This Moodle does not offer browser sign-in. Sign in with your username and password instead.";

/// 404/410 : ce Moodle n'expose pas le point d'entrée de l'application mobile.
fn missing_endpoint(status: u16) -> bool {
    matches!(status, 404 | 410)
}

impl super::Browser {
    /// Intercept the app callback before the browser can open an external handler.
    /// Use send, not call: the protocol reply loop is already handling an event.
    pub(super) fn handle_moodle_redirect(&mut self, params: &Value) -> Result<(), String> {
        let status = params["responseStatusCode"]
            .as_u64()
            .and_then(|status| u16::try_from(status).ok());
        let Some(sso) = &mut self.moodle_sso else {
            return Ok(());
        };
        sso.observe_status(status);
        if sso.manual_required() {
            self.send(
                "Fetch.failRequest",
                json!({"requestId":params["requestId"],"errorReason":"Aborted"}),
            )?;
            return Ok(());
        }
        let location = params["responseHeaders"]
            .as_array()
            .and_then(|headers| {
                headers.iter().find(|header| {
                    header["name"]
                        .as_str()
                        .is_some_and(|name| name.eq_ignore_ascii_case("location"))
                })
            })
            .and_then(|header| header["value"].as_str());
        if let Some(callback) = location.filter(|s| s.starts_with("moodlemobile:")) {
            let result = sso.accept(callback);
            self.send(
                "Fetch.failRequest",
                json!({"requestId":params["requestId"],"errorReason":"Aborted"}),
            )?;
            result
        } else {
            self.send(
                "Fetch.continueRequest",
                json!({"requestId":params["requestId"]}),
            )?;
            Ok(())
        }
    }
}

impl Sso {
    pub fn new(site: &str) -> Self {
        Self {
            site: site.into(),
            passport: crate::config::random_hex(32),
            token: None,
            endpoint_missing: false,
        }
    }

    /// Un statut de réponse observé pendant la navigation confirme que le
    /// point d'entrée mobile est absent (404/410). Les autres statuts ne
    /// prouvent rien et ne doivent pas déclencher le repli manuel.
    pub(super) fn observe_status(&mut self, status: Option<u16>) {
        if status.is_some_and(missing_endpoint) {
            self.endpoint_missing = true;
        }
    }

    pub(super) fn manual_required(&self) -> bool {
        self.endpoint_missing
    }

    pub fn launch_url(&self) -> String {
        let mut url =
            url::Url::parse(&format!("{}/admin/tool/mobile/launch.php", self.site)).unwrap();
        url.query_pairs_mut()
            .append_pair("service", "moodle_mobile_app")
            .append_pair("passport", &self.passport)
            .append_pair("urlscheme", "moodlemobile");
        url.into()
    }

    /// Le site refuse-t-il le point d'entrée de l'application mobile ? Un Moodle
    /// dont le service mobile est désactivé répond 404/410 : ouvrir `launch.php`
    /// dans le navigateur ne montrerait qu'une page d'erreur, sans jeton.
    pub fn unavailable(&self) -> bool {
        let agent = ureq::AgentBuilder::new()
            .timeout(std::time::Duration::from_secs(6))
            .redirects(0)
            .user_agent(crate::session::BROWSER_UA)
            .build();
        match agent.get(&self.launch_url()).call() {
            Err(ureq::Error::Status(code, _)) => missing_endpoint(code),
            _ => false,
        }
    }

    pub fn accept(&mut self, callback: &str) -> Result<(), String> {
        let encoded = callback
            .strip_prefix("moodlemobile://token=")
            .ok_or(INVALID)?;
        if self.token.is_some() || encoded.len() > 2048 {
            return Err(INVALID.into());
        }
        let decoded = STANDARD.decode(encoded).map_err(|_| INVALID)?;
        let text = std::str::from_utf8(&decoded).map_err(|_| INVALID)?;
        let fields: Vec<_> = text.split(":::").collect();
        let expected = format!(
            "{:x}",
            Md5::digest(format!("{}{}", self.site, self.passport))
        );
        if !(2..=3).contains(&fields.len())
            || !crate::config::token_matches(&expected, fields.first().copied())
            || fields[1].len() != 32
            || !fields[1].bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(INVALID.into());
        }
        self.token = Some(fields[1].into());
        self.passport.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn callback(sso: &Sso, private: bool) -> String {
        let hash = format!("{:x}", Md5::digest(format!("{}{}", sso.site, sso.passport)));
        format!(
            "moodlemobile://token={}",
            STANDARD.encode(format!(
                "{hash}:::{}{}",
                "a".repeat(32),
                if private { ":::private-secret" } else { "" }
            ))
        )
    }

    #[test]
    fn missing_endpoint_is_only_404_and_410() {
        assert!(missing_endpoint(404));
        assert!(missing_endpoint(410));
        for status in [200, 301, 302, 303, 403, 500] {
            assert!(!missing_endpoint(status), "{status} ne prouve rien");
        }
    }

    #[test]
    fn observed_response_marks_only_404_and_410_as_manual_fallback() {
        let mut sso = Sso::new("https://school.example");
        assert!(!sso.manual_required());
        for status in [Some(200), Some(302), Some(403), Some(500), None] {
            sso.observe_status(status);
            assert!(!sso.manual_required(), "{status:?} ne prouve rien");
        }
        sso.observe_status(Some(404));
        assert!(sso.manual_required());
        let mut sso = Sso::new("https://school.example");
        sso.observe_status(Some(410));
        assert!(sso.manual_required());
    }

    #[test]
    fn unavailable_probe_detects_only_404_and_410_over_http() {
        use tiny_http::{Response, Server};
        let server = Server::http("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", server.server_addr());
        let worker = std::thread::spawn(move || {
            for status in [404u16, 410, 302, 200] {
                let request = server.recv().unwrap();
                request
                    .respond(Response::from_string("").with_status_code(status))
                    .unwrap();
            }
        });
        let sso = Sso::new(&origin);
        assert!(sso.unavailable());
        assert!(sso.unavailable());
        assert!(!sso.unavailable());
        assert!(!sso.unavailable());
        worker.join().unwrap();
    }

    #[test]
    #[ignore = "réseau réel : dépend de deux Moodle scolaires"]
    fn launch_endpoint_detection_on_real_sites() {
        // Lille a désactivé le service mobile ; Polytechnique le sert.
        assert!(Sso::new("https://moodle.univ-lille.fr").unavailable());
        assert!(!Sso::new("https://moodle.polymtl.ca").unavailable());
    }

    #[test]
    fn sso_launch_and_one_time_callback_for_target_sites_and_subdirectories() {
        for site in [
            "https://studium.umontreal.ca",
            "https://moodle.polymtl.ca",
            "https://school.example/moodle",
        ] {
            for private in [false, true] {
                let mut sso = Sso::new(site);
                let url = url::Url::parse(&sso.launch_url()).unwrap();
                assert_eq!(
                    url.path(),
                    format!(
                        "{}/admin/tool/mobile/launch.php",
                        url::Url::parse(site).unwrap().path().trim_end_matches('/')
                    )
                );
                assert!(url
                    .query_pairs()
                    .any(|(k, v)| k == "service" && v == "moodle_mobile_app"));
                let reply = callback(&sso, private);
                sso.accept(&reply).unwrap();
                assert_eq!(
                    sso.token.as_deref(),
                    Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
                );
                assert!(sso.passport.is_empty());
                assert!(sso.accept(&reply).is_err());
            }
        }
    }

    #[test]
    fn sso_rejects_foreign_passports_sites_and_malformed_callbacks_without_leaking_secrets() {
        let sso = Sso::new("https://school.example");
        let foreign = callback(&sso, true);
        for reply in [
            foreign,
            "moodlemobile://token=bad-private-secret".into(),
            format!(
                "moodlemobile://token={}",
                STANDARD.encode("bad:::private-secret")
            ),
            "https://school.example/?token=private-secret".into(),
            format!("moodlemobile://token={}", "a".repeat(4096)),
        ] {
            let mut target = Sso::new("https://other.example");
            let error = target.accept(&reply).unwrap_err();
            assert!(!error.contains("private-secret"));
            assert!(target.token.is_none());
        }
    }
}
