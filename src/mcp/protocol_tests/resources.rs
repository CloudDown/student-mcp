use super::*;

#[test]
fn resource_limits_need_a_proposal_and_a_single_use_confirmation() {
    use crate::config::tests::with_temp_config;
    use crate::config::{config_path, Settings};
    with_temp_config(|| {
        let original = json!({
            "moodle": {"url": "https://fixture.example", "token": "keep-moodle-secret"},
            "resources": {"max_document_mib": 32}
        });
        std::fs::write(config_path(), original.to_string()).unwrap();
        let settings = Settings::load();
        let tool = tool_definitions(&settings)
            .into_iter()
            .find(|tool| tool["name"] == "student_resources")
            .unwrap();
        assert_eq!(tool["annotations"]["readOnlyHint"], false);
        assert!(tool["inputSchema"]["properties"]
            .get("account_id")
            .is_none());
        assert!(tool["description"]
            .as_str()
            .unwrap()
            .contains("explicit approval"));
        assert!(connector_instructions(&settings).contains("student_resources"));

        let current = dispatch_tool(&settings, "student_resources", &json!({"action": "get"}));
        assert_eq!(current["isError"], false);
        assert_eq!(current["structuredContent"]["mode"], "custom");
        assert_eq!(
            current["structuredContent"]["effective"]["max_document_mib"],
            32
        );
        assert_eq!(
            current["structuredContent"]["effective"]["cache_mib"],
            current["structuredContent"]["automatic"]["cache_mib"]
        );
        assert!(!current.to_string().contains("keep-moodle-secret"));

        let before = std::fs::read_to_string(config_path()).unwrap();
        let proposed = dispatch_tool(
            &settings,
            "student_resources",
            &json!({
                "action": "propose",
                "max_document_mib": 75,
                "cache_mib": 64,
                "max_heavy_reads": 2
            }),
        );
        assert_eq!(proposed["isError"], false, "{proposed}");
        assert_eq!(
            proposed["structuredContent"]["status"],
            "confirmation_required"
        );
        assert_eq!(
            proposed["structuredContent"]["proposed"],
            json!({"max_document_mib": 75, "cache_mib": 64, "max_heavy_reads": 2})
        );
        let id = proposed["structuredContent"]["confirmation_id"]
            .as_str()
            .unwrap()
            .to_string();
        // Proposing never writes the configuration.
        assert_eq!(std::fs::read_to_string(config_path()).unwrap(), before);
        assert_eq!(Settings::load().resources.max_document_mib, Some(32));

        // An unrelated proposal cannot be confirmed with missing or wrong IDs.
        for args in [
            json!({"action": "confirm"}),
            json!({"action": "confirm", "confirmation_id": "not-a-real-id"}),
        ] {
            let refused = dispatch_tool(&settings, "student_resources", &args);
            assert_eq!(refused["isError"], true);
            assert_eq!(Settings::load().resources.max_document_mib, Some(32));
        }

        let confirmed = dispatch_tool(
            &settings,
            "student_resources",
            &json!({"action": "confirm", "confirmation_id": id}),
        );
        assert_eq!(confirmed["isError"], false, "{confirmed}");
        assert_eq!(confirmed["structuredContent"]["status"], "applied");
        assert_eq!(
            confirmed["structuredContent"]["effective"],
            json!({"max_document_mib": 75, "cache_mib": 64, "max_heavy_reads": 2})
        );
        let on_disk = Settings::load();
        assert_eq!(
            on_disk.resources,
            crate::config::ResourcePreferences {
                max_document_mib: Some(75),
                cache_mib: Some(64),
                max_heavy_reads: Some(2)
            }
        );
        assert_eq!(on_disk.moodle().unwrap().token, "keep-moodle-secret");

        // A confirmation ID is single-use.
        let replay = dispatch_tool(
            &settings,
            "student_resources",
            &json!({"action": "confirm", "confirmation_id": id}),
        );
        assert_eq!(replay["isError"], true);
        assert_eq!(Settings::load().resources.max_document_mib, Some(75));

        // Bounds and conflicting arguments are refused without touching disk.
        for args in [
            json!({"action": "propose", "max_document_mib": 101}),
            json!({"action": "propose", "cache_mib": 8}),
            json!({"action": "propose", "max_heavy_reads": 5}),
            json!({"action": "propose", "automatic": true, "cache_mib": 32}),
            json!({"action": "propose"}),
            json!({"action": "unknown"}),
        ] {
            let refused = dispatch_tool(&settings, "student_resources", &args);
            assert_eq!(refused["isError"], true, "{args}");
        }
        assert_eq!(Settings::load().resources.max_document_mib, Some(75));

        // Reverting all overrides also needs confirmation, then removes the block.
        let reset = dispatch_tool(
            &Settings::load(),
            "student_resources",
            &json!({"action": "propose", "automatic": true}),
        );
        assert_eq!(reset["isError"], false, "{reset}");
        let reset_id = reset["structuredContent"]["confirmation_id"]
            .as_str()
            .unwrap();
        let restored = dispatch_tool(
            &Settings::load(),
            "student_resources",
            &json!({"action": "confirm", "confirmation_id": reset_id}),
        );
        assert_eq!(restored["isError"], false, "{restored}");
        assert_eq!(restored["structuredContent"]["mode"], "auto");
        assert!(Settings::load().resources.is_default());
        let saved: Value =
            serde_json::from_str(&std::fs::read_to_string(config_path()).unwrap()).unwrap();
        assert!(saved.get("resources").is_none());
        assert_eq!(saved["moodle"]["token"], "keep-moodle-secret");
    });
}

#[test]
fn stale_or_cancelled_resource_proposals_cannot_change_newer_limits() {
    use crate::config::tests::with_temp_config;
    use crate::config::{config_path, Settings};
    with_temp_config(|| {
        std::fs::write(config_path(), "{}").unwrap();
        let first = dispatch_tool(
            &Settings::load(),
            "student_resources",
            &json!({"action": "propose", "max_document_mib": 40}),
        );
        let first_id = first["structuredContent"]["confirmation_id"]
            .as_str()
            .unwrap()
            .to_string();
        let second = dispatch_tool(
            &Settings::load(),
            "student_resources",
            &json!({"action": "propose", "max_document_mib": 41}),
        );
        let second_id = second["structuredContent"]["confirmation_id"]
            .as_str()
            .unwrap()
            .to_string();
        let applied = dispatch_tool(
            &Settings::load(),
            "student_resources",
            &json!({"action": "confirm", "confirmation_id": second_id}),
        );
        assert_eq!(applied["isError"], false, "{applied}");
        assert_eq!(Settings::load().resources.max_document_mib, Some(41));
        let stale = dispatch_tool(
            &Settings::load(),
            "student_resources",
            &json!({"action": "confirm", "confirmation_id": first_id}),
        );
        assert_eq!(stale["isError"], true);
        assert!(stale["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Nothing changed"));
        assert_eq!(Settings::load().resources.max_document_mib, Some(41));

        let pending = dispatch_tool(
            &Settings::load(),
            "student_resources",
            &json!({"action": "propose", "max_document_mib": 42}),
        );
        let pending_id = pending["structuredContent"]["confirmation_id"]
            .as_str()
            .unwrap()
            .to_string();
        let cancelled = dispatch_tool(
            &Settings::load(),
            "student_resources",
            &json!({"action": "cancel", "confirmation_id": pending_id}),
        );
        assert_eq!(cancelled["structuredContent"]["status"], "cancelled");
        let after_cancel = dispatch_tool(
            &Settings::load(),
            "student_resources",
            &json!({"action": "confirm", "confirmation_id": pending_id}),
        );
        assert_eq!(after_cancel["isError"], true);
        assert_eq!(Settings::load().resources.max_document_mib, Some(41));
    });
}
