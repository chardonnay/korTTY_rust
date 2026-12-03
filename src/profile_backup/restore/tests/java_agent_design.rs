use super::*;
use crate::connection_store::Store;
use serde_json::{Value, json};
use zip::{AesMode, ZipWriter, write::SimpleFileOptions};

const SETTINGS: &[u8] = br#"<globalSettings>
    <aiAgentDesignDefaultId>custom-1</aiAgentDesignDefaultId>
    <aiAgentDesignCombinations>
        <combination id="custom-1" name="Conversation and orbit" history="d13"
            status="d15" approval="d14" arrangement="d19"/>
        <combination id="custom-later" name="Newer modules" history="unknown-history"
            status="d13" approval="history" arrangement="d20"/>
    </aiAgentDesignCombinations>
</globalSettings>"#;

const CONNECTIONS_XML: &[u8] = br#"<connections>
    <connection><name>Conversation</name><host>conversation.example</host>
        <aiAgentDesignId>custom-1</aiAgentDesignId></connection>
    <connection><name>Legacy</name><host>legacy.example</host>
        <aiAgentDesignId>classic</aiAgentDesignId></connection>
    <connection><name>Unresolved</name><host>other.example</host>
        <aiAgentDesignId>custom-2</aiAgentDesignId></connection>
    <connection><name>Shell</name><protocol>LOCAL_SHELL</protocol>
        <aiAgentDesignId>custom-later</aiAgentDesignId></connection>
</connections>"#;

fn restore(root: &Path, archive: &Path, password: &Secret) {
    let preview = super::super::super::inspect_java_password(archive, password).unwrap();
    let (_, entries, _) = preview.java_review().unwrap();
    assert!(
        entries
            .iter()
            .any(|entry| entry == "Agent Design combinations and default selection (3)")
    );
    super::super::super::queue_restore_at(root, preview, RestoreMode::JavaAdditive).unwrap();
    drop(ProfileLease::acquire(root, || false).unwrap());
}

#[test]
fn java_agent_design_restore_resolves_roles_collisions_defaults_and_replay() {
    let source = Scratch::new();
    let archive_path = source.0.join("agent-design.zip");
    let password = Secret::new("isolated agent design test archive".into());
    let mut archive = ZipWriter::new(File::create(&archive_path).unwrap());
    let options = SimpleFileOptions::default()
        .with_aes_encryption_bytes(AesMode::Aes256, password.as_str().as_bytes());
    for (name, bytes) in [
        ("global-settings.xml", SETTINGS),
        ("connections.xml", CONNECTIONS_XML),
    ] {
        archive.start_file(name, options).unwrap();
        archive.write_all(bytes).unwrap();
    }
    archive.finish().unwrap();

    for populated in [false, true] {
        let destination = Scratch::new();
        let settings_path = destination.0.join(data::WINDOW_SETTINGS);
        if populated {
            fs::write(&settings_path, json!({
                "ai_agent_designs": {"last_id": 1, "default_id": "custom-1", "designs": [
                    {"id": "custom-1", "name": "Conversation and orbit", "layout": {"history": "transcript"}}
                ]},
                "unrelated_setting": true
            }).to_string()).unwrap();
        }

        restore(&destination.0, &archive_path, &password);
        let mut settings: Value =
            serde_json::from_slice(&fs::read(&settings_path).unwrap()).unwrap();
        let primary = if populated { "custom-2" } else { "custom-1" };
        let fallback = if populated { "custom-3" } else { "custom-2" };
        assert_eq!(settings["ai_agent_designs"]["default_id"], "custom-1");
        let designs = settings["ai_agent_designs"]["designs"]
            .as_array_mut()
            .unwrap();
        assert_eq!(designs.len(), 2 + usize::from(populated));
        if populated {
            assert_eq!(
                designs[0]["layout"],
                json!({"history":"transcript", "status":"d08", "approval":"below_activity", "arrangement":"normal"})
            );
        }
        let imported = &mut designs[usize::from(populated)];
        assert_eq!(imported["id"], primary);
        assert_eq!(
            imported["name"],
            if populated {
                "Conversation and orbit 2"
            } else {
                "Conversation and orbit"
            }
        );
        assert_eq!(
            imported["layout"],
            json!({"history":"d13", "status":"d15", "approval":"d14", "arrangement":"d19"})
        );
        imported["name"] = json!("Edited on this device");
        imported["layout"]["status"] = json!("d10");
        assert_eq!(
            designs.last().unwrap()["layout"],
            json!({"history":"d03", "status":"d08", "approval":"below_activity", "arrangement":"d20"})
        );

        let connection_path = destination.0.join(CONNECTIONS);
        let catalogue = Store::open(connection_path.clone()).unwrap();
        for (host, expected) in [
            ("conversation.example", Some(primary)),
            ("legacy.example", Some("classic")),
            ("other.example", None),
        ] {
            let connection = catalogue
                .connections()
                .iter()
                .find(|entry| entry.login.endpoint.host == host)
                .unwrap();
            assert_eq!(
                connection.terminal.ai_agent_design.as_deref(),
                expected,
                "{host}"
            );
        }
        assert_eq!(
            catalogue.local_profiles()[0]
                .terminal
                .ai_agent_design
                .as_deref(),
            Some(fallback)
        );

        let edited = serde_json::to_vec(&settings).unwrap();
        fs::write(&settings_path, &edited).unwrap();
        let connections = fs::read(&connection_path).unwrap();
        restore(&destination.0, &archive_path, &password);
        assert_eq!(fs::read(&settings_path).unwrap(), edited);
        assert_eq!(fs::read(&connection_path).unwrap(), connections);
    }
}

#[test]
#[ignore = "requires the owned encrypted archive from the tagged Java Agent Design fixture"]
fn java_agent_design_restore_from_tagged_archive() {
    let archive = PathBuf::from(std::env::var_os("KORTTY_TAGGED_AGENT_DESIGN_BACKUP").unwrap());
    assert_eq!(archive.parent(), Some(std::env::temp_dir().as_path()));
    let destination = Scratch::new();
    let password = Secret::new("isolated agent design fixture archive".into());
    restore(&destination.0, &archive, &password);
    let settings = fs::read(destination.0.join(data::WINDOW_SETTINGS)).unwrap();
    let settings: Value = serde_json::from_slice(&settings).unwrap();
    assert_eq!(settings["ai_agent_designs"]["default_id"], "custom-1");
    assert_eq!(
        settings["ai_agent_designs"]["designs"][0]["layout"]["history"],
        "d13"
    );
    assert_eq!(
        settings["ai_agent_designs"]["designs"][1]["layout"]["status"],
        "d08"
    );
}
