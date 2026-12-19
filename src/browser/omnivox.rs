//! Official mobile bridge and read-only final-grades navigation.
use super::{discovery::BrowserKind, Browser, Service};
use serde_json::{json, Value};
use std::collections::HashSet;

/// A DevTools binding is visible to other frames, too. Only accept callbacks
/// from a live default context on the official mobile site, for this device.
#[derive(Default)]
pub(super) struct MobileContexts(HashSet<u64>);

impl MobileContexts {
    fn observe(&mut self, event: &Value, device: &Value) -> Option<Value> {
        let params = &event["params"];
        match event["method"].as_str()? {
            "Runtime.executionContextsCleared" => self.0.clear(),
            "Runtime.executionContextDestroyed" => {
                self.0.remove(&params["executionContextId"].as_u64()?);
            }
            "Runtime.executionContextCreated" => {
                let context = &params["context"];
                let id = context["id"].as_u64()?;
                // Never inherit trust if Chromium reuses an ID after navigation.
                self.0.remove(&id);
                let origin = context["origin"].as_str()?;
                if context["auxData"]["isDefault"] == true
                    && origin.starts_with("https://")
                    && crate::config::is_omnivox_host(origin)
                {
                    self.0.insert(id);
                }
            }
            "Runtime.bindingCalled" if params["name"] == "studentMobileState" => {
                if !self.0.contains(&params["executionContextId"].as_u64()?) {
                    return None;
                }
                let raw = params["payload"].as_str().filter(|s| s.len() <= 32768)?;
                let mobile: Value = serde_json::from_str(raw).ok()?;
                let code = mobile["code"].as_str()?;
                if &mobile["device"] == device
                    && code.len() <= 256
                    && code.bytes().all(|b| b.is_ascii_graphic())
                {
                    return Some(mobile);
                }
            }
            _ => {}
        }
        None
    }
}

fn valid_cookie_text(value: &str, max: usize) -> bool {
    !value.is_empty()
        && value.len() <= max
        && !value
            .chars()
            .any(|character| character.is_control() || character == ';')
}

fn valid_cookie_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 100
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == '-'
        })
}

fn valid_omnivox_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && (host == "omnivox.ca" || host.ends_with(".omnivox.ca"))
        && host.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '.' || character == '-'
        })
}

impl Browser {
    pub(super) fn install_mobile_bridge(
        &mut self,
        origin: &str,
        visible: bool,
    ) -> Result<(), String> {
        let script = include_str!("../resources/browser/omnivox.js")
            .replace("__STUDENT_MOBILE_STATE__", &self.profile.mobile.to_string());
        match self.kind {
            BrowserKind::Chromium => {
                self.call("Runtime.addBinding", json!({"name":"studentMobileState"}))?;
                self.call(
                    "Page.addScriptToEvaluateOnNewDocument",
                    json!({"source":script}),
                )?;
            }
            BrowserKind::Firefox => {
                let declaration =
                    format!("(send) => {{ window.studentMobileState = send; {script} }}");
                self.bidi_add_preload(declaration, "studentMobileState")?;
            }
            BrowserKind::Safari => {
                return Err(
                    "Omnivox browser sign-in requires Chrome, Chromium or Firefox; Safari does not support the mobile page bridge."
                        .into(),
                )
            }
        }
        let ua = self.mobile_ua();
        self.call(
            "Network.setUserAgentOverride",
            json!({"userAgent":ua,"platform":"Linux armv8l"}),
        )?;
        self.call(
            "Network.setExtraHTTPHeaders",
            json!({"headers":{"X-User-Agent-Ovx":ua}}),
        )?;
        // Login-page cookies only; a resumed mobile session must not be
        // forced back through the "new login" path.
        if visible {
            self.call(
                "Network.setCookies",
                json!({"cookies":[
                    {"name":"ForceWeb","value":"false","url":origin},
                    {"name":"IndicateurNouveauLogin","value":"true","url":origin}
                ]}),
            )?;
        }
        Ok(())
    }

    pub(super) fn handle_mobile_event(&mut self, event: &Value) -> Result<(), String> {
        let Some(mobile) = self
            .mobile_contexts
            .observe(event, &self.profile.mobile["device"])
        else {
            return Ok(());
        };
        if let Some(home) = mobile["home"].as_str() {
            if let Ok(mut url) = url::Url::parse(home) {
                if url.scheme() == "https"
                    && crate::config::is_omnivox_host(home)
                    && url.path().starts_with("/Mobl/")
                    && url.username().is_empty()
                    && url.password().is_none()
                {
                    url.set_fragment(None);
                    self.profile.home = url.to_string();
                }
            }
        }
        self.profile.mobile = mobile;
        // Do not start a nested reply loop while processing a binding event.
        let ua = self.mobile_ua();
        self.send(
            "Network.setUserAgentOverride",
            json!({"userAgent":ua,"platform":"Linux armv8l"}),
        )?;
        self.send(
            "Network.setExtraHTTPHeaders",
            json!({"headers":{"X-User-Agent-Ovx":ua}}),
        )?;
        Ok(())
    }

    fn mobile_ua(&self) -> String {
        crate::omnivox::mobile_user_agent(
            self.profile.mobile["device"].as_str().unwrap_or(""),
            self.profile.mobile["code"].as_str().unwrap_or(""),
        )
    }

    /// The Notes finales model gives a one-time SID and a Léa frame host. The
    /// SPA opens that frame with cookies scoped to omnivox.ca; reproduce the
    /// same read-only navigation and return the HTML for local extraction.
    pub(super) fn omnivox_notes(&mut self) -> Result<String, String> {
        if self.profile.service != Service::Omnivox {
            return Err("Final grades are only available for Omnivox.".into());
        }
        let config = self.evaluate(
            "JSON.stringify({code:(window.Skytech&&Skytech.Commun&&Skytech.Commun.Application&&Skytech.Commun.Application.ClientConfig&&Skytech.Commun.Application.ClientConfig.CodeClient)||'',env:(window.Skytech&&Skytech.Commun&&Skytech.Commun.Application&&Skytech.Commun.Application.ClientConfig&&Skytech.Commun.Application.ClientConfig.Environnement)||'',lang:(window.Skytech&&Skytech.Commun&&Skytech.Commun.Application&&Skytech.Commun.Application.ClientConfig&&Skytech.Commun.Application.ClientConfig.Langue)||''})".into(),
        )?;
        let config: Value = serde_json::from_str(config.as_str().unwrap_or("{}"))
            .map_err(|_| "Cannot read the Omnivox client configuration.".to_string())?;
        let model = self.evaluate(
            "new Promise(resolve=>{const timer=setTimeout(()=>resolve(null),15000);const done=value=>{clearTimeout(timer);resolve(value)};try{Skytech.Commun.Utils.HttpRequestWorker.PostJSON('/NotesFinales/GetNotesFinalesModel',{},done,()=>done(null))}catch{this&&done(null)}})".into(),
        )?;
        let info = model
            .get("InfosNotesFinalesWebModel")
            .ok_or("Omnivox did not return final grades. Sign in again in the app.")?;
        let sid = info
            .get("SID")
            .and_then(Value::as_str)
            .filter(|sid| valid_cookie_text(sid, 128))
            .ok_or("Omnivox did not return a final-grades session. Sign in again.")?;
        let host = info
            .get("UrlLea")
            .and_then(Value::as_str)
            .filter(|host| valid_omnivox_host(host))
            .ok_or("Omnivox returned an invalid final-grades host.")?;
        let code = config
            .get("code")
            .and_then(Value::as_str)
            .filter(|value| valid_cookie_text(value, 32))
            .unwrap_or("");
        let environment = config
            .get("env")
            .and_then(Value::as_str)
            .filter(|value| valid_cookie_text(value, 32))
            .unwrap_or("");
        let language = config
            .get("lang")
            .and_then(Value::as_str)
            .filter(|value| valid_cookie_text(value, 16))
            .unwrap_or("FRA");
        let environment_initial = environment
            .chars()
            .next()
            .map(|character| character.to_string())
            .unwrap_or_default();
        let mut cookies = vec![
            json!({"name":format!("SessionSky_CheckUserAgent{sid}"),"value":sid,"domain":".omnivox.ca","path":"/","secure":true}),
            json!({"name":"SidLea","value":sid,"domain":".omnivox.ca","path":"/","secure":true}),
            json!({"name":"comn","value":format!("{code}{environment_initial}"),"domain":".omnivox.ca","path":"/","secure":true}),
            json!({"name":"L","value":language,"domain":".omnivox.ca","path":"/","secure":true}),
        ];
        if let (Some(name), Some(value)) = (
            info.get("NomCookieTKS").and_then(Value::as_str),
            info.get("TKSEncrypte").and_then(Value::as_str),
        ) {
            if valid_cookie_name(name) && valid_cookie_text(value, 4096) {
                cookies.push(json!({"name":name,"value":value,"domain":".omnivox.ca","path":"/","secure":true}));
            }
        }
        self.call("Network.setCookies", json!({"cookies":cookies}))?;
        let mut url = url::Url::parse(&format!("https://{host}/cvir/note/Notes.ovx"))
            .map_err(|_| "Invalid Omnivox final-grades address.".to_string())?;
        url.query_pairs_mut()
            .append_pair("ModeAff", "NOTE")
            .append_pair("CheckMsg", "NON")
            .append_pair("SID", sid)
            .append_pair("ServEnsCVIR", "")
            .append_pair("ServEns", "")
            .append_pair("Item", "notefinale")
            .append_pair("L", language);
        self.call("Page.navigate", json!({"url":url.as_str()}))?;
        let _ = self.evaluate(
            "new Promise(resolve=>{if(document.readyState==='complete')resolve(true);else{window.addEventListener('load',()=>resolve(true),{once:true});setTimeout(()=>resolve(false),15000)}})".into(),
        )?;
        let html =
            self.evaluate("document.documentElement?document.documentElement.outerHTML:''".into())?;
        let html = html
            .as_str()
            .ok_or("Omnivox returned an empty final-grades page.")?;
        if html.len() > 512 * 1024 {
            return Err("Omnivox final-grades page is too large.".into());
        }
        if !html.contains("Cote R")
            && !html.contains("Notes finales")
            && !html.contains("Relevé de notes")
        {
            return Err(
                "Omnivox did not return the final-grades page. Sign in again in the app.".into(),
            );
        }
        Ok(html.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_live_omnivox_context_can_update_its_device() {
        let mut contexts = MobileContexts::default();
        let device = json!("saved-device");
        let create = |origin: &str, default: bool| {
            json!({
                "method":"Runtime.executionContextCreated",
                "params":{"context":{"id":7,"origin":origin,"auxData":{"isDefault":default}}}
            })
        };
        let state = json!({"device": device, "code":"rotated"});
        let update = json!({
            "method":"Runtime.bindingCalled",
            "params":{"name":"studentMobileState","executionContextId":7,"payload":state.to_string()}
        });
        for event in [
            create("https://college.omnivox.ca.example", true),
            create("http://college.omnivox.ca", true),
            create("https://college.omnivox.ca", false),
        ] {
            contexts.observe(&event, &device);
            assert!(contexts.observe(&update, &device).is_none());
        }
        for invalidation in [
            json!({"method":"Runtime.executionContextDestroyed","params":{"executionContextId":7}}),
            json!({"method":"Runtime.executionContextsCleared"}),
            create("https://other.example", true),
        ] {
            contexts.observe(&create("https://college.omnivox.ca", true), &device);
            assert!(contexts.observe(&update, &json!("other-device")).is_none());
            assert_eq!(contexts.observe(&update, &device).as_ref(), Some(&state));
            contexts.observe(&invalidation, &device);
            assert!(contexts.observe(&update, &device).is_none());
        }
    }

    #[test]
    fn omnivox_notes_helpers_reject_foreign_hosts_and_bad_cookie_text() {
        assert!(valid_omnivox_host("college.omnivox.ca"));
        assert!(valid_omnivox_host("omnivox.ca"));
        assert!(!valid_omnivox_host("college.example"));
        assert!(!valid_omnivox_host("omnivox.ca.evil"));
        assert!(!valid_omnivox_host("evil.omnivox.ca/path"));
        assert!(valid_cookie_text("abc-DEF_123", 128));
        assert!(!valid_cookie_text("a;b", 128));
        assert!(!valid_cookie_text("a\n", 128));
        assert!(valid_cookie_name("TKSMAIP"));
        assert!(!valid_cookie_name("bad;name"));
    }
}
