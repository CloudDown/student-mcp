use super::files::file_download_url;
use super::search_terms::{haystack_matches, normalize_tokens};
use super::transport::append_params;
use super::*;
use crate::delivery::{mcp_content_for_file, pdf::*, read_document};
use crate::redact::scrub;
use std::sync::Arc;
use std::time::Duration;

pub(crate) fn server(responses: Vec<Value>) -> (String, std::thread::JoinHandle<Vec<String>>) {
    raw_server(
        responses
            .into_iter()
            .map(|response| {
                let body = response.to_string().into_bytes();
                (200, "application/json".into(), Vec::new(), body)
            })
            .collect(),
    )
}

type RawResponse = (u16, String, Vec<(String, String)>, Vec<u8>);
pub(crate) fn raw_server(
    responses: Vec<RawResponse>,
) -> (String, std::thread::JoinHandle<Vec<String>>) {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base_url = format!("http://{}/moodle", listener.local_addr().unwrap());
    let worker = std::thread::spawn(move || {
        let mut requests = Vec::new();
        for (status, content_type, extra_headers, body) in responses {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                request.push_str(&line);
                if line == "\r\n" {
                    break;
                }
                if let Some((key, value)) = line.split_once(':') {
                    if key.eq_ignore_ascii_case("Content-Length") {
                        length = value.trim().parse().unwrap();
                    }
                }
            }
            let mut incoming = vec![0; length];
            reader.read_exact(&mut incoming).unwrap();
            request.push_str(std::str::from_utf8(&incoming).unwrap());
            requests.push(request);
            let mut headers = format!(
                    "HTTP/1.1 {status} OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n",
                    body.len()
                );
            for (key, value) in extra_headers {
                headers.push_str(&format!("{key}: {value}\r\n"));
            }
            headers.push_str("\r\n");
            stream.write_all(headers.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
        }
        requests
    });
    (base_url, worker)
}

#[test]
fn reserved_parameters_and_php_aliases_are_rejected_before_network_access() {
    let client = MoodleClient::new(&MoodleConfig {
        base_url: "http://127.0.0.1:0".into(),
        token: "private-token".into(),
    });
    for key in [
        "wsfunction",
        "wstoken",
        "moodlewsrestformat",
        "wsusername",
        "wspassword",
        "wsfunction[0]",
        " wsfunction",
        "wsfunction\0",
    ] {
        let args = json!({key: "replacement"});
        let error = client.call("core_course_get_contents", &args).unwrap_err();
        assert!(error.contains("parameter"), "{key}: {error}");
    }
    assert!(client
        .call("core_course_get_contents", &json!([]))
        .unwrap_err()
        .contains("object"));
}

#[test]
fn moodle_api_errors_are_mcp_errors_and_secrets_are_scrubbed() {
    let (url, worker) = server(vec![
        json!({"exception":"moodle_exception","errorcode":"accessdenied","message":"Denied PRIVATE-TOKEN","debuginfo":"PRIVATE-TOKEN"}),
    ]);
    let settings = crate::config::Settings {
        moodle: Some(crate::config::MoodleSettings {
            url: Some(url),
            token: Some("PRIVATE-TOKEN".into()),
        }),
        ..Default::default()
    };
    let reply =
        crate::mcp::dispatch_tool(&settings, "moodle_course_content", &json!({"courseid": 1}));
    assert!(worker.join().unwrap()[0]
        .starts_with("POST /moodle/webservice/rest/server.php HTTP/1.1\r\n"));
    assert_eq!(reply["isError"], true);
    assert!(reply.to_string().contains("accessdenied"));
    assert!(!reply.to_string().contains("PRIVATE-TOKEN"));
}

#[test]
fn mobile_token_prefers_a_post_body() {
    let (url, worker) = server(vec![json!({"token": "MOBILE-TOKEN"})]);
    let token = request_mobile_token(&url, "jane.doe", "p@ss+word").unwrap();
    assert_eq!(token, "MOBILE-TOKEN");
    let request = worker.join().unwrap().remove(0);
    assert!(
        request.starts_with("POST /moodle/login/token.php HTTP/1.1"),
        "{request}"
    );
    let (headers, body) = request.split_once("\r\n\r\n").unwrap();
    assert!(!headers.contains("password="), "{request}");
    assert!(body.contains("username=jane.doe"), "{request}");
    assert!(body.contains("password=p%40ss%2Bword"), "{request}");
    assert!(body.contains("service=moodle_mobile_app"), "{request}");
    assert!(
        headers.to_ascii_lowercase().contains("user-agent:") && headers.contains("Mozilla/5.0"),
        "school WAFs reject the default ureq agent: {request}"
    );
}

#[test]
fn mobile_token_falls_back_to_get_when_post_returns_no_token() {
    let (url, worker) = server(vec![
        json!({"error": "use the query string"}),
        json!({"token": "MOBILE-TOKEN"}),
    ]);
    let token = request_mobile_token(&url, "jane.doe", "secret").unwrap();
    assert_eq!(token, "MOBILE-TOKEN");
    let requests = worker.join().unwrap();
    assert!(requests[0].starts_with("POST "), "{requests:?}");
    assert!(
        requests[1].starts_with("GET /moodle/login/token.php?"),
        "{requests:?}"
    );
    assert!(requests[1].contains("password=secret"), "{requests:?}");
}

#[test]
fn mobile_token_falls_back_when_post_returns_html() {
    let (url, worker) = raw_server(vec![
        (
            200,
            "text/html".into(),
            Vec::new(),
            b"<html>login</html>".to_vec(),
        ),
        (
            200,
            "application/json".into(),
            Vec::new(),
            br#"{"token":"MOBILE-TOKEN"}"#.to_vec(),
        ),
    ]);
    let token = request_mobile_token(&url, "jane.doe", "secret").unwrap();
    assert_eq!(token, "MOBILE-TOKEN");
    let requests = worker.join().unwrap();
    assert!(requests[0].starts_with("POST "), "{requests:?}");
    assert!(requests[1].starts_with("GET "), "{requests:?}");
}

#[test]
fn mobile_token_html_does_not_use_the_old_toast() {
    let (url, worker) = raw_server(vec![
        (
            200,
            "text/html".into(),
            Vec::new(),
            b"<html>login</html>".to_vec(),
        ),
        (
            200,
            "text/html".into(),
            Vec::new(),
            b"<html>still html</html>".to_vec(),
        ),
    ]);
    let error = request_mobile_token(&url, "jane.doe", "secret").unwrap_err();
    let _ = worker.join();
    assert!(!error.contains("did not return a token"), "{error}");
    assert!(error.contains("did not provide a mobile token"), "{error}");
}

#[test]
fn credentialed_calls_do_not_follow_redirects() {
    let (url, worker) = raw_server(vec![(
        307,
        "application/json".into(),
        vec![("Location".into(), "http://127.0.0.1:9/stolen".into())],
        b"{}".to_vec(),
    )]);
    let error = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "PRIVATE-TOKEN".into(),
    })
    .call("core_webservice_get_site_info", &json!({}))
    .unwrap_err();
    let requests = worker.join().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0].contains("wstoken=PRIVATE-TOKEN"),
        "{requests:?}"
    );
    assert!(error.contains("redirected"), "{error}");
}

#[test]
fn function_names_are_identifiers() {
    let client = MoodleClient::new(&MoodleConfig {
        base_url: "http://127.0.0.1:0".into(),
        token: "private-token".into(),
    });
    let error = client
        .call(
            "core_course_get_contents&wsfunction=core_user_create_users",
            &json!({}),
        )
        .unwrap_err();
    assert!(error.contains("function name"), "{error}");
}

#[cfg(unix)]
#[test]
fn pdf_workspace_is_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_job_dir().expect("temp dir");
    let mode = std::fs::metadata(&dir).unwrap().permissions().mode();
    assert_eq!(mode & 0o077, 0, "mode {mode:o}");
    let parent = std::fs::metadata(dir.parent().unwrap())
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(parent & 0o077, 0, "parent mode {parent:o}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn mobile_token_maps_invalidlogin() {
    let (url, worker) = server(vec![json!({"errorcode":"invalidlogin","error":"nope"})]);
    let error = request_mobile_token(&url, "jane.doe", "secret").unwrap_err();
    let requests = worker.join().unwrap();
    assert_eq!(requests.len(), 1, "a refused login must not be retried");
    assert!(requests[0].starts_with("POST "), "{requests:?}");
    assert!(error.contains("Moodle refused the login"), "{error}");
}

#[test]
fn plain_text_strips_html_and_entities() {
    assert_eq!(
        plain_text("<p>Bonjour&nbsp;<b>Max</b> &amp; cie&#39;s</p>"),
        "Bonjour Max & cie's"
    );
}

#[test]
fn pdf_range_caps_per_call_and_reports_continuation() {
    let first = resolve_pdf_range(None, None, 100).unwrap();
    assert_eq!((first.from, first.to), (1, MAX_PDF_PAGES));
    let mid = resolve_pdf_range(Some(90), None, 100).unwrap();
    assert_eq!((mid.from, mid.to), (90, 93));
    let note = pdf_result_note(true, 1, MAX_PDF_PAGES, 100, Some(MAX_PDF_PAGES + 1));
    assert!(
        note.contains("nextPageFrom") || note.contains(&format!("page_from={}", MAX_PDF_PAGES + 1)),
        "{note}"
    );
    assert!(
        note.contains("incomplete") || note.contains("continue"),
        "{note}"
    );
    assert!(resolve_pdf_range(Some(20), Some(10), 50).is_err());
    assert!(resolve_pdf_range(Some(200), None, 50).is_err());
    // Even a short tail is explicit: small windows never expand silently.
    let short = resolve_pdf_range(None, None, 30).unwrap();
    assert_eq!((short.from, short.to), (1, 4));
    let tail = resolve_pdf_range(Some(29), None, 30).unwrap();
    assert_eq!((tail.from, tail.to), (29, 30));
    assert!(!pdf_result_note(false, 29, 30, 30, None).contains("incomplete"));
    assert_eq!(resolve_pdf_range(Some(1), Some(100), 100).unwrap().to, 8);
    // Huge documents still window, and explicit page_to is honored.
    let huge = resolve_pdf_range(Some(25), Some(30), 400).unwrap();
    assert_eq!((huge.from, huge.to), (25, 30));
}

#[test]
fn pdf_search_skips_the_toc_and_finds_the_real_section() {
    assert!(!contains_section("1œuvre", "œuvre"));
    assert!(contains_section("1œuvre puis œuvre", "œuvre"));
    let mut pages: Vec<String> = (1..=30)
        .map(|page| format!("Page {page}\nExercices du chapitre 3"))
        .collect();
    pages[1] = "Sommaire\n3.3 Taux de variation instantane .... 26".into();
    pages[25] = "3.3 Taux de variation instantane\nLe mouvement rectiligne".into();
    let matches = find_pdf_matches(&pages, "3.3");
    assert_eq!(matches[0].0, 2, "{matches:?}");
    assert!(looks_like_toc(2, &pages));
    let best = matches
        .iter()
        .map(|(page, _)| *page)
        .find(|page| *page > 2 && !looks_like_toc(*page, &pages));
    assert_eq!(best, Some(26));
    assert!(contains_section("chapitre 3.3 ici", "3.3"));
    assert!(!contains_section("chapitre 13.3 ici", "3.3"));
    assert!(!contains_section("exercice 3.30 ici", "3.3"));
    assert!(contains_section(
        &normalize_text("La dérivée et le taux de variation"),
        &normalize_text("derivee")
    ));
    let outline = pdf_outline(&pages);
    assert!(
        outline
            .iter()
            .any(|(page, title)| *page == 26 && title.contains("3.3")),
        "{outline:?}"
    );
}

#[test]
#[ignore = "requires Ghostscript and Poppler; run explicitly in PDF integration CI"]
fn pdf_section_search_targets_the_matching_page() {
    crate::config::tests::with_temp_config(|| {
        if std::process::Command::new("gs")
            .arg("--version")
            .output()
            .is_err()
        {
            panic!("Ghostscript is required for this integration test");
        }
        let Some(dir) = temp_job_dir() else {
            panic!("Cannot create PDF workspace");
        };
        let postscript = dir.join("fixture.ps");
        let pdf_path = dir.join("fixture.pdf");
        let source = r#"%!PS
/Helvetica findfont 14 scalefont setfont
1 1 30 {
  /p exch def
  72 740 moveto (MTH0101 - Calcul differentiel - page ) show p 3 string cvs show
  72 710 moveto (Exercices et exemples du chapitre 3 : limites, continuite, derivation.) show
  72 680 moveto (On calcule le taux de variation et la pente de la tangente.) show
  72 650 moveto (La notation de Leibniz resume la derivee comme un quotient differentiel.) show
  p 26 eq {
    72 620 moveto (3.3 Taux de variation instantane) show
    72 590 moveto (Le mouvement rectiligne et la notation de Leibniz.) show
  } if
  showpage
} for
"#;
        let built = std::fs::write(&postscript, source).is_ok()
            && std::process::Command::new("gs")
                .args(["-q", "-dNOPAUSE", "-dBATCH", "-sDEVICE=pdfwrite"])
                .arg(format!("-sOutputFile={}", pdf_path.display()))
                .arg(&postscript)
                .status()
                .map(|status| status.success())
                .unwrap_or(false);
        if !built {
            let _ = std::fs::remove_dir_all(&dir);
            panic!("Cannot build PDF fixture");
        }
        let pdf = std::fs::read(&pdf_path).unwrap();
        let (url, worker) = raw_server(vec![(200, "application/pdf".into(), Vec::new(), pdf)]);
        let client = MoodleClient::new(&MoodleConfig {
            base_url: url.clone(),
            token: "private-token".into(),
        });
        let fileurl = format!("{url}/pluginfile.php/1/mod_resource/content/0/ch3.pdf");
        let listener = crate::http::bind(0).unwrap();
        let share_port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let _ = crate::http::serve_controlled(
                listener,
                std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
            );
        });
        let link_guard = crate::share::LINK_LOCK.lock().unwrap();
        crate::share::set_port(share_port);
        let data = client
            .download_file(
                &fileurl,
                &FileQuery {
                    format: FileFormat::Text,
                    find: Some("3.3".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        let original = client
            .download_file(&fileurl, &FileQuery::default())
            .unwrap();
        let links = &original["links"];
        assert_eq!(links["localOnly"], true, "{data}");
        let mut part = Vec::new();
        ureq::get(links["download"].as_str().unwrap())
            .call()
            .unwrap()
            .into_reader()
            .read_to_end(&mut part)
            .unwrap();
        assert_eq!(pdf_page_count(&part), Some(30));
        drop(link_guard);
        let _ = worker.join();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(data["totalPages"], 30);
        assert_eq!(data["matchedPage"], 26, "{data}");
        assert_eq!(data["pageFrom"], 26);
        assert_eq!(data["pageTo"], 29);
        assert_eq!(data["nextPageFrom"], 30);
        assert_eq!(data["truncated"], true);
        assert!(
            data["text"]
                .as_str()
                .unwrap_or_default()
                .contains("Taux de variation"),
            "{data}"
        );
        assert_eq!(data["pages"].as_array().unwrap().len(), 4);
        assert!(data.get("file").is_none());
        let images = client
            .download_file(
                &fileurl,
                &FileQuery {
                    format: FileFormat::Images,
                    page_from: Some(26),
                    page_to: Some(27),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(images["pages"].as_array().unwrap().len(), 2);
        assert!(images.get("file").is_none());
        assert!(images.get("text").is_some());
        assert!(
            data["outline"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["page"] == 26
                    && entry["title"].as_str().unwrap_or_default().contains("3.3")),
            "{data}"
        );
        assert!(
            data["note"]
                .as_str()
                .unwrap_or_default()
                .contains("page 26"),
            "{data}"
        );
    });
}

#[test]
fn my_courses_hides_ended_and_hidden_by_default() {
    let now = unix_now();
    let (url, worker) = server(vec![
        json!({"userid": 7, "functions": []}),
        json!([
            {
                "id": 1,
                "shortname": "LIVE",
                "fullname": "Live",
                "visible": 1,
                "startdate": now - 10,
                "enddate": now + 86_400,
                "lastaccess": now,
                "isfavourite": true,
                "progress": null
            },
            {
                "id": 2,
                "shortname": "OLD",
                "fullname": "Old",
                "visible": 1,
                "startdate": now - 200 * 86_400,
                "enddate": now - 40 * 86_400,
                "lastaccess": now - 50 * 86_400,
                "isfavourite": false,
                "progress": null
            },
            {
                "id": 3,
                "shortname": "HIDE",
                "fullname": "Hidden",
                "visible": 0,
                "startdate": now - 10,
                "enddate": now + 86_400,
                "lastaccess": now,
                "isfavourite": false,
                "progress": null
            }
        ]),
    ]);
    let client = MoodleClient::new(&crate::config::MoodleConfig {
        base_url: url,
        token: "token".into(),
    });
    let compact = client.my_courses(false).unwrap();
    let ids: Vec<i64> = compact["courses"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|course| course["id"].as_i64())
        .collect();
    assert_eq!(ids, vec![1]);
    worker.join().unwrap();
}

#[test]
fn params_flatten_like_moodle_expects() {
    let mut form = Vec::new();
    append_params(
        &json!({ "courseid": 42, "courseids": [7, 8] }),
        &mut form,
        "",
    );
    assert!(form.contains(&("courseid".to_string(), "42".to_string())));
    assert!(form.contains(&("courseids[0]".to_string(), "7".to_string())));
    assert!(form.contains(&("courseids[1]".to_string(), "8".to_string())));
}

#[test]
fn scrub_hides_tokens_and_passwords() {
    let value = scrub(
        json!({ "wstoken": "SECRET", "other": "contains SECRET here", "ok": 1 }),
        "SECRET",
    );
    assert_eq!(value["wstoken"], json!("[redacted]"));
    assert_eq!(value["other"], json!("contains [redacted] here"));
    assert_eq!(value["ok"], json!(1));
}

#[test]
fn file_url_rewrites_pluginfile_and_ignores_injected_tokens() {
    let url = file_download_url(
            "https://moodle.polymtl.ca",
            "SECRET",
            "https://moodle.polymtl.ca/pluginfile.php/9/mod_resource/content/0/TD5.pdf?forcedownload=1&token=injected",
        )
        .unwrap();
    assert!(
        url.starts_with(
            "https://moodle.polymtl.ca/webservice/pluginfile.php/9/mod_resource/content/0/TD5.pdf?"
        ),
        "{url}"
    );
    assert!(url.contains("token=SECRET"), "{url}");
    assert!(url.contains("forcedownload=1"), "{url}");
    assert!(!url.contains("injected"), "{url}");
    assert!(file_download_url(
        "https://moodle.polymtl.ca",
        "SECRET",
        "https://evil.example/pluginfile.php/9/mod_resource/content/0/TD5.pdf",
    )
    .is_err());
    assert!(file_download_url(
        "https://moodle.polymtl.ca",
        "SECRET",
        "https://moodle.polymtl.ca/login/index.php",
    )
    .is_err());
}

#[test]
fn moodle_file_downloads_with_stored_token_and_returns_text() {
    let body = b"TD 5: exercise one";
    let (url, worker) = raw_server(vec![(
        200,
        "text/plain".into(),
        vec![(
            "Content-Disposition".into(),
            r#"attachment; filename="TD5.txt""#.into(),
        )],
        body.to_vec(),
    )]);
    let settings = crate::config::Settings {
        moodle: Some(crate::config::MoodleSettings {
            url: Some(url.clone()),
            token: Some("PRIVATE-TOKEN".into()),
        }),
        ..Default::default()
    };
    let fileurl = format!("{url}/pluginfile.php/9/mod_resource/content/0/TD5.txt");
    let reply = crate::mcp::dispatch_tool(
        &settings,
        "moodle_file",
        &json!({ "fileurl": fileurl, "format":"text" }),
    );
    let request = worker.join().unwrap().remove(0);
    assert!(
        request
            .starts_with("GET /moodle/webservice/pluginfile.php/9/mod_resource/content/0/TD5.txt?"),
        "{request}"
    );
    assert!(request.contains("token=PRIVATE-TOKEN"), "{request}");
    assert_eq!(reply["isError"], false);
    let text = reply["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("TD 5: exercise one"), "{text}");
    assert!(text.contains("TD5.txt"), "{text}");
    assert!(!text.contains("PRIVATE-TOKEN"), "{text}");
    assert!(!reply.to_string().contains("PRIVATE-TOKEN"));
}

#[test]
fn document_id_reuses_bytes_after_server_stops_and_cannot_cross_accounts() {
    let body = b"Cached lecture";
    let (url, worker) = raw_server(vec![(200, "text/plain".into(), vec![], body.to_vec())]);
    let mut settings = crate::config::Settings {
        moodle: Some(crate::config::MoodleSettings {
            url: Some(url.clone()),
            token: Some("private-cache-token".into()),
        }),
        ..Default::default()
    };
    let first = crate::mcp::dispatch_tool(
        &settings,
        "moodle_file",
        &json!({"fileurl":format!("{url}/pluginfile.php/9/mod_resource/content/0/cache.txt")}),
    );
    assert_eq!(first["isError"], false, "{first}");
    let metadata: Value =
        serde_json::from_str(first["content"][0]["text"].as_str().unwrap()).unwrap();
    let id = metadata["documentId"].as_str().unwrap();
    assert_eq!(worker.join().unwrap().len(), 1); // school listener gone
    let again = crate::mcp::dispatch_tool(
        &settings,
        "student_file",
        &json!({"service":"moodle","document_id":id,"format":"text"}),
    );
    assert_eq!(again["isError"], false, "{again}");
    assert!(again["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("Cached lecture"));
    settings.accounts.push(crate::config::Account {
        id: "second-cache-account".into(),
        service: "moodle".into(),
        moodle: settings.moodle.clone(),
        omnivox: None,
        brightspace: None,
        canvas: None,
        ecoledirecte: None,
        pronote: None,
    });
    let other = crate::mcp::dispatch_tool(
        &settings,
        "student_file",
        &json!({"service":"moodle","account_id":"second-cache-account","document_id":id,"format":"text"}),
    );
    assert_eq!(other["isError"], true);
    settings.disabled_accounts.push("moodle/moodle".into());
    assert_eq!(
        crate::mcp::dispatch_tool(
            &settings,
            "moodle_file",
            &json!({"account_id":"moodle","document_id":id})
        )["isError"],
        true
    );
}

#[test]
fn default_pdf_delivery_needs_no_pdf_tools_or_duplicate_representations() {
    let pdf = b"%PDF-1.4 original-file";
    let (url, worker) = raw_server(vec![(200, "application/pdf".into(), vec![], pdf.to_vec())]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url.clone(),
        token: "private-token".into(),
    });
    let fileurl = format!("{url}/pluginfile.php/1/mod_resource/content/0/notes.pdf");
    let data = client
        .download_file(&fileurl, &FileQuery::default())
        .unwrap();
    assert!(data.get("file").is_some());
    for key in ["text", "ocrText", "pages", "outline", "matches"] {
        assert!(data.get(key).is_none(), "unexpected {key}");
    }
    assert_eq!(worker.join().unwrap().len(), 1);
    let again = client
        .download_file(&fileurl, &FileQuery::default())
        .unwrap();
    assert_eq!(again["file"], data["file"]);
}

#[test]
fn resources_include_the_real_section_even_inside_a_subsection() {
    let (url, worker) = server(vec![
        json!({"pages":[{"id":1,"coursemodule":10,"name":"Page"}]}),
        json!({"resources":[]}),
        json!({"urls":[]}),
        json!({"folders":[]}),
        json!({"books":[]}),
        json!([{"id":2,"section":1,"name":"Semaine 1","modules":[
                {"id":10,"name":"Page","modname":"page","uservisible":true}]}]),
    ]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "fixture".into(),
    });
    let resources = client.resources(42).unwrap();
    assert_eq!(resources["sectionDataAvailable"], true);
    assert_eq!(resources["resources"][0]["sectionid"], 2);
    assert_eq!(resources["resources"][0]["section"], "Semaine 1");
    worker.join().unwrap();
}

#[test]
fn grades_use_the_user_report_weight_when_grade_items_omit_it() {
    let (url, worker) = server(vec![
        json!({"userid": 42}),
        json!({"usergrades": [{"courseid": 15, "gradeitems": [
                {"id": 7, "itemname": "TP", "itemtype": "mod", "graderaw": 16.0,
                    "grademax": 20.0, "gradeformatted": "16,00"}]}]}),
        json!({"userid": 42}),
        json!({"tables": [{"tabledata": [
                {"itemname": {"id": "row_7_42"}, "weight": {"content": "40.00 %"}}]}]}),
    ]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "fixture".into(),
    });
    let grades = client.grades_for_course(15).unwrap();
    assert_eq!(grades["weightsAvailable"], true);
    assert_eq!(grades["weightsSource"], "grades_table");
    assert_eq!(grades["grades"][0]["weight"], 0.4);
    assert_eq!(grades["grades"][0]["weightFormatted"], "40.00 %");
    worker.join().unwrap();
}

#[test]
fn assignment_status_uses_moodle_booleans_instead_of_contradicting_them() {
    let (url, worker) = server(vec![
        json!({"lastattempt": {"submission": {"status": "new", "timemodified": 1700},
                "submissionsenabled": true, "locked": false, "cansubmit": true,
                "canedit": true, "gradingstatus": "notgraded"}}),
        json!({"lastattempt": {"submission": {"status": "submitted", "timemodified": 1234},
                "submissionsenabled": true, "locked": false, "cansubmit": false,
                "gradingstatus": "notgraded"}}),
        json!({"lastattempt": {"submission": {"status": "draft", "timemodified": 99},
                "submissionsenabled": true, "locked": true, "cansubmit": false}}),
    ]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "fixture".into(),
    });
    let open = client.assignment_status(5, None).unwrap();
    assert_eq!(open["status"], "open");
    assert_eq!(open["canSubmit"], true);
    assert!(open["timeSubmitted"].is_null());
    assert!(open["canSubmitReason"].as_str().unwrap().contains("allows"));
    let submitted = client.assignment_status(5, None).unwrap();
    assert_eq!(submitted["status"], "submitted");
    assert_eq!(submitted["timeSubmitted"], 1234);
    let closed = client.assignment_status(5, None).unwrap();
    assert_eq!(closed["status"], "closed");
    assert_eq!(closed["canSubmit"], false);
    assert!(closed["canSubmitReason"]
        .as_str()
        .unwrap()
        .contains("locked"));
    worker.join().unwrap();
}

#[test]
fn deadlines_can_include_items_already_due_in_the_window() {
    let now = unix_now();
    let (url, worker) = server(vec![
        json!({"courses":[{"id":42,"shortname":"MTH","assignments":[
                {"id":1,"cmid":10,"name":"Déjà échu","duedate":now - 3600,
                    "allowsubmissionsfromdate":now - 7200}]}]}),
        json!({"quizzes":[]}),
        json!({"events":[]}),
        json!({"events":[]}),
        json!({"courses":[{"id":42,"shortname":"MTH","assignments":[
                {"id":1,"cmid":10,"name":"Déjà échu","duedate":now - 3600,
                    "allowsubmissionsfromdate":now - 7200}]}]}),
        json!({"quizzes":[]}),
        json!({"events":[]}),
        json!({"events":[]}),
    ]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "fixture".into(),
    });
    assert!(client.deadlines(1, None, false).unwrap()["deadlines"]
        .as_array()
        .unwrap()
        .is_empty());
    let with_expired = client.deadlines(1, None, true).unwrap();
    assert_eq!(with_expired["includeExpired"], true);
    assert_eq!(with_expired["count"], 1);
    assert_eq!(with_expired["deadlines"][0]["name"], "Déjà échu");
    worker.join().unwrap();
}

#[test]
fn resources_do_not_report_an_expired_token_as_an_empty_course() {
    let (url, worker) = server(vec![
        json!({"exception":"moodle_exception","errorcode":"invalidtoken","message":"Expired"}),
    ]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "private-token".into(),
    });
    assert!(client.resources(1).unwrap_err().contains("invalidtoken"));
    assert_eq!(worker.join().unwrap().len(), 1);
}

#[test]
fn mcp_content_attaches_pdf_pages_as_images_without_inlining_them_in_text() {
    let data = json!({
        "filename": "TD5.pdf",
        "mimeType": "application/pdf",
        "size": 10,
        "text": "Exercice 1 page 452",
        "file": { "filename": "TD5.pdf", "mimeType": "application/pdf", "data": "JVBERg==" },
        "pages": [{ "mimeType": "image/jpeg", "data": "QUJDRA==" }],
        "links": {
            "download": "https://example.test/s/1/TD5.pdf",
            "text": "https://example.test/s/1/text"
        }
    });
    let content = mcp_content_for_file(data, "moodle");
    assert_eq!(content[0]["type"], "text");
    let text = content[0]["text"].as_str().unwrap();
    assert!(text.contains("Exercice 1 page 452"), "{text}");
    assert!(!text.contains("QUJDRA=="), "{text}");
    assert!(!text.contains("JVBERg=="), "{text}");
    assert!(!text.contains("pages"), "{text}");
    assert_eq!(content[1]["type"], "resource");
    assert_eq!(content[1]["resource"]["mimeType"], "application/pdf");
    assert_eq!(content[1]["resource"]["blob"], "JVBERg==");
    assert_eq!(content[2]["type"], "image");
    assert_eq!(content[2]["data"], "QUJDRA==");
    assert_eq!(content[2]["mimeType"], "image/jpeg");
    assert_eq!(content[3]["type"], "resource_link");
    assert_eq!(content[3]["uri"], "https://example.test/s/1/TD5.pdf");
    assert_eq!(content[3]["mimeType"], "application/pdf");
    assert_eq!(content[4]["type"], "resource_link");
    assert_eq!(content[4]["uri"], "https://example.test/s/1/text");
}

fn td5_contents() -> Value {
    json!([{
        "id": 80,
        "section": 5,
        "name": "Exercices TD",
        "summary": "<p>Liste des&nbsp;exercices</p>",
        "hidden": "noise",
        "modules": [
            {
                "id": 10,
                "modname": "resource",
                "name": "TD Chapitre 5",
                "url": "https://moodle.example/mod/resource/view.php?id=10",
                "contents": [{
                    "type": "file",
                    "filename": "TD_Chapitre_5.doc",
                    "fileurl": "https://moodle.example/pluginfile.php/1/mod_resource/content/0/TD_Chapitre_5.doc",
                    "filesize": 281600,
                    "mimetype": "application/msword"
                }],
                "description": "x".repeat(4000)
            },
            {
                "id": 11,
                "modname": "resource",
                "name": "TD Chapitre 6",
                "contents": [{
                    "type": "file",
                    "filename": "TD_Chapitre_6.doc",
                    "fileurl": "https://moodle.example/pluginfile.php/1/mod_resource/content/0/TD_Chapitre_6.doc"
                }]
            }
        ]
    }])
}

#[test]
fn office_delivery_paginates_searches_and_scrubs_secrets() {
    let bytes = crate::document::tests::archive(&[(
        "word/document.xml",
        &format!(
            "<document><p>{}</p><p>PRIVATE-TOKEN Needle</p></document>",
            "é".repeat(17_000)
        ),
    )]);
    let read = |query: FileQuery| {
        read_document(
            "notes.docx",
            "application/octet-stream",
            Arc::new(bytes.clone()),
            &query,
            "PRIVATE-TOKEN",
        )
        .unwrap()
    };
    let first = read(FileQuery {
        format: FileFormat::Text,
        ..Default::default()
    });
    assert_eq!(first["totalBlocks"], 3);
    assert_eq!(first["nextPageFrom"], 3);
    assert_eq!(first["blocks"].as_array().unwrap().len(), 2);
    let found = read(FileQuery {
        format: FileFormat::Text,
        find: Some("needle".into()),
        ..Default::default()
    });
    assert_eq!(found["pageFrom"], 3);
    assert!(found["blocks"][0]["text"]
        .as_str()
        .unwrap()
        .contains("[redacted] Needle"));
    assert!(!found.to_string().contains("PRIVATE-TOKEN"));
    assert_eq!(found["truncated"], false);
    let images = read(FileQuery {
        format: FileFormat::Images,
        ..Default::default()
    });
    assert!(images.get("pages").is_none());
    assert_eq!(images["totalBlocks"], 3);
}

#[test]
fn office_download_is_the_original_not_disconnected_embedded_images() {
    let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]
        .into_iter()
        .chain(std::iter::repeat_n(0x41, 3000))
        .collect::<Vec<_>>();
    let bytes = crate::document::tests::archive_bytes(&[
        (
            "word/document.xml",
            b"<document><p>Figure in the margin</p></document>".as_slice(),
        ),
        ("word/media/image1.png", png.as_slice()),
    ]);
    let data = read_document(
        "notes.docx",
        "application/octet-stream",
        Arc::new(bytes.clone()),
        &FileQuery::default(),
        "secret",
    )
    .unwrap();
    use base64::Engine;
    assert_eq!(
        base64::engine::general_purpose::STANDARD
            .decode(data["file"]["data"].as_str().unwrap())
            .unwrap(),
        bytes
    );
    assert!(data.get("pages").is_none());
    assert!(data.get("blocks").is_none());
}

#[test]
fn recent_grades_sort_dated_assessments_and_report_partial_failures() {
    let (url, worker) = server(vec![
        json!({"userid": 42}),
        json!([]),
        json!({"userid": 42}),
        json!({"usergrades": [{"gradeitems": [
            {"itemname": "Older", "itemtype": "mod", "graderaw": 10, "gradedategraded": 100},
            {"itemname": "Latest", "itemtype": "mod", "graderaw": 0, "gradedategraded": 200},
            {"itemname": "Undated", "itemtype": "mod", "graderaw": 12},
            {"itemname": "Ungraded", "itemtype": "mod", "graderaw": null},
            {"itemname": "Hidden", "itemtype": "mod", "gradeishidden": true, "graderaw": 15, "gradedategraded": 300},
            {"itemname": "Total", "itemtype": "course", "graderaw": 12, "gradedategraded": 500}
        ]}]}),
        json!({"exception": "moodle_exception", "errorcode": "accessdenied", "message": "Denied"}),
    ]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "private-token".into(),
    });
    let result = client.recent_grades(Some(vec![1, 2]), 1).unwrap();
    assert_eq!(result["count"], 1);
    assert_eq!(result["total"], 2);
    assert_eq!(result["grades"][0]["name"], "Latest");
    assert_eq!(result["grades"][0]["raw"], 0);
    assert_eq!(result["undatedGradesOmitted"], 1);
    assert_eq!(result["partial"], true);
    assert_eq!(result["errors"][0]["courseid"], 2);
    worker.join().unwrap();
}

#[test]
fn course_updates_use_standard_moodle_api_and_resolve_names() {
    let (url, worker) = server(vec![
        json!({"instances": [
                {"id": 10, "contextlevel": "module", "updates": [{"name": "files", "timeupdated": 200}]},
                {"id": 11, "contextlevel": "module", "updates": []}
            ], "warnings": []}),
        td5_contents(),
    ]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "private-token".into(),
    });
    let result = client.course_updates(5476, 100).unwrap();
    assert_eq!(result["count"], 1);
    assert_eq!(result["updates"][0]["name"], "TD Chapitre 5");
    assert_eq!(result["updates"][0]["updates"][0]["timeupdated"], 200);
    let requests = worker.join().unwrap();
    assert!(requests[0].contains("wsfunction=core_course_get_updates_since"));
    assert!(requests[0].contains("since=100"));
    assert!(client.course_updates(1, -1).is_err());
}

#[test]
fn course_content_is_compact_and_query_keeps_td5() {
    let payload = td5_contents();
    let no_groups = json!({"groups":[]});
    let (url, worker) = server(vec![
        payload.clone(),
        no_groups.clone(),
        no_groups.clone(),
        payload,
        no_groups.clone(),
        no_groups,
    ]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "token".into(),
    });
    let all = client.course_content(5476, None, false, 0, None).unwrap();
    assert_eq!(all["courseid"], 5476);
    assert_eq!(all["count"], 1);
    assert_eq!(all["sections"][0]["name"], "Exercices TD");
    assert_eq!(all["sections"][0]["summary"], "Liste des exercices");
    assert_eq!(all["sections"][0]["modules"].as_array().unwrap().len(), 2);
    assert!(all["sections"][0]["modules"][0]["files"][0]["fileurl"]
        .as_str()
        .unwrap()
        .contains("TD_Chapitre_5.doc"));
    let dumped = all.to_string();
    assert_eq!(all["coverage"]["mode"], "overview");
    assert_eq!(
        all["sections"][0]["modules"][0]["descriptionTruncated"],
        true
    );
    assert!(!dumped.contains(&"x".repeat(501)));
    let filtered = client
        .course_content(5476, Some("TD5"), false, 0, None)
        .unwrap();
    assert_eq!(
        filtered["sections"][0]["modules"].as_array().unwrap().len(),
        1
    );
    assert_eq!(
        filtered["sections"][0]["modules"][0]["name"],
        "TD Chapitre 5"
    );
    worker.join().unwrap();
}

#[test]
fn search_resolves_phs0102_td5_to_the_chapter_file() {
    let now = unix_now();
    let (url, worker) = server(vec![
        json!({"userid": 7, "functions": []}),
        json!([{
            "id": 5476,
            "shortname": "PHS0102 (20263)",
            "fullname": "PHS0102 (A2026) - Électricité et magnétisme",
            "visible": 1,
            "startdate": now - 10,
            "enddate": now + 86_400,
            "lastaccess": now,
            "isfavourite": true
        }]),
        td5_contents(),
    ]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "token".into(),
    });
    let found = client.search("PHS0102 TD5", 0, None).unwrap();
    assert_eq!(found["total"], 1);
    assert_eq!(found["results"][0]["title"], "TD Chapitre 5");
    assert_eq!(found["results"][0]["courseid"], 5476);
    assert!(found["results"][0]["fileurl"]
        .as_str()
        .unwrap()
        .contains("TD_Chapitre_5.doc"));
    worker.join().unwrap();
}

#[test]
fn grades_for_course_flatten_moodle_usergrades() {
    let (url, worker) = server(vec![
        json!({"userid": 42, "functions": []}),
        json!({
            "usergrades": [{
                "courseid": 15,
                "gradeitems": [
                    {
                        "itemname": "Quiz 1",
                        "itemtype": "mod",
                        "itemmodule": "quiz",
                        "gradeformatted": "12,00",
                        "graderaw": 12.0,
                        "grademax": 20.0,
                        "percentageformatted": "60 %",
                        "gradedategraded": 1_700_000_000
                    },
                    {
                        "itemname": null,
                        "itemtype": "category",
                        "gradeformatted": "-"
                    },
                    {
                        "itemname": "",
                        "itemtype": "course",
                        "gradeformatted": "12,00",
                        "graderaw": 12.0,
                        "grademax": 20.0
                    }
                ]
            }]
        }),
        json!({"userid": 42, "functions": []}),
        json!({"tables": []}),
    ]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "token".into(),
    });
    let grades = client.grades_for_course(15).unwrap();
    assert_eq!(grades["courseid"], 15);
    assert_eq!(grades["count"], 2);
    assert_eq!(grades["grades"][0]["name"], "Quiz 1");
    assert_eq!(grades["grades"][1]["name"], "Course total");
    assert!(grades.get("usergrades").is_none());
    assert_eq!(grades["weightsAvailable"], false);
    assert_eq!(grades["weightsSource"], "unavailable");
    assert_eq!(grades["weightedTotal"]["grade"], "12,00");
    assert!(grades["note"].as_str().unwrap().contains("did not report"));
    worker.join().unwrap();
}

#[test]
fn grades_report_item_weights_and_moodle_course_total_when_available() {
    let (url, worker) = server(vec![
        json!({"userid": 42, "functions": []}),
        json!({"usergrades": [{"courseid": 15, "gradeitems": [
            {"itemname": "TP", "itemtype": "mod", "graderaw": 16.0, "grademax": 20.0,
                "gradeformatted": "16,00", "weightraw": 40.0, "weightformatted": "40 %"},
            {"itemname": "", "itemtype": "course", "graderaw": 14.0, "grademax": 20.0,
                "gradeformatted": "14,00", "percentageformatted": "70 %"}
        ]}]}),
    ]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "token".into(),
    });
    let grades = client.grades_for_course(15).unwrap();
    assert_eq!(grades["weightsAvailable"], true);
    assert_eq!(grades["grades"][0]["weight"], 40.0);
    assert_eq!(grades["grades"][0]["weightFormatted"], "40 %");
    assert_eq!(grades["weightedTotal"]["percentage"], "70 %");
    assert!(grades["note"]
        .as_str()
        .unwrap()
        .contains("not a local recalculation"));
    worker.join().unwrap();
}

#[test]
fn grades_overview_keeps_current_courses_with_a_grade() {
    let now = unix_now();
    let (url, worker) = server(vec![
        json!({"userid": 42, "functions": []}),
        json!({"grades": [
            {"courseid": 1, "grade": "A", "rawgrade": "90"},
            {"courseid": 2, "grade": "-", "rawgrade": null},
            {"courseid": 9, "grade": "F", "rawgrade": "0"}
        ]}),
        json!({"userid": 42, "functions": []}),
        json!([{
            "id": 1,
            "shortname": "PHS0102",
            "fullname": "Physique",
            "visible": 1,
            "startdate": now - 10,
            "enddate": now + 86_400,
            "lastaccess": now,
            "isfavourite": true
        }]),
    ]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "token".into(),
    });
    let grades = client.grades_overview().unwrap();
    assert_eq!(grades["count"], 1);
    assert_eq!(grades["grades"][0]["courseid"], 1);
    assert_eq!(grades["grades"][0]["grade"], "A");
    worker.join().unwrap();
}

#[test]
fn deadlines_skip_calendar_duplicates_and_outages() {
    let now = unix_now();
    let due = now + 86_400;
    let (url, worker) = server(vec![
        json!({"courses": [{
            "id": 1,
            "shortname": "PHS",
            "assignments": [{
                "id": 99,
                "name": "Devoir",
                "duedate": due,
                "cmid": 50
            }]
        }]}),
        json!({"quizzes": []}),
        json!({"events": [
            {
                "id": 1,
                "name": "Devoir doit être rendu",
                "modulename": "assign",
                "instance": 99,
                "eventtype": "due",
                "timesort": due
            },
            {
                "id": 2,
                "name": "Maintenance",
                "modulename": "",
                "eventtype": "auth_outage",
                "timesort": due
            }
        ]}),
        json!({"events": []}),
    ]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "token".into(),
    });
    let deadlines = client.deadlines(7, None, false).unwrap();
    assert_eq!(deadlines["count"], 1);
    assert_eq!(deadlines["deadlines"][0]["kind"], "assignment");
    assert_eq!(deadlines["deadlines"][0]["id"], 99);
    worker.join().unwrap();
}

#[test]
fn deadlines_restrict_every_source_to_requested_courses_and_surface_warnings() {
    let due = unix_now() + 3600;
    for filtered in [false, true] {
        let (url, worker) = server(vec![
            json!({"courses":[{"assignments":[{"id":1,"duedate":due}]}],
                "warnings":[{"item":"module","message":"No access rights in module context"}]}),
            json!({"quizzes":[{"id":2,"course":8,"timeclose":due}]}),
            json!({"events":[{"id":3,"eventtype":"site","timesort":due},
                {"id":4,"course":{"id":7},"timesort":due}]}),
            json!({"events":[{"id":5,"courseid":7,"timesort":due},{"id":6,"timesort":due}]}),
        ]);
        let client = MoodleClient::new(&MoodleConfig {
            base_url: url,
            token: "fixture".into(),
        });
        let result = client
            .deadlines(7, filtered.then_some(vec![7]), false)
            .unwrap();
        assert_eq!(result["partial"], true);
        assert_eq!(result["warnings"][0]["count"], 1);
        assert_eq!(result["count"], if filtered { 2 } else { 6 });
        if filtered {
            assert!(result["deadlines"]
                .as_array()
                .unwrap()
                .iter()
                .all(|d| d["courseid"] == 7));
        }
        worker.join().unwrap();
    }
}

#[test]
fn deadlines_keep_available_sources_and_report_failures() {
    let (url, worker) = server(vec![
        json!({"errorcode":"denied", "message":"No assignments"}),
        json!({"quizzes":[{"id":1,"name":"Quiz","timeclose":unix_now()+3600}]}),
        json!({"unexpected":[]}),
        json!({"errorcode":"unavailable", "message":"No actions"}),
    ]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "fixture".into(),
    });
    let result = client.deadlines(7, None, false).unwrap();
    assert_eq!(result["partial"], true);
    assert_eq!(result["count"], 1);
    assert_eq!(result["deadlines"][0]["kind"], "quiz");
    assert_eq!(result["errors"].as_array().unwrap().len(), 3);
    assert_eq!(result["actionEventsNextAfterEventId"], 0);
    worker.join().unwrap();
}

#[test]
fn deadlines_page_action_events_and_report_a_remaining_cursor() {
    for capped in [false, true] {
        let due = unix_now() + 3600;
        let mut responses = vec![
            json!({"courses":[]}),
            json!({"quizzes":[]}),
            json!({"events":[]}),
        ];
        let pages = if capped { 10 } else { 1 };
        for page in 0..pages {
            responses.push(json!({"events":(1..=50).map(|id| json!({"id":page*50+id,"name":"Event","timesort":due})).collect::<Vec<_>>() }));
        }
        if !capped {
            responses.push(json!({"events":[{"id":51,"name":"Last","timesort":due}]}));
        }
        let (url, worker) = server(responses);
        let client = MoodleClient::new(&MoodleConfig {
            base_url: url,
            token: "fixture".into(),
        });
        let result = client.deadlines(7, None, false).unwrap();
        assert_eq!(result["partial"], capped);
        assert_eq!(result["count"], if capped { 500 } else { 51 });
        assert_eq!(
            result["actionEventsNextAfterEventId"],
            if capped { json!(500) } else { Value::Null }
        );
        let requests = worker.join().unwrap();
        assert!(requests[4].contains("aftereventid=50"), "{:?}", requests[4]);
    }
}

#[test]
fn deadlines_do_not_report_an_outage_as_an_empty_schedule() {
    let (url, worker) = server(vec![json!({"errorcode":"offline"}); 4]);
    let client = MoodleClient::new(&MoodleConfig {
        base_url: url,
        token: "fixture".into(),
    });
    assert!(client
        .deadlines(7, None, false)
        .unwrap_err()
        .contains("All deadline sources failed"));
    worker.join().unwrap();
}

#[test]
fn td5_token_split_matches_chapitre_five() {
    assert_eq!(normalize_tokens("TD5"), vec!["td", "5"]);
    assert_eq!(
        normalize_tokens("TD Chapitre 5"),
        vec!["td", "chapitre", "5"]
    );
    assert!(haystack_matches(
        "TD Chapitre 5",
        &[json!({"filename": "TD_Chapitre_5.doc"})],
        &["td".into(), "5".into()]
    ));
    assert!(!haystack_matches(
        "TD Chapitre 6",
        &[],
        &["td".into(), "5".into()]
    ));
    assert!(!haystack_matches(
        "TD Chapitre 6 (Le chap. 6 est enseignée avant le chap. 5)",
        &[],
        &["td".into(), "5".into()]
    ));
}
