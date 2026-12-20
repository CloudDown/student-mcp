use super::deadlines::epoch_ms_now;
use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

#[test]
fn html_bodies_are_reported_as_a_changed_college_page() {
    let error = parse_mobile_json(b"  \n<html>login</html>").unwrap_err();
    assert!(error.contains("page may have changed"));
    assert_eq!(parse_mobile_json(br#"{"ok":true}"#).unwrap()["ok"], true);
}

pub(super) fn server(
    responses: Vec<(u16, String)>,
) -> (OmnivoxConfig, std::thread::JoinHandle<Vec<String>>) {
    login_server(
        responses
            .into_iter()
            .map(|(status, body)| (status, String::new(), body))
            .collect(),
    )
}

pub(super) fn login_server(
    responses: Vec<(u16, String, String)>,
) -> (OmnivoxConfig, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let config = OmnivoxConfig {
        base_url: format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port()),
        token: "test-private-token".into(),
        device_id: None,
        auth_hash: None,
    };
    let worker = std::thread::spawn(move || {
        let mut requests = Vec::new();
        for (status, extra, body) in responses {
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
                let mut body = vec![0; content_length];
                reader.read_exact(&mut body).unwrap();
                request.push_str(&String::from_utf8_lossy(&body));
            }
            requests.push(request);
            write!(
                    stream,
                    "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}",
                    body.len()
                )
                .unwrap();
        }
        requests
    });
    (config, worker)
}

fn catalog_body() -> String {
    r#"{"tools":[{"name":"get-courses-summary"},{"name":"get-college-list"}]}"#.into()
}

#[test]
fn mcp_structured_content_wraps_native_arrays_and_scalars_but_preserves_text() {
    for value in [
        json!([{"title":"News"}]),
        json!(true),
        json!("OK"),
        Value::Null,
        json!({"courses":[]}),
    ] {
        let (config, worker) = server(vec![(200, value.to_string())]);
        let settings = crate::config::Settings {
            omnivox: Some(crate::config::OmnivoxSettings {
                url: Some(config.base_url),
                token: Some(config.token),
                ..Default::default()
            }),
            ..Default::default()
        };
        let reply = crate::mcp::dispatch_tool(&settings, "omnivox_my_courses", &json!({}));
        assert_eq!(reply["isError"], false);
        assert!(reply["structuredContent"].is_object());
        assert_eq!(
            reply["structuredContent"],
            if value.is_object() {
                value.clone()
            } else {
                json!({"items":value})
            }
        );
        assert_eq!(
            serde_json::from_str::<Value>(reply["content"][0]["text"].as_str().unwrap()).unwrap(),
            value
        );
        worker.join().unwrap();
    }
}

#[test]
fn extended_tools_dispatch_through_mobile_and_gateway_proxy_without_leaking_auth() {
    let args = json!({"term":"20263","course_id":"course.group","assignment_id":"assignment","teacher_id":"teacher","message_id":"message","query":"exam","month_start":1793480400000_i64,"week_start":1793570400000_i64});
    for college in [false, true] {
        for tool in reads::tools() {
            let name = tool["name"].as_str().unwrap();
            if name == "omnivox_final_grades" {
                // Dedicated NotesFinales browser frame, not a fixed mobile POST.
                continue;
            }
            let (path, expected_body) = reads::request(name, &args).unwrap().unwrap();
            let (mut config, worker) = server(vec![(200, json!({"ok":true,"ListeMessages":[],"AuthHash":"hidden-code","InfosAutoLoginCvir":{"SID":"hidden-sid"},"JsonWebToken":"hidden-jwt","AnSession":"20263"}).to_string())]);
            if college {
                config.token = "SidLea=private;Mobile_AuthentificationASPX=session".into();
                config.device_id = Some("a".repeat(40));
                config.auth_hash = Some("device-code".into());
            }
            let settings = crate::config::Settings {
                omnivox: Some(crate::config::OmnivoxSettings {
                    url: Some(config.base_url),
                    token: Some(config.token.clone()),
                    device_id: config.device_id,
                    auth_hash: config.auth_hash,
                }),
                ..Default::default()
            };
            let reply = crate::mcp::dispatch_tool(&settings, name, &args);
            assert_eq!(reply["isError"], false, "{name}: {reply}");
            for secret in ["hidden-code", "hidden-sid", "hidden-jwt", &config.token] {
                assert!(!reply.to_string().contains(secret), "{name} leaked auth");
            }
            let requests = worker.join().unwrap();
            assert!(
                requests[0].starts_with(&format!("POST /Mobl/{path} ")),
                "{name}: {}",
                requests[0]
            );
            assert!(requests[0].ends_with(&expected_body.to_string()));
            let headers = requests[0].to_ascii_lowercase();
            if college {
                assert!(headers.contains("x-user-agent-ovx: ovx "));
                assert!(headers.contains("cookie: sidlea=private;"));
                assert!(!headers.contains("authorization: bearer"));
            } else {
                assert!(headers.contains("authorization: bearer test-private-token"));
                assert!(headers.contains("x-mcp-auth: test-private-token"));
                assert!(!headers.contains("cookie:"));
            }
        }
    }
}

#[test]
fn extended_reads_resolve_current_term_and_handle_module_blocks() {
    let (config, worker) = server(vec![
        (
            200,
            json!({"AnSessionDisponible":{"AnSessionDefault":"20263"}}).to_string(),
        ),
        (200, json!({"ListeSommaire":[]}).to_string()),
    ]);
    assert!(dispatch(&OmnivoxClient::new(config), "omnivox_absences", &json!({})).is_ok());
    let requests = worker.join().unwrap();
    assert!(requests[0].starts_with("POST /Mobl/LeaCommun/GetDefaultModel "));
    assert!(requests[1].ends_with(r#"{"anSession":"20263"}"#));
    for body in [
        json!({"IsPeriodeArret":true}),
        json!({"IsAvailable":false}),
        json!({"NaviguerPage":"Other.Interception"}),
    ] {
        let (config, worker) = server(vec![(200, body.to_string())]);
        assert!(dispatch(&OmnivoxClient::new(config), "omnivox_forms", &json!({})).is_err());
        worker.join().unwrap();
    }
    let (config, worker) = server(vec![(200, "{}".into())]);
    assert!(
        dispatch(&OmnivoxClient::new(config), "omnivox_absences", &json!({}))
            .unwrap_err()
            .contains("current academic term")
    );
    assert_eq!(worker.join().unwrap().len(), 1);
}
#[test]
fn reads_gateway_routes_with_bearer_and_header_auth() {
    let (config, worker) = server(vec![
        (200, catalog_body()),
        (200, r#"{"college":"Demo"}"#.into()),
        (200, r#"{"courses":[]}"#.into()),
        (200, r#"{"documents":[]}"#.into()),
        (200, r#"{"assignments":[]}"#.into()),
        (200, r#"{"grades":[]}"#.into()),
        (200, r#"{"events":[]}"#.into()),
    ]);
    let client = OmnivoxClient::new(config);
    assert_eq!(client.status().unwrap()["college"]["college"], "Demo");
    client.courses().unwrap();
    client.documents("2434K5EM.1011").unwrap();
    client.assignments(Some("2434K5EM.1011")).unwrap();
    client.grades(None).unwrap();
    client.calendar(Some("week")).unwrap();
    let requests = worker.join().unwrap();
    for request in &requests {
        let lower = request.to_lowercase();
        assert!(lower.contains("authorization: bearer test-private-token"));
        assert!(lower.contains("x-mcp-auth: test-private-token"));
        assert!(!request
            .lines()
            .next()
            .unwrap()
            .contains("test-private-token"));
    }
    assert!(requests[0].starts_with("GET /tools "));
    assert!(requests[1].starts_with("POST /tools/get-college-list "));
    assert!(requests[2].starts_with("POST /tools/get-courses-summary "));
    assert!(requests[3].contains(r#""course_id":"2434K5EM.1011""#));
    assert!(requests[5].starts_with("POST /tools/get-grades-summary "));
    assert!(requests[6].contains(r#""range":"week""#));
}

#[test]
fn college_status_counts_real_courses_only() {
    let (config, worker) = server(vec![(
        200,
        json!({"ListeCours":[
            {"IdCoursGroupe":0,"Titre":"Léa"},
            {"IdCoursGroupe":1,"NoCours":"MAT101","NoGroupe":"0001","Titre":"Mathématiques"}
        ]})
        .to_string(),
    )]);
    let client = OmnivoxClient::new(OmnivoxConfig {
        base_url: config.base_url,
        token: "session=fixture; other=value".into(),
        device_id: None,
        auth_hash: None,
    });
    assert_eq!(client.status().unwrap()["courses"], 1);
    worker.join().unwrap();
}

#[test]
fn expired_keys_and_blocks_do_not_expose_secrets() {
    for (code, body) in [
        (401, "test-private-token"),
        (403, "test-private-token"),
        (409, r#"{"error":"complete form test-private-token"}"#),
    ] {
        let (config, worker) = server(vec![(code, body.into())]);
        let error = OmnivoxClient::new(config).status().unwrap_err();
        assert!(!error.contains("test-private-token"));
        worker.join().unwrap();
    }
}

#[test]
fn rejects_html_catalogs_and_unknown_gateways() {
    let (config, worker) = server(vec![(200, "<html>login</html>".into())]);
    assert!(OmnivoxClient::new(config).status().is_err());
    worker.join().unwrap();
    let (config, worker) = server(vec![(200, r#"{"tools":[{"name":"other"}]}"#.into())]);
    assert!(OmnivoxClient::new(config).status().is_err());
    worker.join().unwrap();
}

#[test]
fn activation_failure_preserves_existing_credentials() {
    let (config, worker) = server(vec![(401, "{}".into())]);
    let mut settings = crate::config::Settings {
        omnivox: Some(crate::config::OmnivoxSettings {
            url: Some("http://127.0.0.1:3999".into()),
            token: Some("old-token".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    assert!(activate(&mut settings, &config.base_url, &config.token).is_err());
    assert_eq!(settings.omnivox().unwrap().token, "old-token");
    worker.join().unwrap();
}

#[test]
fn activation_persists_only_after_the_gateway_catalog_is_verified() {
    crate::config::tests::with_temp_config(|| {
        let (config, worker) = server(vec![
            (200, catalog_body()),
            (200, r#"{"college":"Demo"}"#.into()),
        ]);
        let mut settings = crate::config::Settings::default();
        activate(&mut settings, &config.base_url, &config.token).unwrap();
        let saved = crate::config::Settings::load();
        assert_eq!(saved.omnivox().unwrap().token, config.token);
        assert_eq!(saved.services_active(), vec!["omnivox"]);
        assert!(crate::mcp::tool_definitions(&saved)
            .iter()
            .any(|tool| tool["name"] == "student_courses"
                && tool["inputSchema"]["properties"]["service"]["enum"] == json!(["omnivox"])));
        worker.join().unwrap();
    });
}

#[test]
fn mcp_dispatch_reads_courses_and_rejects_invalid_course_ids() {
    let (config, worker) = server(vec![(
        200,
        r#"{"courses":[{"id":"2434K5EM.1011"}]}"#.into(),
    )]);
    let settings = crate::config::Settings {
        omnivox: Some(crate::config::OmnivoxSettings {
            url: Some(config.base_url),
            token: Some(config.token),
            ..Default::default()
        }),
        ..Default::default()
    };
    let reply = crate::mcp::dispatch_tool(&settings, "omnivox_my_courses", &json!({}));
    assert_eq!(reply["isError"], false);
    let courses: Value =
        serde_json::from_str(reply["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(courses["courses"][0]["id"], "2434K5EM.1011");
    worker.join().unwrap();
    for args in [
        json!({}),
        json!({"course_id":""}),
        json!({"course_id":"../users"}),
        json!({"course_id":"a/b"}),
    ] {
        assert_eq!(
            crate::mcp::dispatch_tool(&settings, "omnivox_course_documents", &args)["isError"],
            true
        );
    }
}

#[test]
fn direct_academic_reads_use_the_same_session_as_an_explicit_term() {
    for name in [
        "omnivox_grades",
        "omnivox_course_documents",
        "omnivox_assignments",
        "omnivox_schedule",
    ] {
        let (mut config, worker) = server(vec![
            (
                200,
                json!({"AnSession":"20271","AnSessionDisponible":{"AnSessionDefault":"20263"}})
                    .to_string(),
            ),
            (200, "{}".into()),
            (200, "{}".into()),
        ]);
        config.token = "SidLea=abc;Mobile=tok".into();
        let client = OmnivoxClient::new(config);
        let mut args = json!({"course_id":"MAT101.0001"});
        dispatch(&client, name, &args).unwrap();
        args["term"] = json!("20271");
        dispatch(&client, name, &args).unwrap();
        let requests = worker.join().unwrap();
        assert!(requests[0].starts_with("POST /Mobl/LeaCommun/GetDefaultModel "));
        assert!(requests[1].contains(r#""AnSession":"20271""#));
        assert_eq!(
            requests[1].lines().last(),
            requests[2].lines().last(),
            "{name}"
        );
    }
}

#[test]
fn school_calendar_supplies_filters_and_keeps_lea_separate() {
    let (mut config, worker) = server(vec![(200, "{}".into()); 4]);
    config.token = "SidLea=abc;Mobile=tok".into();
    let client = OmnivoxClient::new(config);
    client.calendar(None).unwrap();
    for (name, args) in [
        ("omnivox_calendar_page", json!({"term":"20263","offset":-1})),
        (
            "omnivox_calendar_month",
            json!({"term":"20263","month_start":1234}),
        ),
        (
            "omnivox_calendar_page",
            json!({"term":"20263","calendar_type":"lea"}),
        ),
    ] {
        dispatch(&client, name, &args).unwrap();
    }
    let requests = worker.join().unwrap();
    for request in &requests[..3] {
        assert!(request.starts_with("POST /Mobl/Calendrier/GetCalendrier"));
        assert!(request.contains(r#""filtresDisabled[0].Key":"CalScolaire""#));
        assert!(request.contains(r#""filtresDisabled[6].Value":false"#));
    }
    assert!(requests[1].contains(r#""decalagePagination":-1"#));
    assert!(requests[2].contains(r#""moisCourant":1234"#));
    assert!(!requests[3].contains("filtresDisabled"));
}

#[test]
fn mio_search_continues_the_same_query_and_detects_drift() {
    let first = json!({"ListeMessages":[{"Id":"a"},{"Id":"b"}],"NbMessagesTotal":3});
    let second = json!({"ListeMessages":[{"Id":"a"},{"Id":"B"},{"Id":"c"}],"NbMessagesTotal":3});
    let (config, worker) = server(vec![(200, first.to_string()), (200, second.to_string())]);
    let client = OmnivoxClient::new(config);
    let args = json!({"account_id":"one","folder_id":"folder","query":"cours","limit":2});
    let page = dispatch(&client, "omnivox_mio_search", &args).unwrap();
    let next = &page["continuation"];
    assert_eq!(next["account_id"], "one");
    assert_eq!(next["offset"], 2);
    let last = dispatch(&client, "omnivox_mio_search", next).unwrap();
    assert_eq!(last["ListeMessages"], json!([{"Id":"c"}]));
    assert!(last["continuation"].is_null());
    assert_eq!(last["partial"], false);
    let requests = worker.join().unwrap();
    assert!(requests[1].starts_with("POST /Mobl/Mio/SearchMessages "));
    assert!(requests[1].contains(r#""NbMessages":4"#));
    assert!(requests[1].contains(r#""SearchText":"cours""#));
    assert!(requests[1].contains(r#""IdFolder":"folder""#));
    let capped = reads::search_page(first, next).unwrap();
    assert_eq!(capped["partial"], true);
    assert!(capped["continuation"].is_null());
    assert!(reads::search_page(json!({"ListeMessages":[{"Id":"new"},{"Id":"a"}]}), next).is_err());
    let rows = (0..100)
        .map(|i| json!({"Id":i.to_string()}))
        .collect::<Vec<_>>();
    let capped = reads::search_page(
        json!({"ListeMessages":rows,"NbMessagesTotal":168}),
        &json!({"query":"cours","limit":100}),
    )
    .unwrap();
    assert_eq!(capped["ListeMessages"].as_array().unwrap().len(), 100);
    assert_eq!(capped["partial"], true);
    assert!(capped["continuation"].is_null());
    assert!(reads::request("omnivox_mio_search", &json!({"query":"cours","offset":100})).is_err());
}

#[test]
fn deadlines_keep_assignments_inside_the_due_window() {
    let due = epoch_ms_now() + 3 * 86_400_000;
    let past = epoch_ms_now() - 86_400_000;
    let (config, worker) = server(vec![
            (
                200,
                json!({
                    "AnSession":"20271","ListeCours": [
                        {"IdCoursGroupe": 0},
                        {"IdCoursGroupe": 1, "NoCours": "2434K5EM", "NoGroupe": "1011", "Titre": "Algo"},
                        {"IdCoursGroupe": 2, "NoCours": "2434K6EM", "NoGroupe": "1011", "NomCours": "Web"}
                    ]
                })
                .to_string(),
            ),
            (
                200,
                json!({
                    "ListeTravaux": [
                        {"IDTravail": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee", "Titre": "TP1", "DateHeureRemise": due, "EstRemis": false},
                        {"IDTravail": "bbbbbbbb-bbbb-cccc-dddd-eeeeeeeeeeee", "Titre": "Old", "DateHeureRemise": past, "EstRemis": true}
                    ]
                })
                .to_string(),
            ),
            (200, json!({"ListeTravaux": []}).to_string()),
        ]);
    let settings = crate::config::Settings {
        omnivox: Some(crate::config::OmnivoxSettings {
            url: Some(config.base_url),
            token: Some("SidLea=abc;Mobile=tok".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let reply = crate::mcp::dispatch_tool(
        &settings,
        "student_deadlines",
        &json!({"service":"omnivox","course_ids":["2434K5EM.1011", "2434K6EM.1011"]}),
    );
    assert_eq!(reply["isError"], false, "{reply}");
    let result = &reply["structuredContent"];
    assert_eq!(result["count"], 1);
    assert_eq!(result["deadlines"][0]["name"], "TP1");
    assert_eq!(result["deadlines"][0]["course_id"], "2434K5EM.1011");
    assert_eq!(result["deadlines"][0]["kind"], "assignment");
    assert_eq!(result["partial"], false);
    let requests = worker.join().unwrap();
    assert!(requests[1..]
        .iter()
        .all(|r| r.contains(r#""AnSession":"20271""#)));
}
