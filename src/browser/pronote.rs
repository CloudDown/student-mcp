//! Pronote interactive sign-in capture and protocol session snapshot.
use super::{discovery::BrowserKind, Browser, Service, ACCOUNT_CHANGED, RECONNECT};
use serde_json::{json, Value};

const CAPTURE: &str = include_str!("../resources/browser/pronote.js");

impl Browser {
    pub(super) fn install_pronote_capture(&mut self) -> Result<(), String> {
        if self.profile.service != Service::Pronote {
            return Ok(());
        }
        match self.kind {
            BrowserKind::Chromium => {
                self.call(
                    "Page.addScriptToEvaluateOnNewDocument",
                    json!({"source": CAPTURE}),
                )?;
            }
            BrowserKind::Firefox => {
                let declaration = format!("(send) => {{ {CAPTURE} }}");
                self.bidi_add_preload(declaration, "studentPronote")?;
            }
            BrowserKind::Safari => {
                return Err(
                    "Pronote browser sign-in requires Chrome, Chromium or Firefox; Safari cannot capture the Pronote session."
                        .into(),
                )
            }
        }
        Ok(())
    }

    pub(super) fn probe_pronote(&mut self, url: url::Url, origin: String) -> Result<(), String> {
        if origin != self.profile.origin
            || !(url.scheme() == "https" || origin.starts_with("http://127.0.0.1"))
            || !url.path().contains("/pronote/")
        {
            return Err(RECONNECT.into());
        }
        let expected =
            serde_json::to_string(&self.profile.origin).unwrap_or_else(|_| "\"\"".into());
        let expression = format!(
            r#"(() => {{
  try {{
    if (location.origin !== {expected}) return '';
    if (document.querySelector('input[type=password]')) return '';
    const c = window.GApplication && window.GApplication.communication;
    if (!c || !Number(c.NumeroDeSession) || !c.cleAES || !c.ivAES) return '';
    if (typeof c.cleAES.data !== 'string' || typeof c.ivAES.data !== 'string') return '';
    const captured = window.__studentMcpPronote || {{}};
    const responses = captured.responses || {{}};
    const fp = responses.FonctionParametres && responses.FonctionParametres.dataSec && responses.FonctionParametres.dataSec.data;
    const pu = responses.ParametresUtilisateur && responses.ParametresUtilisateur.dataSec && responses.ParametresUtilisateur.dataSec.data;
    if (!fp || !fp.General || !pu || !pu.ressource || !captured.endpoint) return '';
    try {{ c.desactiverPolling && c.desactiverPolling(); }} catch {{}}
    const conv = s => Array.from(s, ch => ch.charCodeAt(0) & 255);
    return JSON.stringify({{
      endpoint: captured.endpoint,
      session: Number(c.NumeroDeSession),
      genre: Number(c.GenreEspace),
      order: Number(c.NumeroOrdreCommunication),
      key: conv(c.cleAES.data),
      iv: conv(c.ivAES.data),
      ressource: pu.ressource,
      general: {{
        PremierLundi: fp.General.PremierLundi,
        ListePeriodes: fp.General.ListePeriodes
      }},
      user: pu.ressource.L || ''
    }});
  }} catch {{ return ''; }}
}})()"#
        );
        let raw = self.evaluate(expression)?;
        let text = raw
            .as_str()
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| RECONNECT.to_string())?;
        let session: Value = serde_json::from_str(text).map_err(|_| RECONNECT.to_string())?;
        let endpoint = session["endpoint"]
            .as_str()
            .filter(|endpoint| {
                url::Url::parse(endpoint).ok().is_some_and(|parsed| {
                    parsed.origin().ascii_serialization() == self.profile.origin
                        && parsed.path().starts_with("/pronote")
                        && parsed.username().is_empty()
                        && parsed.password().is_none()
                })
            })
            .ok_or_else(|| RECONNECT.to_string())?;
        let key = session["key"].as_array().is_some_and(|key| {
            key.len() == 32 && key.iter().all(|b| b.as_u64().is_some_and(|b| b <= 255))
        });
        let iv = session["iv"].as_array().is_some_and(|iv| {
            iv.len() == 16 && iv.iter().all(|b| b.as_u64().is_some_and(|b| b <= 255))
        });
        if !key
            || !iv
            || session["session"].as_i64().is_none_or(|id| id <= 0)
            || session["order"].as_i64().is_none_or(|order| order <= 0)
            || !session["ressource"].is_object()
            || !session["general"]["ListePeriodes"].is_array()
            || !session["general"]["PremierLundi"].is_object()
            || endpoint.is_empty()
        {
            return Err(RECONNECT.into());
        }
        let identity = session["ressource"]
            .get("N")
            .and_then(Value::as_str)
            .or_else(|| session["ressource"].get("L").and_then(Value::as_str))
            .ok_or_else(|| RECONNECT.to_string())?
            .to_string();
        if self
            .profile
            .identity
            .as_ref()
            .is_some_and(|known| known != &identity)
        {
            return Err(ACCOUNT_CHANGED.into());
        }
        self.profile.identity = Some(identity);
        self.profile.home = format!("{}/pronote/eleve.html", self.profile.origin);
        self.profile.session = Some(session);
        Ok(())
    }
}
