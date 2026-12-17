//! Official mobile sign-in, MFA, cookie handoff and verified account persistence.
use super::{mobile_user_agent, OmnivoxClient};
use crate::config::{is_omnivox_host, OmnivoxConfig};
use crate::session;
use cookie_store::CookieStore;
use serde_json::{json, Value};
use std::time::Duration;

fn new_device_id() -> String {
    crate::config::random_hex(20)
}

fn omnivox_cookie_domain(url: &str) -> Option<&'static str> {
    let host = url::Url::parse(url).ok()?.host_str()?.to_ascii_lowercase();
    (host == "omnivox.ca" || host.ends_with(".omnivox.ca")).then_some("omnivox.ca")
}

pub fn activate(
    settings: &mut crate::config::Settings,
    url: &str,
    token: &str,
) -> Result<String, String> {
    let token = token.trim();
    if token.is_empty() {
        return Err("Enter your Omnivox student number and password, or an MCP access key in advanced options.".into());
    }
    let base_url = crate::config::normalize_omnivox_url(url)?;
    if !is_omnivox_host(&base_url) && token.chars().any(char::is_whitespace) {
        return Err("Enter the Omnivox MCP access key, without the Bearer prefix.".into());
    }
    persist(settings, &base_url, token, None, None)
}

pub fn activate_login(
    settings: &mut crate::config::Settings,
    url: &str,
    username: &str,
    password: &str,
) -> Result<LoginOutcome, String> {
    if username.trim().is_empty() || password.is_empty() {
        return Err("Enter your Omnivox student number and password.".into());
    }
    let base_url = crate::config::normalize_omnivox_url(url)?;
    if !is_omnivox_host(&base_url) {
        return Err("Use your college Omnivox address, e.g. https://cegepxxx.omnivox.ca.".into());
    }
    login_session(settings, &base_url, username.trim(), password)
}

pub enum LoginOutcome {
    Connected(String),
    VerificationRequired(Box<PendingLogin>),
}

/// The pending session never contains the password and stays in memory until
/// verification succeeds or the user cancels.
pub struct PendingLogin {
    session: LoginSession,
    method_id: String,
    pub prompt: String,
    pub can_resend: bool,
    pub expired: bool,
}

impl PendingLogin {
    pub fn verify(
        &mut self,
        settings: &mut crate::config::Settings,
        code: &str,
    ) -> Result<String, String> {
        if self.expired {
            return Err("The Omnivox verification session expired. Sign in again.".into());
        }
        let code = code.trim();
        if code.len() != 6 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err("Enter the 6-digit security code from Omnivox.".into());
        }
        let page_url = url::Url::parse(&self.session.current)
            .map_err(|_| "Invalid Omnivox verification address.")?;
        let tksm_cookie = self
            .session
            .jar
            .get_request_values(&page_url)
            .find(|(name, _)| name.starts_with("TKSM"))
            .map(|(name, value)| (name.to_string(), decode_cookie(value)));
        let tksm = tksm_cookie
            .as_ref()
            .map(|(_, value)| value.as_str())
            .unwrap_or_default();
        let reply = self.api(
            "/api/mfa/login/validate/code",
            Some(json!({
                "idUserValidationMethod": self.method_id,
                "tksm": tksm,
                "code": code,
                "saveDevice": false
            })),
        )?;
        match reply.get("result").and_then(Value::as_str) {
            Some("Valid") => {
                // The code is consumed. A failure while completing the handoff
                // must restart login, rather than submit that code a second time.
                self.expired = true;
                let target = reply.get("url")
                    .and_then(Value::as_str)
                    .filter(|url| !url.is_empty())
                    .ok_or("Omnivox did not return a login continuation. Sign in again.")?;
                let target = self.session.begin_handoff(target)?;
                let olt = reply.get("olt")
                    .and_then(Value::as_str)
                    .filter(|token| !token.is_empty())
                    .ok_or("Omnivox did not return a login token. Sign in again.")?;
                // The official MFA client writes this cookie in JavaScript
                // before navigating to reply.url (it is not a Set-Cookie).
                // It uses domain=omnivox.ca, which also covers a handoff to
                // another college subdomain.
                let domain = omnivox_cookie_domain(&self.session.current)
                    .map(|domain| format!("; Domain={domain}"))
                    .unwrap_or_default();
                self.session.jar.parse(&format!("olt={}; Path=/{domain}", encode_cookie(olt)), &page_url)
                    .map_err(|_| "Omnivox returned an invalid login cookie. Sign in again.")?;
                if let Some((name, _)) = tksm_cookie {
                    let _ = self.session.jar.parse(&format!("{name}=; Path=/; Max-Age=0"), &page_url);
                }
                // The mobile login handoff puts its persistent token in the
                // fragment, which is client-side only.
                self.session.remember_fragment_token(&target)?;
                let response = self.session.get(&target)?;
                let html = self.session.follow(response, target)?;
                self.session.check_authenticated_page(&html)?;
                // A web session is not accepted by /Mobl/. Complete the mobile
                // initialisation that also yields the AuthHash for the UA.
                self.session.establish_mobile_session()?;
                persist(
                    settings,
                    &self.session.base_url,
                    &self.session.cookie_header()?,
                    Some(&self.session.device_id),
                    Some(&self.session.auth_hash),
                )
            }
            Some("SessionExpired") => {
                self.expired = true;
                Err("The Omnivox verification session expired. Sign in again.".into())
            }
            Some("TooManyAttempts") => {
                self.expired = true;
                Err("Omnivox blocked further code attempts. Wait a few minutes, then sign in again.".into())
            }
            Some(_) => Err("The security code is invalid or has expired. Try the latest code or request a new one.".into()),
            None => Err("Omnivox did not return a verification result. Try again.".into()),
        }
    }

    pub fn resend(&mut self) -> Result<String, String> {
        if self.expired || !self.can_resend {
            return Err("A new code cannot be requested for this verification session.".into());
        }
        let reply = self.api(
            "/api/mfa/login/resend-code",
            Some(json!({ "idUserValidationMethod": self.method_id })),
        )?;
        match reply.get("result").and_then(Value::as_str) {
            Some("SessionExpired") => {
                self.expired = true;
                Err("The Omnivox verification session expired. Sign in again.".into())
            }
            Some("TooManyResend") => Err("Omnivox has reached its code resend limit. Wait a few minutes before requesting another code.".into()),
            Some(_) => Ok("A new security code was sent. Use the most recent code.".into()),
            None => Err("Omnivox did not confirm sending a new code. Try again.".into()),
        }
    }

    fn api(&mut self, path: &str, body: Option<Value>) -> Result<Value, String> {
        match self.session.json(path, body) {
            Ok(value) => Ok(value),
            Err((expired, message)) => {
                self.expired |= expired;
                Err(message)
            }
        }
    }
}

fn decode_cookie(value: &str) -> String {
    // Cookie decoding is decodeURIComponent, not form decoding: '+' is literal.
    url::form_urlencoded::parse(format!("v={}", value.replace('+', "%2B")).as_bytes())
        .next()
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default()
}

fn encode_cookie(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

fn persist(
    settings: &mut crate::config::Settings,
    base_url: &str,
    token: &str,
    device_id: Option<&str>,
    auth_hash: Option<&str>,
) -> Result<String, String> {
    // An empty AuthHash is not a value; keep the key absent instead.
    let auth_hash = auth_hash.filter(|hash| !hash.trim().is_empty());
    let client = OmnivoxClient::new(OmnivoxConfig {
        base_url: base_url.to_string(),
        token: token.into(),
        device_id: device_id.map(str::to_string),
        auth_hash: auth_hash.map(str::to_string),
    });
    client.status()?;
    let mut updated = settings.clone();
    updated.omnivox = Some(crate::config::OmnivoxSettings {
        url: Some(base_url.into()),
        token: Some(token.into()),
        device_id: device_id.map(str::to_string),
        auth_hash: auth_hash.map(str::to_string),
    });
    updated.save_service("omnivox").map_err(|error| {
        format!("Cannot save Omnivox credentials to the private config file: {error}")
    })?;
    *settings = updated;
    Ok(if is_omnivox_host(base_url) {
        "Omnivox connected.".into()
    } else {
        "Omnivox connected (through the MCP gateway).".into()
    })
}

struct LoginSession {
    base_url: String,
    current: String,
    device_id: String,
    auth_hash: String,
    agent: ureq::Agent,
    jar: CookieStore,
}

impl LoginSession {
    /// Only a successful MFA reply may switch the college origin. Password/code
    /// POSTs and subsequent redirects remain restricted to the selected origin.
    fn begin_handoff(&mut self, target: &str) -> Result<String, String> {
        let target = session::resolve_url(&self.current, target)?;
        let base = url::Url::parse(&self.base_url).map_err(|_| "Invalid Omnivox address.")?;
        let next = url::Url::parse(&target).map_err(|_| "Invalid Omnivox redirect.")?;
        let official = |url: &url::Url| {
            url.scheme() == "https"
                && url.port_or_known_default() == Some(443)
                && crate::config::is_omnivox_host(url.as_str())
        };
        if !next.username().is_empty()
            || next.password().is_some()
            || (base.origin() != next.origin() && !(official(&base) && official(&next)))
        {
            return Err("Omnivox redirected the login away from the college site.".into());
        }
        self.base_url = next.origin().ascii_serialization();
        Ok(target)
    }

    fn resolve(&self, target: &str) -> Result<String, String> {
        let next = session::resolve_url(&self.current, target)?;
        let base = url::Url::parse(&self.base_url).map_err(|_| "Invalid Omnivox address.")?;
        let parsed = url::Url::parse(&next).map_err(|_| "Invalid Omnivox redirect.")?;
        if base.origin() != parsed.origin()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err("Omnivox redirected the login away from the college site.".into());
        }
        Ok(next)
    }

    fn user_agent(&self) -> String {
        mobile_user_agent(&self.device_id, &self.auth_hash)
    }

    fn get(&self, target: &str) -> Result<ureq::Response, String> {
        let target = self.resolve(target)?;
        let user_agent = self.user_agent();
        send(
            self.agent
                .get(&target)
                .set("Accept", "text/html,application/xhtml+xml")
                .set("User-Agent", &user_agent)
                .set("X-User-Agent-Ovx", &user_agent)
                .set("Cookie", &self.cookies_for(&target)?),
        )
    }

    fn merge_cookies(&mut self, response: &ureq::Response, target: &str) -> Result<(), String> {
        let url = url::Url::parse(target).map_err(|_| "Invalid Omnivox cookie address.")?;
        for header in response.all("set-cookie") {
            // In particular, the MFA page expires `omt` with a nonempty value.
            // Replaying that deletion as a live cookie makes the MFA API return 401.
            let _ = self.jar.parse(header, &url);
        }
        Ok(())
    }

    fn cookies_for(&self, target: &str) -> Result<String, String> {
        let url = url::Url::parse(target).map_err(|_| "Invalid Omnivox cookie address.")?;
        Ok(self
            .jar
            .get_request_values(&url)
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; "))
    }

    fn remember_login_token(&mut self, target: &str, token: &str) -> Result<(), String> {
        if token.is_empty() {
            return Err("Omnivox returned an invalid login token. Sign in again.".into());
        }
        let url = url::Url::parse(target).map_err(|_| "Invalid Omnivox login address.")?;
        self.jar
            .parse(
                &format!(
                    "LoginTokenAuthentification={}; Path=/",
                    encode_cookie(token)
                ),
                &url,
            )
            .map_err(|_| "Omnivox returned an invalid login cookie. Sign in again.".to_string())?;
        Ok(())
    }

    /// The mobile app receives its persistent login token in the URL fragment
    /// (`#...Token=...`) and writes it as a cookie in JavaScript. Fragments are
    /// never sent to the server, so the HTTP client must do that write itself.
    fn remember_fragment_token(&mut self, target: &str) -> Result<(), String> {
        let Some(fragment) = url::Url::parse(target)
            .ok()
            .and_then(|url| url.fragment().map(str::to_string))
        else {
            return Ok(());
        };
        let token = url::form_urlencoded::parse(fragment.as_bytes())
            .find(|(name, value)| name.eq_ignore_ascii_case("token") && !value.is_empty())
            .map(|(_, value)| value.into_owned());
        match token {
            Some(token) => self.remember_login_token(target, &token),
            None => Ok(()),
        }
    }

    /// The mobile app calls /Mobl/App/Initialisation right after login. It
    /// returns the AuthHash that must replace `Code=` in the OVX user agent,
    /// and proves that the session is valid for the mobile API.
    fn establish_mobile_session(&mut self) -> Result<(), String> {
        let model = self
            .json("/Mobl/App/Initialisation", Some(json!({})))
            .map_err(|(_, message)| message)?;
        if model
            .get("NaviguerPage")
            .and_then(Value::as_str)
            .is_some_and(|page| page.to_ascii_lowercase().contains("error"))
        {
            return Err(
                "Omnivox blocked the request. Complete any required document or survey in the portal, then retry."
                    .into(),
            );
        }
        // A logged-out call still returns 200 with every field null, so the
        // body must prove the session: a user, an offer, or an AuthHash.
        let hash = model
            .get("AuthHash")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|hash| !hash.is_empty() && hash.len() <= 256)
            .filter(|hash| hash.bytes().all(|byte| byte.is_ascii_graphic()));
        let connected = hash.is_some()
            || model.get("Utilisateur").is_some_and(|user| !user.is_null())
            || model
                .get("OffreService")
                .is_some_and(|offer| !offer.is_null())
            || model
                .get("Username")
                .and_then(Value::as_str)
                .is_some_and(|name| !name.trim().is_empty());
        if !connected {
            return Err(
                "Omnivox did not confirm the mobile session. Sign in again in the app.".into(),
            );
        }
        if let Some(hash) = hash {
            self.auth_hash = hash.to_string();
        }
        Ok(())
    }

    fn follow(
        &mut self,
        mut response: ureq::Response,
        mut current: String,
    ) -> Result<String, String> {
        for _ in 0..=8 {
            self.remember_fragment_token(&current)?;
            self.merge_cookies(&response, &current)?;
            self.current = current;
            if (300..400).contains(&response.status()) {
                let location = response
                    .header("location")
                    .ok_or("Omnivox returned an incomplete redirect.")?;
                current = self.resolve(location)?;
                // Never replay a password or a code, including on 307/308.
                response = self.get(&current)?;
            } else if response.status() == 200 {
                return response
                    .into_string()
                    .map_err(|_| "Omnivox returned an unreadable login page.".into());
            } else {
                return Err(format!(
                    "Omnivox returned HTTP {} during login. Try again.",
                    response.status()
                ));
            }
        }
        Err("Omnivox returned too many login redirects. Try again.".into())
    }

    fn json(&mut self, path: &str, body: Option<Value>) -> Result<Value, (bool, String)> {
        let target = self.resolve(path).map_err(|message| (false, message))?;
        let user_agent = self.user_agent();
        let mut request = if body.is_some() {
            self.agent.post(&target)
        } else {
            self.agent.get(&target)
        }
        .set("Accept", "application/json")
        .set("Origin", &self.base_url)
        .set("Referer", &self.current)
        .set("User-Agent", &user_agent)
        .set("X-User-Agent-Ovx", &user_agent)
        .set("X-Requested-With", "XMLHttpRequest")
        .set(
            "Cookie",
            &self
                .cookies_for(&target)
                .map_err(|message| (false, message))?,
        );
        let page_url = url::Url::parse(&self.current)
            .map_err(|_| (false, "Invalid Omnivox verification address.".into()))?;
        if let Some((_, token)) = self
            .jar
            .get_request_values(&page_url)
            .find(|(name, _)| *name == "XSRF-REQUEST-TOKEN")
        {
            request = request.set("X-XSRF-TOKEN", &decode_cookie(token));
        }
        let response = match body {
            Some(body) => request.send_json(body),
            None => request.call(),
        };
        let response = match response {
            Ok(response) | Err(ureq::Error::Status(_, response)) => response,
            Err(_) => {
                return Err((
                    false,
                    "Cannot reach Omnivox. Check your Internet connection and try again.".into(),
                ))
            }
        };
        self.merge_cookies(&response, &target)
            .map_err(|message| (false, message))?;
        if matches!(response.status(), 401 | 403) {
            return Err((
                true,
                format!(
                    "Omnivox refused the sign-in request (HTTP {}). Sign in again.",
                    response.status()
                ),
            ));
        }
        if (300..400).contains(&response.status()) {
            return Err((
                true,
                "Omnivox redirected the sign-in request. Sign in again.".into(),
            ));
        }
        if response.status() != 200 {
            return Err((
                false,
                format!(
                    "Omnivox returned HTTP {} during verification. Try again.",
                    response.status()
                ),
            ));
        }
        response.into_json().map_err(|_| {
            (
                false,
                "Omnivox did not return a verification response. Try again.".into(),
            )
        })
    }

    fn check_authenticated_page(&self, html: &str) -> Result<(), String> {
        if omnivox_mfa_page(&self.current, html) {
            return Err(
                "Omnivox still requires identity validation. Sign in again to request a new code."
                    .into(),
            );
        }
        // Only a login page means the credentials were refused. Portal pages
        // can embed harmless password inputs (account settings, hidden modals).
        if omnivox_login_page(&self.current) && session::html_has_password_field(html) {
            return Err(
                "Omnivox refused the login. Check your student number and password.".into(),
            );
        }
        Ok(())
    }

    fn cookie_header(&self) -> Result<String, String> {
        let header = self.cookies_for(&format!("{}/Mobl/", self.base_url))?;
        if header.is_empty() {
            return Err("Omnivox did not return a session cookie.".into());
        }
        Ok(header)
    }
}

fn login_session(
    settings: &mut crate::config::Settings,
    base_url: &str,
    username: &str,
    password: &str,
) -> Result<LoginOutcome, String> {
    let device_id = new_device_id();
    let login_agent = mobile_user_agent(&device_id, "");
    let mut session = LoginSession {
        base_url: base_url.into(),
        // The mobile app signs in through this page. The same credentials on
        // /Login/Account/Login create a web session that /Mobl/ rejects.
        current: format!(
            "{base_url}/intr/Module/Identification/Login/Mobile/LoginMobile.aspx?typeUtilisateur=Etudiant"
        ),
        device_id: device_id.clone(),
        auth_hash: String::new(),
        agent: ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(30))
            .redirects(0)
            .user_agent(&login_agent)
            .build(),
        jar: CookieStore::default(),
    };
    let response = session.get(&session.current)?;
    let html = session.follow(response, session.current.clone())?;
    if !session::html_has_password_field(&html) {
        return Err(
            "This Omnivox site did not show a student password form. Check the college address."
                .into(),
        );
    }
    let (action, body) = omnivox_login_form(&html, username, password)?;
    let post_url = session.resolve(&action)?;
    // These two cookies are written by LoginMobile.js before submitting. They
    // tell Omnivox to open a mobile session instead of a web session.
    let page_url = url::Url::parse(&post_url).map_err(|_| "Invalid Omnivox login address.")?;
    let _ = session.jar.parse("ForceWeb=false; Path=/", &page_url);
    let _ = session
        .jar
        .parse("IndicateurNouveauLogin=true; Path=/", &page_url);
    let user_agent = session.user_agent();
    let posted = send_form(
        session
            .agent
            .post(&post_url)
            .set("Content-Type", "application/x-www-form-urlencoded")
            .set("Cookie", &session.cookies_for(&post_url)?)
            .set("Origin", base_url)
            .set("Referer", &session.current)
            .set("User-Agent", &user_agent)
            .set("X-User-Agent-Ovx", &user_agent),
        &body,
    )?;
    let html = session.follow(posted, post_url)?;
    if let Some(method_id) = verification_method_id(&session.current) {
        let model = session
            .json(&format!("/api/mfa/login/validate-method/{method_id}"), None)
            .map_err(|(_, message)| message)?;
        let method_type = model
            .get("methodType")
            .and_then(Value::as_str)
            .unwrap_or("");
        let destination = model.get("data").and_then(Value::as_str).unwrap_or("");
        let prompt = match method_type {
            "E" | "E2" => format!(
                "Enter the 6-digit security code sent by email{}.",
                if destination.is_empty() {
                    String::new()
                } else {
                    format!(" to {destination}")
                }
            ),
            "M" => "Enter the 6-digit security code sent to your Omnivox Mobile app.".into(),
            "T" | "J" => "Enter the 6-digit code from your authenticator or security token.".into(),
            "CT" => "Enter the 6-digit security code provided by your college.".into(),
            _ => {
                return Err(
                    "This Omnivox identity verification method is not supported by the app.".into(),
                )
            }
        };
        return Ok(LoginOutcome::VerificationRequired(Box::new(PendingLogin {
            session,
            method_id,
            prompt,
            can_resend: matches!(method_type, "E" | "E2" | "M"),
            expired: false,
        })));
    }
    session.check_authenticated_page(&html)?;
    session.establish_mobile_session()?;
    persist(
        settings,
        base_url,
        &session.cookie_header()?,
        Some(&session.device_id),
        Some(&session.auth_hash),
    )
    .map(LoginOutcome::Connected)
}

fn verification_method_id(current: &str) -> Option<String> {
    let parsed = url::Url::parse(current).ok()?;
    let id = parsed
        .path()
        .strip_prefix("/apps/mfa/login/validate-method/")?;
    (!id.is_empty()
        && id.len() <= 256
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    .then(|| id.to_string())
}

fn omnivox_login_page(current: &str) -> bool {
    let path = url::Url::parse(current)
        .map(|url| url.path().to_ascii_lowercase())
        .unwrap_or_default();
    path.contains("loginmobile.aspx") || path.contains("login.aspx") || path.contains("/login/")
}

fn omnivox_mfa_page(current: &str, html: &str) -> bool {
    let path = url::Url::parse(current)
        .map(|url| url.path().to_ascii_lowercase())
        .unwrap_or_default();
    if path.starts_with("/apps/mfa") || path.contains("/mfa/") {
        return true;
    }
    // Portal menus can link to MFA settings after a successful login. Only
    // treat the page as a challenge when the challenge copy AND a six-digit
    // input are both present.
    let lower = html.to_lowercase();
    let challenge_copy = lower.contains("validation d'identité")
        || lower.contains("validation d’identité")
        || lower.contains("code de sécurité")
        || lower.contains("code de securite");
    challenge_copy
        && (lower.contains("6 chiffres")
            || lower.contains("6-digit")
            || lower.contains("inputmode=\"numeric\"")
            || lower.contains("maxlength=\"6\""))
}

fn first_form(html: &str) -> &str {
    let lower = html.to_ascii_lowercase();
    let Some(start) = lower.find("<form") else {
        return html;
    };
    let rest = &html[start..];
    let end = rest
        .to_ascii_lowercase()
        .find("</form>")
        .unwrap_or(rest.len());
    &rest[..end]
}

fn omnivox_login_form(
    html: &str,
    username: &str,
    password: &str,
) -> Result<(String, String), String> {
    let mut action = session::html_form_action(html)
        .filter(|action| !action.is_empty())
        .unwrap_or_else(|| "/intr/Module/Identification/Login/Login.aspx".into());
    // The mobile login page contains student and employee forms. Only submit
    // the first one, which is the student form on this page.
    let mut pairs = session::html_form_inputs(first_form(html));
    if pairs.is_empty() {
        return Err("The Omnivox login page did not include a form.".into());
    }
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().to_string())
        .unwrap_or_default();
    let mut has_user = false;
    let mut has_pass = false;
    // The current portal renames Identifiant/Password in RoleClick JavaScript.
    // Reproduce the student role instead of posting the uninitialized HTML names.
    let student_role = html
        .split('<')
        .filter_map(|part| part.split_once('>').map(|(tag, _)| tag))
        .find(|tag| {
            session::html_attr(tag, "data-type-utilisateur").as_deref() == Some("Etudiant")
        });
    let user_name = student_role.and_then(|tag| session::html_attr(tag, "data-name-identifiant"));
    let password_name = student_role.and_then(|tag| session::html_attr(tag, "data-name-password"));
    if student_role.is_some() {
        action.push_str(if action.contains('?') {
            "&t=Etudiant"
        } else {
            "?t=Etudiant"
        });
    }
    for (name, value) in &mut pairs {
        let lower = name.to_ascii_lowercase();
        if matches!(lower.as_str(), "identifiant" | "noda" | "username") {
            *value = username.to_string();
            if let Some(student_name) = &user_name {
                *name = student_name.clone();
            }
            has_user = true;
        }
        if lower.contains("password") {
            *value = password.to_string();
            if let Some(student_name) = &password_name {
                *name = student_name.clone();
            }
            has_pass = true;
        }
        if lower == "typeidentification" && value.trim().is_empty() {
            *value = "Etudiant".into();
        }
        if lower == "typelogin" && value.trim().is_empty() {
            *value = "PostSolutionLogin".into();
        }
        if lower == "devicetimestamp" && value.trim().is_empty() {
            *value = now_ms.clone();
        }
    }
    if !has_user {
        pairs.push(("Identifiant".into(), username.into()));
        pairs.push(("NoDA".into(), username.into()));
    }
    if !has_pass {
        pairs.push(("Password".into(), password.into()));
        pairs.push(("PasswordEtu".into(), password.into()));
    }
    let encoded = session::form(
        &pairs
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect::<Vec<_>>(),
    );
    Ok((action, encoded))
}

fn send(request: ureq::Request) -> Result<ureq::Response, String> {
    match request.call() {
        Ok(response) | Err(ureq::Error::Status(_, response)) => Ok(response),
        Err(_) => Err(
            "Cannot reach Omnivox. Check the college address and your Internet connection.".into(),
        ),
    }
}

fn send_form(request: ureq::Request, body: &str) -> Result<ureq::Response, String> {
    match request.send_string(body) {
        Ok(response) | Err(ureq::Error::Status(_, response)) => Ok(response),
        Err(_) => Err(
            "Cannot reach Omnivox. Check the college address and your Internet connection.".into(),
        ),
    }
}

#[cfg(test)]
mod tests;
