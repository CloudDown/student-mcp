use super::*;
use crate::mcp::dispatch_tool;

const BASE: &str = "https://school.example/moodle";
const SECRET: &str = "private-fixture-token";

#[test]
fn moodle_browser_reference_is_private_scoped_and_invalidated_on_replacement() {
    crate::config::tests::with_temp_config(|| {
        let mut view = settings().for_account("moodle", "moodle");
        let token = format!("browser-profile:{}", "a".repeat(32));
        view.set_moodle_profile(Some(token.clone()));
        view.save_service("moodle").unwrap();
        let saved = Settings::load();
        assert_eq!(saved.moodle_profile(), Some(token.as_str()));
        assert!(!format!("{saved:?}").contains(&token));
        assert!(!dispatch_tool(&saved, "student_status", &json!({}))
            .to_string()
            .contains(&token));
        assert!(saved
            .for_account("moodle", "second")
            .moodle_profile()
            .is_none());
        view.moodle.as_mut().unwrap().token = Some("replaced".into());
        view.save_service("moodle").unwrap();
        assert!(Settings::load().moodle_profile().is_none());
    });
}
fn settings() -> Settings {
    serde_json::from_value(json!({"moodle":{"url":BASE,"token":SECRET}})).unwrap()
}
fn source_args() -> Value {
    json!({"fileurl":format!("{BASE}/pluginfile.php/4/resource/v2.pdf?token={SECRET}")})
}
fn snapshot(time: u32) -> Value {
    json!([{"name":"Séance 3","modules":[{"name":"Notes","contents":[{
        "filename":"v2.pdf","fileurl":source_args()["fileurl"],"timemodified":time
    }]}]}])
}
fn studied(memory: &Memory) -> Source {
    memory.snapshot(BASE, SECRET, 7, &snapshot(1)).unwrap();
    let mut source = memory
        .source(Service::Moodle, BASE, SECRET, &source_args())
        .unwrap();
    source.bind(&[1; 32], "v2.pdf").unwrap();
    source
        .study(
            3,
            Some(&[
                "Toujours justifier la symétrie.".into(),
                format!("Théorème de Gauss {SECRET}"),
                "".into(),
            ]),
            1,
            1,
            SECRET,
        )
        .unwrap();
    source
}

#[test]
fn misleading_filename_retrieved_by_content_and_evidence_is_page_bound() {
    crate::config::tests::with_temp_config(|| {
        let settings = settings();
        let memory = Memory::scoped(&settings, Service::Moodle).unwrap();
        let source = studied(&memory);
        let call = |name, args| dispatch_tool(&settings, name, &args);
        let hit = call(
            "student_knowledge",
            json!({"service":"moodle","course_id":"7","query":"theoreme gauss"}),
        );
        let row = &hit["structuredContent"]["results"][0];
        assert_eq!(row["filename"], "v2.pdf", "{hit}");
        assert_eq!(row["page"], 2);
        assert_eq!(row["pageDelivered"], false);
        assert!(!hit.to_string().contains(SECRET));
        assert!(!String::from_utf8_lossy(&fs::read(&memory.0).unwrap()).contains(SECRET));
        let mut note = json!({"service":"moodle","action":"save","source_id":source.revision,"page":2,
            "kind":"method","topic":"Flux","note":"Justifier les symétries en premier.","evidence":"observed","related":["Gauss"]});
        assert_eq!(call("student_learn", note.clone())["isError"], true);
        note["page"] = json!(1);
        note["evidence"] = json!("explicit");
        note["quote"] = json!("Always draw a sphere.");
        assert_eq!(call("student_learn", note.clone())["isError"], true);
        note["quote"] = json!("Toujours justifier la symétrie.");
        assert_eq!(
            call("student_learn", note.clone())["structuredContent"]["quoteMatched"],
            true
        );
        note["note"] = json!("Commencer par justifier la symétrie.");
        assert_eq!(call("student_learn", note.clone())["isError"], false);
        let map = call(
            "student_map",
            json!({"service":"moodle","view":"skills","course_id":"7"}),
        );
        let skills = map["structuredContent"]["results"].as_array().unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0]["note"], note["note"]);
        assert_eq!(
            memory.search("flux gauss", None, 0).unwrap()["results"][0]["topic"],
            "Flux"
        );
        assert_eq!(
            memory.search("flux", Some("8"), 0).unwrap()["results"],
            json!([])
        );
        memory.snapshot(BASE, SECRET, 7, &snapshot(2)).unwrap();
        assert!(source.study(3, None, 2, 2, SECRET).is_err());
        assert_eq!(call("student_learn", note)["isError"], true);
        assert_eq!(
            memory.search("gauss", None, 0).unwrap()["results"],
            json!([])
        );
        memory.snapshot(BASE, SECRET, 7, &json!([])).unwrap();
        assert_eq!(
            call(
                "student_map",
                json!({"service":"moodle","view":"documents"})
            )["structuredContent"]["results"],
            json!([])
        );
    });
}

#[test]
fn memory_never_crosses_account_credentials_or_versions_and_can_be_erased() {
    crate::config::tests::with_temp_config(|| {
        let mut settings = settings();
        let memory = Memory::scoped(&settings, Service::Moodle).unwrap();
        let source = studied(&memory);
        for (id, token) in [("moodle", "different"), ("second", SECRET)] {
            let other = Memory::new(Service::Moodle, id, BASE, token).unwrap();
            assert_eq!(
                other.search("gauss", None, 0).unwrap()["results"],
                json!([])
            );
        }
        let mut second = memory
            .source(Service::Moodle, BASE, SECRET, &source_args())
            .unwrap();
        second.bind(&[2; 32], "v2.pdf").unwrap();
        assert_ne!(source.revision, second.revision);
        assert!(source.study(3, None, 1, 1, SECRET).is_err());
        let save = json!({"service":"moodle","source_id":second.revision,"page":1,"action":"save",
            "topic":"Flux","kind":"diagram","note":"Surface en bleu","evidence":"observed"});
        assert_eq!(
            dispatch_tool(&settings, "student_learn", &save)["isError"],
            true
        );
        second.study(1, None, 1, 1, SECRET).unwrap();
        assert_eq!(
            dispatch_tool(&settings, "student_learn", &save)["isError"],
            false
        );
        assert_eq!(
            memory.search("bleu", None, 0).unwrap()["results"][0]["kind"],
            "diagram"
        );
        let clear = json!({"service":"moodle","action":"clear","confirm":true});
        settings.disabled_accounts.push("moodle/moodle".into());
        for name in ["student_map", "student_knowledge", "student_learn"] {
            assert_eq!(dispatch_tool(&settings, name, &clear)["isError"], true);
        }
        settings.disabled_accounts.clear();
        assert_eq!(
            dispatch_tool(&settings, "student_learn", &clear)["isError"],
            false
        );
        assert!(second.study(1, None, 1, 1, SECRET).is_err());
        assert_eq!(
            memory.search("bleu", None, 0).unwrap()["results"],
            json!([])
        );
    })
}

#[test]
fn canvas_sources_keep_their_course_and_reuse_legacy_entries() {
    crate::config::tests::with_temp_config(|| {
        let memory = Memory::new(
            Service::Canvas,
            "canvas",
            "https://school.example/canvas",
            SECRET,
        )
        .unwrap();
        let args = json!({"fileid":"42","courseid":"10"});
        let mut source = memory.source(Service::Canvas, BASE, SECRET, &args).unwrap();
        source.bind(&[7; 32], "notes.pdf").unwrap();
        let studied = source
            .study(1, Some(&["Méthode du cours".into()]), 1, 1, SECRET)
            .unwrap();
        assert_eq!(studied["courseId"], "10");
        let hit = memory.search("methode cours", Some("10"), 0).unwrap();
        assert_eq!(hit["results"][0]["courseId"], "10");
        assert_eq!(
            memory.search("methode cours", Some("20"), 0).unwrap()["results"],
            json!([])
        );
        let other_args = json!({"fileid":"42","courseid":"20"});
        let other = memory
            .source(Service::Canvas, BASE, SECRET, &other_args)
            .unwrap();
        assert_ne!(source.revision, other.revision);
        memory
            .open()
            .unwrap()
            .execute(
                "INSERT INTO docs(selector,course,filename,id) VALUES (?1,'','legacy.pdf','legacy')",
                [r#"{"file_id":"43"}"#],
            )
            .unwrap();
        let legacy_args = json!({"fileid":"43","courseid":"30"});
        let mut legacy = memory
            .source(Service::Canvas, BASE, SECRET, &legacy_args)
            .unwrap();
        assert_eq!(legacy.revision, "legacy");
        legacy.bind(&[9; 32], "legacy.pdf").unwrap();
        let db = memory.open().unwrap();
        let (selector, course): (String, String) = db
            .query_row(
                "SELECT selector,course FROM docs WHERE id='legacy'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(selector, r#"{"file_id":"43"}"#);
        assert_eq!(course, "30");
    });
}
