//! End-to-end browser tests against loopback fixtures, never real accounts.
use super::profile::{private_dir, profile_path, save, PREFIX};
use super::*;
use base64::Engine;
use serde_json::Value;
use std::sync::{atomic::Ordering, Arc};

#[test]
#[ignore = "installed browser; synthetic Moodle session, no real credentials"]
fn chromium_moodle_screenshot_resumes_without_launching_mobile_login() {
    use tiny_http::{Header, Response, Server};
    crate::config::tests::with_temp_config(|| {
        let server = Server::http("127.0.0.1:0").unwrap();
        let site = format!("http://{}/campus", server.server_addr());
        let token = format!("{PREFIX}{}", crate::config::random_hex(16));
        let dir = profile_path(&token).unwrap();
        private_dir(&dir).unwrap();
        save(
            &dir.join("session.json"),
            &Profile {
                service: Service::Moodle,
                origin: site.clone(),
                home: format!("{site}/my/"),
                mobile: json!({}),
                identity: Some("52".into()),
                storage: Default::default(),
                session: None,
            },
        )
        .unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let worker = std::thread::spawn(move || {
            while !done.load(Ordering::SeqCst) {
                let Some(request) = server.recv_timeout(Duration::from_millis(100)).unwrap() else {
                    continue;
                };
                assert!(!request.url().contains("launch.php"));
                let user = if request.url().ends_with("id=9") {
                    53
                } else {
                    52
                };
                let html = format!(
                    r#"<script>window.M={{cfg:{{userId:{user}}}}}</script>
                    <main><svg id="diagram" width="350" height="280"><circle cx="70" cy="70" r="40"/></svg></main>"#
                );
                let _ = request.respond(
                    Response::from_string(html)
                        .with_header(Header::from_bytes("Content-Type", "text/html").unwrap()),
                );
            }
        });
        let result = std::panic::catch_unwind(|| {
            let connection = Connection::new(Service::Moodle, &site, &token);
            let shot = connection
                .screenshot(
                    Some("/campus/course/view.php?id=7"),
                    Some("#diagram"),
                    false,
                )
                .unwrap();
            assert_eq!((shot.width, shot.height), (350, 280));
            assert!(shot.png.starts_with(b"\x89PNG"));
            assert_eq!(
                connection
                    .screenshot(Some("/campus/course/view.php?id=9"), None, false)
                    .err()
                    .as_deref(),
                Some(ACCOUNT_CHANGED)
            );
        });
        stop.store(true, Ordering::SeqCst);
        worker.join().unwrap();
        if let Err(panic) = result {
            std::panic::resume_unwind(panic)
        }
    });
}

#[test]
#[ignore = "requires an installed Chromium or Firefox; synthetic local Moodle SSO server, no credentials"]
fn chromium_moodle_sso_captures_redirect_and_confirmation_link() {
    use md5::{Digest, Md5};
    use tiny_http::{Header, Response, Server};
    crate::config::tests::with_temp_config(|| {
        let server = Server::http("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", server.server_addr());
        let base = origin.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let finished = stop.clone();
        let worker = std::thread::spawn(move || {
            while !finished.load(Ordering::SeqCst) {
                let Some(request) = server.recv_timeout(Duration::from_millis(50)).unwrap() else {
                    continue;
                };
                let url = url::Url::parse(&format!("{base}{}", request.url())).unwrap();
                let passport = url
                    .query_pairs()
                    .find(|(k, _)| k == "passport")
                    .map(|(_, v)| v.into_owned())
                    .unwrap_or_default();
                let site = if url.path().starts_with("/confirm/") {
                    format!("{base}/confirm")
                } else {
                    base.clone()
                };
                let hash = format!("{:x}", Md5::digest(format!("{site}{passport}")));
                let callback = format!(
                    "moodlemobile://token={}",
                    base64::engine::general_purpose::STANDARD
                        .encode(format!("{hash}:::{}:::discard-private", "a".repeat(32)))
                );
                let response = if site.ends_with("/confirm") {
                    Response::from_string(format!("<a href=\"{callback}\">Launch app</a>"))
                        .with_header(Header::from_bytes("Content-Type", "text/html").unwrap())
                } else {
                    Response::from_string("")
                        .with_status_code(302)
                        .with_header(Header::from_bytes("Location", callback).unwrap())
                };
                let _ = request.respond(response);
            }
        });
        let result = std::panic::catch_unwind(|| {
            for site in [origin.clone(), format!("{origin}/confirm")] {
                let token = format!("{PREFIX}{}", crate::config::random_hex(16));
                let dir = profile_path(&token).unwrap();
                private_dir(&dir).unwrap();
                save(
                    &dir.join("session.json"),
                    &Profile {
                        service: Service::Moodle,
                        origin: site.clone(),
                        home: "about:blank".into(),
                        mobile: json!({}),
                        identity: None,
                        storage: Default::default(),
                        session: None,
                    },
                )
                .unwrap();
                let mut browser = Browser::launch(&token, Service::Moodle, &site, false).unwrap();
                browser
                    .wait_ready(&AtomicBool::new(false), Duration::from_secs(10))
                    .unwrap();
                assert_eq!(
                    browser.moodle_sso.as_ref().unwrap().token.as_deref(),
                    Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
                );
                drop(browser);
                remove(&token).unwrap();
                assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
                assert!(dir.join("profile.lock").is_file());
            }
        });
        stop.store(true, Ordering::SeqCst);
        worker.join().unwrap();
        if let Err(panic) = result {
            std::panic::resume_unwind(panic);
        }
    });
}

/// Uses a real local Chromium or Firefox against a local school fixture. No school
/// credentials, internet login, MFA or live mutations are involved.
#[test]
#[ignore = "requires installed Chrome/Chromium or Firefox (STUDENT_MCP_BROWSER); local fixture only"]
fn chromium_moodle_sso_missing_mobile_endpoint_requires_manual() {
    use tiny_http::{Response, Server};
    crate::config::tests::with_temp_config(|| {
        for status in [404u16, 410] {
            let server = Server::http("127.0.0.1:0").unwrap();
            let origin = format!("http://{}", server.server_addr());
            let stop = Arc::new(AtomicBool::new(false));
            let finished = stop.clone();
            let worker = std::thread::spawn(move || {
                while !finished.load(Ordering::SeqCst) {
                    let Some(request) = server.recv_timeout(Duration::from_millis(50)).unwrap()
                    else {
                        continue;
                    };
                    let _ = request.respond(Response::from_string("").with_status_code(status));
                }
            });
            let result = std::panic::catch_unwind(|| {
                let token = format!("{PREFIX}{}", crate::config::random_hex(16));
                let dir = profile_path(&token).unwrap();
                private_dir(&dir).unwrap();
                save(
                    &dir.join("session.json"),
                    &Profile {
                        service: Service::Moodle,
                        origin: origin.clone(),
                        home: "about:blank".into(),
                        mobile: json!({}),
                        identity: None,
                        storage: Default::default(),
                        session: None,
                    },
                )
                .unwrap();
                let mut browser = Browser::launch(&token, Service::Moodle, &origin, false).unwrap();
                let error = browser
                    .wait_ready(&AtomicBool::new(false), Duration::from_secs(10))
                    .unwrap_err();
                assert_eq!(error, moodle::MANUAL_REQUIRED);
                drop(browser);
                remove(&token).unwrap();
            });
            stop.store(true, Ordering::SeqCst);
            worker.join().unwrap();
            if let Err(panic) = result {
                std::panic::resume_unwind(panic);
            }
        }
    });
}

/// Uses a real local Chromium or Firefox against a local school fixture. No school
/// credentials, internet login, MFA or live mutations are involved.
#[test]
#[ignore = "requires installed Chrome/Chromium or Firefox (STUDENT_MCP_BROWSER); local fixture only"]
fn chromium_session_survives_restart_rotation_and_deletion() {
    use std::sync::atomic::AtomicUsize;
    use tiny_http::{Header, Response, Server};
    crate::config::tests::with_temp_config(|| {
        let server = Server::http("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", server.server_addr());
        let stop = Arc::new(AtomicBool::new(false));
        let writes = Arc::new(AtomicUsize::new(0));
        let finished = stop.clone();
        let counted = writes.clone();
        let worker = std::thread::spawn(move || {
            while !finished.load(Ordering::SeqCst) {
                let Some(request) = server.recv_timeout(Duration::from_millis(100)).unwrap() else {
                    continue;
                };
                let cookie = request
                    .headers()
                    .iter()
                    .find(|h| h.field.equiv("Cookie"))
                    .map(|h| h.value.as_str())
                    .unwrap_or("");
                let mut status = 200;
                let mut headers = vec![];
                let body = match request.url() {
                    "/signin" => {
                        headers.push(("Set-Cookie", "session=first; Path=/; HttpOnly"));
                        headers.push(("Content-Type", "text/html"));
                        "<script>localStorage.setItem('XSRF.Token','csrf-fixture');location.href='/d2l/home'</script>".into()
                    }
                    "/d2l/home" => {
                        headers.push(("Content-Type", "text/html"));
                        "<html>School fixture</html>".into()
                    }
                    "/d2l/confirmation?fixture=private" => {
                        headers.push(("Content-Type", "text/html"));
                        r#"<main><div id="confirmation" style="display:none;width:84px;height:24px">Saved</div></main>
                            <script>setTimeout(() => document.querySelector('#confirmation').style.display = 'block', 250)</script>"#.into()
                    }
                    "/d2l/confirmation-redirect" => {
                        status = 302;
                        headers.push(("Location", "/d2l/home"));
                        String::new()
                    }
                    "/Mobl/" => {
                        headers.push(("Content-Type", "text/html"));
                        r#"<div id="CollegeDefault" style="width:350px;height:180px">Home</div>
                            <script>
                            location.hash = '!College.Default';
                            window.Skytech = {Commun:{Controller:{ControllerWorker:{NaviguerPage(route) {
                              location.hash = '!' + route;
                              setTimeout(() => {
                                document.querySelector('#CollegeDefault').remove();
                                document.body.insertAdjacentHTML('afterbegin',
                                  '<div id="NotesFinalesDefault" style="width:123px;height:55px">Grades</div>');
                              }, 250);
                            }}}}};
                            </script>"#.into()
                    }
                    "/d2l/api/lp/1.49/users/whoami" => {
                        if cookie.contains("session=") {
                            r#"{"Identifier":"42"}"#.into()
                        } else {
                            status = 401;
                            "{}".into()
                        }
                    }
                    "/d2l/api/lp/1.49/enrollments/myenrollments/?orgUnitTypeId=3" => {
                        r#"{"Items":[],"PagingInfo":{"HasMoreItems":false}}"#.into()
                    }
                    "/d2l/api/rotate" => {
                        headers.push(("Set-Cookie", "session=rotated; Path=/; HttpOnly"));
                        "{}".into()
                    }
                    "/d2l/api/delete" => {
                        headers.push(("Set-Cookie", "session=gone; Path=/; Max-Age=0"));
                        "{}".into()
                    }
                    "/d2l/api/cookie" => json!({"cookie":cookie}).to_string(),
                    "/d2l/api/file" | "/Mobl/file" => {
                        headers.push(("Content-Type", "application/pdf"));
                        "%PDF-fixture".into()
                    }
                    "/d2l/api/redirect" => {
                        counted.fetch_add(1, Ordering::SeqCst);
                        status = 302;
                        headers.push(("Location", "/d2l/api/should-not-replay"));
                        String::new()
                    }
                    "/d2l/api/should-not-replay" => {
                        counted.fetch_add(100, Ordering::SeqCst);
                        "{}".into()
                    }
                    "/Mobl/redirect" => {
                        status = 302;
                        headers.push(("Location", "/d2l/api/should-not-replay"));
                        String::new()
                    }
                    "/Mobl/write" | "/Mobl/write-challenge" | "/Mobl/write-redirect" => {
                        counted.fetch_add(1, Ordering::SeqCst);
                        assert_eq!(request.method().as_str(), "POST");
                        assert!(request
                            .headers()
                            .iter()
                            .any(|h| h.field.equiv("X-K") && h.value.as_str() == "site-challenge"));
                        assert!(request
                            .headers()
                            .iter()
                            .any(|h| h.field.equiv("X-User-Agent-Ovx")
                                && h.value.as_str().starts_with("OVX ")));
                        if request.url() == "/Mobl/write-challenge" {
                            headers.push(("X-KE", "expired"));
                        } else if request.url() == "/Mobl/write-redirect" {
                            status = 307;
                            headers.push(("Location", "/d2l/api/should-not-replay"));
                        }
                        headers.push(("Content-Type", "application/json"));
                        "true".into()
                    }
                    "/d2l/api/forbidden" => {
                        counted.fetch_add(1, Ordering::SeqCst);
                        status = 403;
                        "{}".into()
                    }
                    "/d2l/api/csrf" => {
                        assert!(request
                            .headers()
                            .iter()
                            .any(|h| h.field.equiv("X-Csrf-Token")
                                && h.value.as_str() == "csrf-fixture"));
                        "{}".into()
                    }
                    _ => "{}".into(),
                };
                let mut response = Response::from_string(body).with_status_code(status);
                for (key, value) in headers {
                    response.add_header(Header::from_bytes(key, value).unwrap());
                }
                let _ = request.respond(response);
            }
        });
        let token = format!("{PREFIX}{}", crate::config::random_hex(16));
        let dir = profile_path(&token).unwrap();
        private_dir(&dir).unwrap();
        // Start with a pre-existing profile, written before service IDs were
        // typed and before the optional account identity was recorded.
        save(
            &dir.join("session.json"),
            &json!({
                "service": "brightspace",
                "origin": origin,
                "home": format!("{origin}/signin"),
                "mobile": {}
            }),
        )
        .unwrap();
        let result = std::panic::catch_unwind(|| {
            let mut browser =
                Browser::launch(&token, Service::Brightspace, &origin, false).unwrap();
            browser
                .wait_ready(&AtomicBool::new(false), Duration::from_secs(10))
                .unwrap();
            browser.profile.home = format!("{origin}/d2l/home");
            assert!(remove(&token).is_err(), "must not delete a running profile");
            let shot = browser
                .screenshot(
                    Some("/d2l/confirmation?fixture=private"),
                    Some("#confirmation"),
                    false,
                )
                .unwrap();
            assert_eq!((shot.width, shot.height), (84, 24));
            assert!(shot.png.starts_with(b"\x89PNG\r\n\x1a\n"));
            assert_eq!(shot.page, format!("{origin}/d2l/confirmation"));
            assert!(browser
                .screenshot(Some("/d2l/confirmation-redirect"), None, false)
                .err()
                .unwrap()
                .contains("different page"));
            browser.screenshot(Some("/Mobl/"), None, true).unwrap();
            browser.profile.service = Service::Omnivox;
            let shot = browser
                .screenshot(Some("#!NotesFinales.Default"), None, false)
                .unwrap();
            assert_eq!((shot.width, shot.height), (123, 55));
            assert_eq!(shot.page, format!("{origin}/Mobl/#!NotesFinales.Default"));
            browser.profile.service = Service::Brightspace;
            browser.screenshot(Some("/d2l/home"), None, false).unwrap();
            browser
                .request("GET", "/d2l/api/rotate", None, None, false, 1024)
                .unwrap()
                .json()
                .unwrap();
            browser
                .request(
                    "POST",
                    "/d2l/api/csrf",
                    Some(b"{}"),
                    Some("application/json"),
                    false,
                    1024,
                )
                .unwrap()
                .json()
                .unwrap();
            let file = browser
                .request("GET", "/d2l/api/file", None, None, true, 1024)
                .unwrap();
            assert_eq!(file.bytes, b"%PDF-fixture");
            // Mobile JSON stays on the official worker; only binary GET
            // downloads may use fetch in the same profile and origin.
            browser.profile.service = Service::Omnivox;
            let file = browser
                .request("GET", "/Mobl/file", None, None, true, 1024)
                .unwrap();
            assert_eq!(file.bytes, b"%PDF-fixture");
            assert!(browser
                .request("GET", "/Mobl/file", None, None, true, 2)
                .is_err());
            assert!(browser
                .request("GET", "/Mobl/file", None, None, false, 1024)
                .is_err());
            assert!(browser
                .request("POST", "/Mobl/file", Some(b"{}"), None, true, 1024)
                .is_err());
            assert!(browser
                .request(
                    "GET",
                    "https://other.example/Mobl/file",
                    None,
                    None,
                    true,
                    1024
                )
                .is_err());
            assert!(browser
                .request("GET", "/Mobl/redirect", None, None, true, 1024)
                .is_err());
            browser.evaluate("(()=>{window.userAgentRequete='OVX fixture';window.Skytech={Commun:{Utils:{LocalStorage:{GetData:(key,fallback)=>key==='X-K'?'site-challenge':fallback}}}};return true})()".into()).unwrap();
            assert_eq!(
                browser
                    .mobile_write("/Mobl/write", &json!({"action":"fixture"}))
                    .unwrap()
                    .json()
                    .unwrap(),
                true
            );
            assert!(browser
                .mobile_write("/Mobl/write-challenge", &json!({}))
                .err()
                .unwrap()
                .contains("not replayed"));
            assert!(browser
                .mobile_write("/Mobl/write-redirect", &json!({}))
                .is_err());
            assert!(browser
                .mobile_write("https://other.example/Mobl/write", &json!({}))
                .is_err());
            browser.profile.service = Service::Brightspace;
            assert!(browser
                .request("GET", "/d2l/api/file", None, None, true, 2)
                .is_err());
            assert!(browser
                .request(
                    "GET",
                    "https://other.example/d2l/api/test",
                    None,
                    None,
                    false,
                    1024
                )
                .is_err());
            assert!(browser
                .request("POST", "/d2l/api/redirect", Some(b"{}"), None, false, 1024)
                .is_err());
            assert_eq!(
                browser
                    .request("POST", "/d2l/api/forbidden", Some(b"{}"), None, false, 1024)
                    .unwrap()
                    .status,
                403
            );
            assert_eq!(
                writes.load(Ordering::SeqCst),
                5,
                "writes must never be replayed"
            );
            drop(browser);
            let saved: Value =
                serde_json::from_slice(&fs::read(dir.join("session.json")).unwrap()).unwrap();
            assert_eq!(saved["service"], "brightspace");
            // End-to-end: a profile token saved in settings reaches the
            // existing connector and returns parsed course data.
            let settings = crate::config::Settings {
                brightspace: Some(crate::config::BrightspaceSettings {
                    url: Some(origin.clone()),
                    token: Some(token.clone()),
                }),
                ..Default::default()
            };
            let reply = crate::mcp::dispatch_tool(&settings, "brightspace_my_courses", &json!({}));
            assert_eq!(reply["isError"], false, "{reply}");
            assert!(!reply.to_string().contains(&token));
            assert!(
                Browser::launch(&token, Service::Brightspace, "https://other.example", false)
                    .is_err()
            );
            let mut browser =
                Browser::launch(&token, Service::Brightspace, &origin, false).unwrap();
            browser
                .wait_ready(&AtomicBool::new(false), Duration::from_secs(10))
                .unwrap();
            let value = browser
                .request("GET", "/d2l/api/cookie", None, None, false, 1024)
                .unwrap()
                .json()
                .unwrap();
            assert!(value["cookie"]
                .as_str()
                .unwrap()
                .contains("session=rotated"));
            browser.profile.identity = Some("\"different-user\"".into());
            assert_eq!(browser.probe().unwrap_err(), ACCOUNT_CHANGED);
            browser
                .request("GET", "/d2l/api/delete", None, None, false, 1024)
                .unwrap();
            drop(browser);
            let cookies: Value =
                serde_json::from_slice(&fs::read(dir.join("cookies.json")).unwrap()).unwrap();
            assert!(cookies
                .as_array()
                .unwrap()
                .iter()
                .all(|c| c["name"] != "session"));
            let mut browser =
                Browser::launch(&token, Service::Brightspace, &origin, false).unwrap();
            // Wait only for document load, not authentication (now deliberately gone).
            for _ in 0..20 {
                if browser
                    .evaluate("location.pathname".into())
                    .unwrap_or(Value::Null)
                    == "/d2l/home"
                {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            assert_eq!(
                browser
                    .request(
                        "GET",
                        "/d2l/api/lp/1.49/users/whoami",
                        None,
                        None,
                        false,
                        1024
                    )
                    .unwrap()
                    .status,
                401
            );
            drop(browser);
            remove(&token).unwrap();
            assert!(!dir.join("session.json").exists());
        });
        stop.store(true, Ordering::SeqCst);
        worker.join().unwrap();
        if let Err(error) = result {
            std::panic::resume_unwind(error)
        }
    });
}
