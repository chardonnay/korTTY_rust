//! Scheduled shared routes retain local authentication and exact review authority.

use super::*;
use crate::connection_store::teamwork::{Catalog, DefaultAuth, Settings, Source, SourceKind};
use crate::scheduler_window::{ConnectionGroup, SharedAuth, SharedTargets, TargetGroups};
use crate::ssh_key_catalog::{Catalog as KeyCatalog, Edit, KeyDraft, KeyInput};

mod jump;
mod swarm_jump;

pub(super) const AGENT_TEST: &str = "workspace::scheduler_access::firing::tests::openssh::teamwork::openssh_teamwork_agent_runs_only_reviewed_commands";
pub(super) const SWARM_JUMP_TEST: &str = "workspace::scheduler_access::firing::tests::openssh::teamwork::swarm_jump::openssh_teamwork_swarm_preserves_rounds_and_journals_through_a_jump_host";
pub(super) const SWARM_TEST: &str = "workspace::scheduler_access::firing::tests::openssh::teamwork::openssh_teamwork_swarm_keeps_target_and_round_approvals_separate";

#[test]
#[ignore = "requires OpenSSH sshd and ssh-keygen and a local account"]
fn openssh_teamwork_agent_runs_only_reviewed_commands() {
    run_reviewed_firing(AGENT_TEST, RunTrigger::Manual);
}

#[test]
#[ignore = "requires OpenSSH sshd and ssh-keygen and a local account"]
fn openssh_teamwork_swarm_keeps_target_and_round_approvals_separate() {
    run_iterative_swarm(SWARM_TEST, SwarmJournalScenario::WithInput);
}

pub(super) fn share_target(root: &Path, local: &ConnectionRef) -> ConnectionRef {
    let store = ConnectionStore::open(profile::connections_path().unwrap()).unwrap();
    let saved = store.get(local.id).unwrap();
    let Auth::KeyFile { path, passphrase } = &saved.login.auth else {
        panic!("fixture key")
    };
    let mut keys = KeyCatalog::open(root.to_owned()).unwrap();
    let id = keys
        .apply(vec![Edit::Add(KeyDraft {
            name: "Teamwork scheduled fixture".into(),
            description: String::new(),
            input: KeyInput::External(path.clone()),
            passphrase: passphrase.clone(),
        })])
        .unwrap()
        .added[0];
    let source = root.join("scheduled-teamwork.xml");
    std::fs::write(&source, format!(
        "<connections schemaVersion=\"2\"><connection id=\"fleet-target\"><host>{}</host><port>{}</port><username>{}</username><group>Fleet/Nested</group></connection></connections>",
        local.target.host, local.target.port, local.target.username,
    )).unwrap();
    Settings {
        sources: vec![Source {
            location: source.to_str().unwrap().into(),
            enabled: true,
            kind: SourceKind::File,
            check_interval_minutes: 15,
        }],
        ..Settings::default()
    }
    .save(&Settings::default())
    .unwrap();
    let auth = DefaultAuth::Key {
        id,
        username: local.target.username.clone(),
    };
    assert!(matches!(
        auth.save(root, &DefaultAuth::Prompt).unwrap(),
        crate::connection_store::teamwork::AuthSave::Saved
    ));
    current_shared(root, &store, &auth)
}

fn current_shared(root: &Path, store: &ConnectionStore, auth: &DefaultAuth) -> ConnectionRef {
    let catalog = Catalog::load_for_scheduler(root, &ClipboardPolicy::load()).unwrap();
    let entry = catalog.entries().next().unwrap();
    let trust = crate::ssh_connection::trust_store().unwrap();
    let shared = SharedTargets::new(&catalog, store, &trust, |entry| {
        let mut target = entry.connection.login.endpoint.clone();
        target.username = auth.ordered().username;
        Some((
            target,
            SharedAuth::Key {
                id: auth.key().unwrap(),
                password_preference: None,
            },
        ))
    });
    shared
        .java_target(
            entry.source(),
            entry.identity().external_id(),
            &entry.group,
            &entry.connection.login.endpoint,
            entry.connection.jump.as_ref().map(|login| &login.endpoint),
        )
        .unwrap()
        .clone()
}

pub(super) fn check_route_changes(root: &Path, reference: &ConnectionRef) {
    let store = ConnectionStore::open(profile::connections_path().unwrap()).unwrap();
    let trust = crate::ssh_connection::trust_store().unwrap();
    let captured = agent::Target::capture_saved(reference, &store, &trust).unwrap();
    let current = || agent::Target::capture_saved(reference, &store, &trust);
    assert!(current().is_ok_and(|target| target == captured));
    let source = root.join("scheduled-teamwork.xml");
    let original = std::fs::read_to_string(&source).unwrap();
    let catalog = Catalog::load_for_scheduler(root, &ClipboardPolicy::load()).unwrap();
    let entry = catalog.entries().next().unwrap();
    let action: SshCommand = serde_json::from_value(json!({
        "connection": reference,
        "target_groups": TargetGroups { groups: vec![ConnectionGroup::from_shared(entry.source(), "Fleet")],
            explicit: vec![], group_order: vec![] },
        "working_directory": "/srv",
        "agent": {"kind":"agent", "probe":"per_firing", "profile":1, "goal":"Review fleet"}
    })).unwrap();
    action.validate_target_selection().unwrap();
    action.require_current_target_groups(&store).unwrap();
    // A new descendant leaves the original route intact but invalidates the group review.
    let added = original.replace("</connections>", &format!(
        "<connection id=\"new-target\"><host>{}</host><port>{}</port><username>{}</username><group>Fleet/Added</group></connection></connections>",
        reference.target.host, reference.target.port, reference.target.username));
    std::fs::write(&source, added).unwrap();
    assert!(current().is_ok());
    assert!(action.require_current_target_groups(&store).is_err());
    std::fs::write(&source, original.replace("Fleet/Nested", "Elsewhere")).unwrap();
    assert!(current().is_err());
    std::fs::write(&source, &original).unwrap();
    for field in [
        "<incognito>true</incognito>",
        "<aiAgentDisabled>true</aiAgentDisabled>",
    ] {
        let changed = original.replace("</connection>", &format!("{field}</connection>"));
        std::fs::write(&source, changed).unwrap();
        assert!(
            current().is_err(),
            "shared privacy and Agent restrictions must survive resolution"
        );
    }
    std::fs::write(&source, &original).unwrap();
    let auth = DefaultAuth::load(root).unwrap();
    let changed = DefaultAuth::Key {
        id: auth.key().unwrap() + 1,
        username: auth.ordered().username,
    };
    assert!(matches!(
        changed.save(root, &auth).unwrap(),
        crate::connection_store::teamwork::AuthSave::Saved
    ));
    assert!(current().is_err());
    assert!(matches!(
        auth.save(root, &changed).unwrap(),
        crate::connection_store::teamwork::AuthSave::Saved
    ));
    let endpoint = Endpoint::new(&reference.target.host, reference.target.port).unwrap();
    let (_, pin) = trust
        .selected_pins(std::slice::from_ref(&endpoint))
        .unwrap()
        .pop()
        .unwrap();
    assert!(trust.remove_pin(&endpoint, &pin).unwrap());
    assert!(current().is_err());
    trust.remember(&endpoint, &pin).unwrap();
    assert!(current().is_ok_and(|target| target == captured));
    action.require_current_target_groups(&store).unwrap();
}

pub(super) fn share_jump(
    root: &Path,
    target: &ConnectionRef,
    jump: &ConnectionRef,
) -> ConnectionRef {
    share_target(root, target);
    let source = root.join("scheduled-teamwork.xml");
    let xml = std::fs::read_to_string(&source).unwrap();
    let endpoint = &jump.target;
    let hop = format!(
        "<jumpServer><enabled>true</enabled><host>{}</host><port>{}</port><username>{}</username><authMethod>PUBLIC_KEY</authMethod></jumpServer>",
        endpoint.host, endpoint.port, endpoint.username
    );
    std::fs::write(
        &source,
        xml.replace("</connection>", &format!("{hop}</connection>")),
    )
    .unwrap();
    let store = ConnectionStore::open(profile::connections_path().unwrap()).unwrap();
    current_shared(root, &store, &DefaultAuth::load(root).unwrap())
}

pub(super) fn finish_jump(server: Option<JoinHandle<std::process::Output>>, deadline: Instant) {
    let Some(server) = server else {
        return;
    };
    wait_until(deadline, || server.is_finished());
    let output = server.join().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let log = String::from_utf8_lossy(&output.stderr);
    assert_eq!(log.matches("Accepted publickey for ").count(), 1, "{log}");
    assert!(
        log.contains("direct-tcpip"),
        "the reviewed Swarm did not use the jump host: {log}"
    );
}
