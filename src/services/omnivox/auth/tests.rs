use super::super::tests::{login_server, server};
use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

// Sanitized shape of the current Maisonneuve login HTML and MFA SPA/API.
const STUDENT_FORM: &str = r#"
        <a data-type-utilisateur="Etudiant" data-name-identifiant="NoDA" data-name-password="PasswordEtu">Étudiants</a>
        <form action="/intr/Module/Identification/Login/Login.aspx" method="post">
        <input name="k" value="test-form-key"><input name="TypeLogin" value="PostSolutionLogin">
        <input name="TypeIdentification" value=""><input name="Identifiant">
        <input name="Password" type="password"></form>"#;

fn challenge_responses() -> Vec<(u16, String, String)> {
    vec![
            (200, "Set-Cookie: preauth=pending; Path=/\r\n".into(), STUDENT_FORM.into()),
            (302, "Location: /apps/mfa/login/validate-method/test-method\r\n".into(), String::new()),
            (200, "Set-Cookie: XSRF-REQUEST-TOKEN=csrf%2Bvalue%3D; Path=/\r\nSet-Cookie: TKSMTESTP=device%2Btoken; Path=/\r\n".into(),
                r#"<div id="app"></div><script src="/apps/mfa/login.validate-method.js"></script>"#.into()),
            (200, String::new(), json!({"idUserValidationMethod":"test-method","methodType":"E","data":"s***@example.test"}).to_string()),
        ]
}

fn pending_login(settings: &mut crate::config::Settings, base: &str) -> Box<PendingLogin> {
    match login_session(settings, base, "1234567", "secret-pass").unwrap() {
        LoginOutcome::VerificationRequired(pending) => pending,
        LoginOutcome::Connected(_) => panic!("MFA must not activate an account"),
    }
}

#[test]
fn mfa_code_form_drops_deleted_cookies_and_preserves_cookie_paths() {
    let mut responses = challenge_responses();
    responses[0].1.push_str(
        "Set-Cookie: sameName=keep-root; Path=/\r\n\
             Set-Cookie: sameName=login-only; Path=/Login\r\n",
    );
    responses[1].1.push_str(
        "Set-Cookie: omt=temporary-login-token; Path=/\r\n\
             Set-Cookie: removeByAge=temporary; Path=/\r\n",
    );
    // Real Omnivox behavior: a deletion with a NONEMPTY value. Keeping it
    // caused an immediate 401 on GET /api/mfa/login/validate-method/{id}.
    responses[2].1.push_str(
            "Set-Cookie: omt=deleted-marker; Path=/; Expires=Thu, 01-Jan-1970 05:00:00 GMT\r\n\
             Set-Cookie: removeByAge=deleted-marker; Path=/; Max-Age=0; Expires=Thu, 01-Jan-2099 00:00:00 GMT\r\n\
             Set-Cookie: sameName=deleted-marker; Path=/Login; Max-Age=0\r\n\
             Set-Cookie: api_key=api-only; Path=/api\r\n",
        );
    let (config, worker) = login_server(responses);
    let pending = pending_login(&mut crate::config::Settings::default(), &config.base_url);
    assert!(pending.prompt.contains("s***@example.test"));
    let requests = worker.join().unwrap();
    assert!(requests[2].contains("omt=temporary-login-token"));
    let api_request = &requests[3];
    assert!(api_request.starts_with("GET /api/mfa/login/validate-method/test-method "));
    assert!(!api_request.contains("omt="));
    assert!(!api_request.contains("removeByAge="));
    assert!(!api_request.contains("deleted-marker"));
    assert!(!api_request.contains("login-only"));
    assert!(api_request.contains("sameName=keep-root"));
    assert!(api_request.contains("api_key=api-only"));
    let saved_header = pending.session.cookie_header().unwrap();
    assert!(saved_header.contains("sameName=keep-root"));
    assert!(!saved_header.contains("api_key="));
    assert!(!saved_header.contains("omt="));
}

#[test]
fn deleting_host_cookie_preserves_parent_domain_cookie() {
    let url = url::Url::parse("https://college.omnivox.ca/apps/mfa/login").unwrap();
    let mut login = LoginSession {
        base_url: "https://college.omnivox.ca".into(),
        current: url.to_string(),
        device_id: new_device_id(),
        auth_hash: String::new(),
        agent: ureq::AgentBuilder::new()
            .user_agent(session::BROWSER_UA)
            .build(),
        jar: CookieStore::default(),
    };
    login
        .jar
        .parse("k=parent; Domain=omnivox.ca; Path=/", &url)
        .unwrap();
    login.jar.parse("k=host; Path=/", &url).unwrap();
    login
        .jar
        .parse("k=deleted; Path=/; Max-Age=0", &url)
        .unwrap();
    let header = login
        .cookies_for("https://college.omnivox.ca/api/mfa/login")
        .unwrap();
    assert_eq!(header, "k=parent");
    assert!(login.resolve("https://other.omnivox.ca/intr/").is_err());
    for target in [
        "https://omnivox.ca.evil.example/",
        "http://other.omnivox.ca/",
        "https://other.omnivox.ca:8443/",
        "https://user@other.omnivox.ca/",
    ] {
        assert!(login.begin_handoff(target).is_err());
    }
    let next = login
        .begin_handoff("https://other.omnivox.ca/intr/")
        .unwrap();
    assert_eq!(login.base_url, "https://other.omnivox.ca");
    assert_eq!(login.cookies_for(&next).unwrap(), "k=parent");
    assert!(login.resolve(&next).is_ok());
}

#[test]
fn mobile_login_form_uses_only_the_student_form_and_sets_the_device_time() {
    const MOBILE_FORM: &str = r#"
            <form method="post" name="formEtudiant" action="/intr/Module/Identification/Login/Login.aspx?Mobile=True&amp;typeUtilisateur=Etudiant">
              <input type="hidden" name="TypeIdentification" value="Etudiant">
              <input type="hidden" name="LoginMobile" value="1">
              <input type="hidden" name="k" value="mobile-key">
              <input type="hidden" name="DeviceTimestamp" value="">
              <input type="text" name="NoDA">
              <input type="password" name="PasswordEtu">
            </form>
            <form method="post" name="formEmployeNormal" action="/intr/Module/Identification/Login/Login.aspx">
              <input type="hidden" name="TypeIdentification" value="EmployeNormal">
              <input type="text" name="NoEmplEmployeNormal">
              <input type="password" name="PasswordEmplEmployeNormal">
            </form>"#;
    let (action, body) = omnivox_login_form(MOBILE_FORM, "1234567", "secret-pass").unwrap();
    assert_eq!(
        action,
        "/intr/Module/Identification/Login/Login.aspx?Mobile=True&typeUtilisateur=Etudiant"
    );
    assert!(body.contains("NoDA=1234567"));
    assert!(body.contains("PasswordEtu=secret-pass"));
    assert!(body.contains("LoginMobile=1"));
    assert!(body.contains("k=mobile-key"));
    assert!(!body.contains("PasswordEmplEmployeNormal"));
    assert!(!body.contains("NoEmplEmployeNormal"));
    assert!(body.contains("DeviceTimestamp="));
    assert!(!body.ends_with("DeviceTimestamp="));
}

#[test]
fn mobile_user_agent_and_fragment_token_survive_the_handoff() {
    let device_id = "0123456789abcdef0123456789abcdef01234567";
    let user_agent = mobile_user_agent(device_id, "auth-hash");
    assert!(user_agent.starts_with("OVX InfoDevice=Android-14_samsung"));
    assert!(user_agent.contains("AppVer=3.8.9"));
    assert!(user_agent.contains(&format!("IdAppareil={device_id}")));
    assert!(user_agent.ends_with("Code=auth-hash"));

    let url = url::Url::parse("https://college.omnivox.ca/apps/mfa/login").unwrap();
    let mut login = LoginSession {
        base_url: "https://college.omnivox.ca".into(),
        current: url.to_string(),
        device_id: device_id.into(),
        auth_hash: String::new(),
        agent: ureq::AgentBuilder::new().build(),
        jar: CookieStore::default(),
    };
    login
        .remember_fragment_token(
            "https://college.omnivox.ca/Mobl/Home#TempsInstallation=1&Token=abc%2Bdef",
        )
        .unwrap();
    let header = login
        .cookies_for("https://college.omnivox.ca/Mobl/LeaCommun/GetDefaultModel")
        .unwrap();
    assert!(header.contains("LoginTokenAuthentification=abc%2Bdef"));
    assert_eq!(
        omnivox_cookie_domain("https://cmaisonneuve.omnivox.ca/apps/mfa/login"),
        Some("omnivox.ca")
    );
    assert_eq!(omnivox_cookie_domain("http://127.0.0.1:3000"), None);
}

#[test]
fn college_mobl_reports_a_refused_session_without_gateway_wording() {
    let (mut config, worker) = server(vec![(401, String::new())]);
    config.token = "SidLea=abc; Mobile=tok".into();
    config.device_id = Some("0123456789abcdef0123456789abcdef01234567".into());
    config.auth_hash = Some("hash".into());
    let error = OmnivoxClient::new(config).status().unwrap_err();
    assert_eq!(
        error,
        "Omnivox refused the session. Sign in again in the app."
    );
    worker.join().unwrap();
}

#[test]
fn mobile_initialisation_rejects_a_logged_out_body() {
    let (config, worker) = login_server(vec![(
        200,
        String::new(),
        r#"{"Utilisateur":null,"AuthHash":null,"TypeUtilisateur":0,"OID":null}"#.into(),
    )]);
    let mut login = LoginSession {
        base_url: config.base_url.clone(),
        current: format!("{}/Mobl/", config.base_url),
        device_id: "0123456789abcdef0123456789abcdef01234567".into(),
        auth_hash: String::new(),
        agent: ureq::AgentBuilder::new().redirects(0).build(),
        jar: CookieStore::default(),
    };
    let error = login.establish_mobile_session().unwrap_err();
    assert!(
        error.contains("did not confirm the mobile session"),
        "{error}"
    );
    assert!(login.auth_hash.is_empty());
    worker.join().unwrap();
}

#[test]
#[ignore = "Signs in to a real Omnivox account and can send an email security code"]
fn live_omnivox_email_verification_form() {
    let url =
        std::env::var("STUDENT_MCP_TEST_OMNIVOX_URL").expect("Set STUDENT_MCP_TEST_OMNIVOX_URL");
    let username = std::env::var("STUDENT_MCP_TEST_OMNIVOX_USERNAME")
        .expect("Set STUDENT_MCP_TEST_OMNIVOX_USERNAME");
    let password = std::env::var("STUDENT_MCP_TEST_OMNIVOX_PASSWORD")
        .expect("Set STUDENT_MCP_TEST_OMNIVOX_PASSWORD");
    crate::config::tests::with_temp_config(|| {
        let mut settings = crate::config::Settings::default();
        let outcome = activate_login(&mut settings, &url, &username, &password).unwrap();
        match outcome {
            LoginOutcome::VerificationRequired(pending) => {
                assert!(pending.prompt.contains("sent by email"));
                assert!(pending.can_resend);
                assert!(!pending.expired);
                assert!(settings.omnivox.is_none());
                assert!(crate::config::Settings::load().omnivox.is_none());
            }
            LoginOutcome::Connected(_) => panic!("Expected the email verification step"),
        }
    });
}

#[test]
fn email_code_retries_resend_and_handoff_keep_the_same_session() {
    crate::config::tests::with_temp_config(|| {
        let mut settings = crate::config::Settings {
            omnivox: Some(crate::config::OmnivoxSettings {
                url: Some("https://old.omnivox.ca".into()),
                token: Some("old-session".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        settings.save().unwrap();
        let before = std::fs::read(crate::config::config_path()).unwrap();
        let mut responses = challenge_responses();
        responses.extend([
                (200, "Set-Cookie: XSRF-REQUEST-TOKEN=rotated%2Bcsrf; Path=/\r\n".into(), r#"{"result":"Invalid"}"#.into()),
                (200, String::new(), r#"{"result":"Sent"}"#.into()),
                (200, String::new(), r#"{"result":"Valid","olt":"one+use/=","url":"/intr/continue"}"#.into()),
                (302, "Location: /intr/\r\nSet-Cookie: SidLea=abc; Path=/\r\nSet-Cookie: Mobile_AuthentificationASPX=tok; Path=/\r\n".into(), String::new()),
                (200, String::new(), r#"<html>portal <a href="/apps/mfa/settings">2FA settings</a></html>"#.into()),
                (200, String::new(), r#"{"Username":"1234567","AuthHash":"mobile-hash"}"#.into()),
                (200, String::new(), r#"{"ListeCours":[]}"#.into()),
            ]);
        let (config, worker) = login_server(responses);
        let mut pending = pending_login(&mut settings, &config.base_url);
        assert!(pending.prompt.contains("s***@example.test"));
        assert!(pending.can_resend);
        assert_eq!(std::fs::read(crate::config::config_path()).unwrap(), before);
        // Malformed input must not consume a server-side attempt.
        assert!(pending
            .verify(&mut settings, "12345")
            .unwrap_err()
            .contains("6-digit"));
        assert!(pending
            .verify(&mut settings, "000000")
            .unwrap_err()
            .contains("invalid"));
        assert!(!pending.expired);
        pending.resend().unwrap();
        assert_eq!(std::fs::read(crate::config::config_path()).unwrap(), before);
        pending.verify(&mut settings, " 123456 ").unwrap();
        let saved = crate::config::Settings::load().omnivox.unwrap();
        let token = saved.token.unwrap();
        assert!(token.contains("SidLea=abc"));
        assert!(!token.contains("TKSMTESTP"));
        let persisted = std::fs::read_to_string(crate::config::config_path()).unwrap();
        for secret in ["secret-pass", "1234567", "123456", "000000"] {
            assert!(!persisted.contains(secret));
        }
        let requests = worker.join().unwrap();
        assert_eq!(requests.len(), 11);
        assert!(requests[0].starts_with(
                "GET /intr/Module/Identification/Login/Mobile/LoginMobile.aspx?typeUtilisateur=Etudiant "
            ));
        assert!(requests[1]
            .starts_with("POST /intr/Module/Identification/Login/Login.aspx?t=Etudiant "));
        let body = requests[1].lines().last().unwrap();
        assert!(body.contains("NoDA=1234567"));
        assert!(body.contains("PasswordEtu=secret-pass"));
        assert!(!body.contains("Identifiant="));
        assert!(!body.contains("Password="));
        assert!(requests[3].starts_with("GET /api/mfa/login/validate-method/test-method "));
        assert!(requests[4].contains("\"tksm\":\"device+token\""));
        assert!(requests[4]
            .to_lowercase()
            .contains("x-xsrf-token: csrf+value="));
        assert!(requests[5].starts_with("POST /api/mfa/login/resend-code "));
        assert!(requests[6]
            .to_lowercase()
            .contains("x-xsrf-token: rotated+csrf"));
        assert!(requests[6].contains("\"code\":\"123456\""));
        assert!(requests[7].starts_with("GET /intr/continue "));
        assert!(requests[7].contains("olt=one%2Buse%2F%3D"));
        assert!(requests[9].starts_with("POST /Mobl/App/Initialisation "));
        assert!(requests[10].starts_with("POST /Mobl/LeaCommun/GetDefaultModel "));
        assert_eq!(pending.session.auth_hash, "mobile-hash");
        let device_id = pending.session.device_id.clone();
        for (index, request) in requests.iter().enumerate() {
            assert!(request.contains("OVX InfoDevice="));
            assert!(request.contains(&format!("IdAppareil={device_id}")));
            assert!(request
                .to_lowercase()
                .contains("x-user-agent-ovx: ovx infodevice="));
            if index > 1 {
                assert!(request.contains("preauth=pending"));
                assert!(!request.contains("secret-pass"));
                assert!(!request.lines().next().unwrap().contains("123456"));
            }
        }
    });
}

#[test]
fn email_code_session_expiry_limits_and_network_errors_preserve_saved_login() {
    crate::config::tests::with_temp_config(|| {
        for (status, body, expired, expected) in [
            (200, r#"{"result":"SessionExpired"}"#, true, "expired"),
            (200, r#"{"result":"TooManyAttempts"}"#, true, "blocked"),
            (401, "", true, "refused"),
            (403, "", true, "refused"),
            (302, "", true, "redirected"),
            (503, "", false, "503"),
            (200, "<html>error</html>", false, "response"),
        ] {
            let mut responses = challenge_responses();
            responses.push((status, String::new(), body.into()));
            let (config, worker) = login_server(responses);
            let mut settings = crate::config::Settings::default();
            let mut pending = pending_login(&mut settings, &config.base_url);
            assert!(pending
                .verify(&mut settings, "123456")
                .unwrap_err()
                .contains(expected));
            assert_eq!(pending.expired, expired);
            assert!(settings.omnivox.is_none());
            assert!(crate::config::Settings::load().omnivox.is_none());
            worker.join().unwrap();
        }
    });
}

#[test]
fn email_code_resend_limits_keep_the_challenge_for_the_current_code() {
    let mut responses = challenge_responses();
    responses.extend([
        (200, String::new(), r#"{"result":"TooManyResend"}"#.into()),
        (200, String::new(), r#"{"result":"SessionExpired"}"#.into()),
    ]);
    let (config, worker) = login_server(responses);
    let mut settings = crate::config::Settings::default();
    let mut pending = pending_login(&mut settings, &config.base_url);
    assert!(pending.resend().unwrap_err().contains("limit"));
    assert!(!pending.expired);
    assert!(pending.resend().unwrap_err().contains("expired"));
    assert!(pending.expired);
    worker.join().unwrap();
}

#[test]
fn email_code_handoff_rejects_external_targets_and_unverified_sessions() {
    crate::config::tests::with_temp_config(|| {
        for (reply, continuation, expected) in [
            (
                r#"{"result":"Valid","olt":"token","url":"https://elsewhere.invalid/"}"#,
                vec![],
                "away",
            ),
            (
                r#"{"result":"Valid","olt":"token","url":"/intr/"}"#,
                vec![
                    (200, String::new(), "<html>portal</html>".into()),
                    (
                        200,
                        String::new(),
                        r#"{"NaviguerPage":"/apps/mfa/login"}"#.into(),
                    ),
                ],
                "confirm the mobile session",
            ),
        ] {
            let mut responses = challenge_responses();
            responses.push((200, String::new(), reply.into()));
            responses.extend(continuation);
            let (config, worker) = login_server(responses);
            let mut settings = crate::config::Settings::default();
            let mut pending = pending_login(&mut settings, &config.base_url);
            assert!(pending
                .verify(&mut settings, "123456")
                .unwrap_err()
                .contains(expected));
            assert!(pending.expired);
            assert!(crate::config::Settings::load().omnivox.is_none());
            worker.join().unwrap();
        }
    });
}

#[test]
fn college_login_stores_session_cookies_and_calls_mobile_json() {
    crate::config::tests::with_temp_config(|| {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let worker = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for (status, extra, body) in [
                    (
                        200,
                        "",
                        r#"<form action="/intr/Module/Identification/Login/Login.aspx" method="post"><input name="k" value="99" /><input name="Identifiant" /><input name="Password" type="password" /><input name="TypeIdentification" value="" /></form>"#,
                    ),
                    (
                        302,
                        "Location: /intr/\r\nSet-Cookie: SidLea=abc; Path=/\r\nSet-Cookie: Mobile_AuthentificationASPX=tok; Path=/\r\n",
                        "",
                    ),
                    (200, "", "<html><body>portal</body></html>"),
                    (200, "", r#"{"Username":"1234567","AuthHash":"hash"}"#),
                    (200, "", r#"{"ListeCours":[{"NoCours":"2434K5EM"}]}"#),
                ] {
                    let (mut stream, _) = listener.accept().unwrap();
                    stream
                        .set_read_timeout(Some(Duration::from_secs(5)))
                        .unwrap();
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut request = String::new();
                    let mut content_length = 0usize;
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                            break;
                        }
                        if let Some(value) = line
                            .split_once(':')
                            .filter(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                            .map(|(_, value)| value.trim().parse().unwrap_or(0))
                        {
                            content_length = value;
                        }
                        request.push_str(&line);
                    }
                    if content_length > 0 {
                        let mut payload = vec![0; content_length];
                        reader.read_exact(&mut payload).unwrap();
                        request.push_str(&String::from_utf8_lossy(&payload));
                    }
                    requests.push(request);
                    write!(
                        stream,
                        "HTTP/1.1 {status} Test\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}",
                        body.len()
                    )
                    .unwrap();
                }
            requests
        });
        let mut settings = crate::config::Settings::default();
        assert!(matches!(
            login_session(&mut settings, &base, "1234567", "secret-pass").unwrap(),
            LoginOutcome::Connected(_)
        ));
        let saved = settings.omnivox.unwrap();
        assert_eq!(saved.auth_hash.as_deref(), Some("hash"));
        assert!(saved.device_id.as_deref().is_some_and(|id| id.len() == 40));
        let token = saved.token.unwrap();
        assert!(token.contains("SidLea=abc"));
        assert!(!token.contains("secret-pass"));
        let requests = worker.join().unwrap();
        assert!(requests[1].contains("Identifiant=1234567"));
        assert!(requests[1].contains("Password=secret-pass"));
        assert!(requests[1].contains("TypeIdentification=Etudiant"));
        assert!(requests[3].starts_with("POST /Mobl/App/Initialisation "));
        assert!(requests[4].starts_with("POST /Mobl/LeaCommun/GetDefaultModel "));
        assert!(requests[4].to_lowercase().contains("cookie:"));
        assert!(requests[4].contains("X-User-Agent-Ovx: OVX InfoDevice="));
        assert!(requests[4].contains("Code=hash"));
    });
}
