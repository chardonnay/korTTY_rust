//! A saved shared target is resolved again at each follow-up approval.

use super::*;
use crate::connection_store::teamwork::{DefaultAuth, Settings, Source, SourceKind};
use crate::scheduler_window::ConnectionRef;
use crate::ssh_key_catalog::{Catalog, Edit, KeyDraft, KeyInput};

pub(super) fn share(
    workspace: &Workspace,
    root: &Path,
    local: u64,
    jump: &OpenSshFixture,
) -> ConnectionRef {
    let mut connections = Store::open(crate::profile::connections_path().unwrap()).unwrap();
    let connection = connections.get(local).unwrap().clone();
    let fleet = connections.create_group(None, "Fleet").unwrap();
    let group = connections.create_group(Some(&fleet), "Swarm").unwrap();
    connections
        .save_in_group(connection.clone(), Some(&group))
        .unwrap();
    let crate::connection_store::Auth::KeyFile { path, .. } = &connection.login.auth else {
        panic!("fixture key")
    };
    let mut keys = Catalog::open(root.to_owned()).unwrap();
    let key = keys
        .apply(vec![Edit::Add(KeyDraft {
            name: "Saved Teamwork Swarm fixture".into(),
            description: String::new(),
            input: KeyInput::External(path.clone()),
            passphrase: None,
        })])
        .unwrap()
        .added[0];
    let jump_endpoint = jump
        .request(jump.directory().join("client"))
        .target
        .endpoint;
    let jump_connection: Connection = serde_json::from_value(json!({
        "id":0,"name":"Swarm bastion","tag":"","jump":null,
        "emulation":"xterm-256color","tunnels":[],
        "login":{"endpoint":jump_endpoint,"auth":{"key-file":{"path":jump.directory().join("client"),"passphrase":null}},"keyboard_interactive":false},
    })).unwrap();
    connections.save(jump_connection).unwrap();
    let endpoint = kortty_ssh::Endpoint::new(&jump_endpoint.host, jump_endpoint.port).unwrap();
    let (_, pin) = jump
        .pinned_trust()
        .selected_pins(std::slice::from_ref(&endpoint))
        .unwrap()
        .pop()
        .unwrap();
    crate::ssh_connection::trust_store()
        .unwrap()
        .remember(&endpoint, &pin)
        .unwrap();
    let login = &connection.login.endpoint;
    let source = root.join("follow-up-teamwork.xml");
    std::fs::write(&source, format!(
        "<connections schemaVersion=\"2\"><connection id=\"saved-swarm-target\"><name>Shared Swarm target</name><host>{}</host><port>{}</port><username>{}</username><group>Fleet/Swarm</group><jumpServer><enabled>true</enabled><host>{}</host><port>{}</port><username>{}</username><authMethod>PUBLIC_KEY</authMethod></jumpServer></connection></connections>",
        login.host, login.port, login.username, jump_endpoint.host, jump_endpoint.port, jump_endpoint.username,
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
    DefaultAuth::Key {
        id: key,
        username: login.username.clone(),
    }
    .save(root, &DefaultAuth::Prompt)
    .unwrap();
    let (catalog, shared) = workspace.scheduler_shared_targets(&connections).unwrap();
    let entry = catalog.entries().next().unwrap();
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

pub(super) fn reject_changed_review(
    workspace: &mut Workspace,
    group: window::Id,
    mut epoch: u64,
    root: &Path,
    reference: &ConnectionRef,
) -> u64 {
    let source = root.join("follow-up-teamwork.xml");
    let original = std::fs::read_to_string(&source).unwrap();
    for changed in [
        original.replace("Fleet/Swarm", "Elsewhere"),
        original.replace("</connection>", "<incognito>true</incognito></connection>"),
        original.replace(
            "</connection>",
            "<aiAgentDisabled>true</aiAgentDisabled></connection>",
        ),
    ] {
        std::fs::write(&source, changed).unwrap();
        reject(workspace, group, epoch);
        std::fs::write(&source, &original).unwrap();
        epoch = renew(workspace, group, epoch);
    }
    let endpoint = kortty_ssh::Endpoint::new(
        &reference.jump.as_ref().unwrap().host,
        reference.jump.as_ref().unwrap().port,
    )
    .unwrap();
    let trust = crate::ssh_connection::trust_store().unwrap();
    let (_, pin) = trust
        .selected_pins(std::slice::from_ref(&endpoint))
        .unwrap()
        .pop()
        .unwrap();
    assert!(trust.remove_pin(&endpoint, &pin).unwrap());
    reject(workspace, group, epoch);
    trust.remember(&endpoint, &pin).unwrap();
    epoch = renew(workspace, group, epoch);
    let mut connections = Store::open(crate::profile::connections_path().unwrap()).unwrap();
    let jump = connections
        .connections()
        .iter()
        .find(|row| Some(&row.login.endpoint) == reference.jump.as_ref())
        .unwrap()
        .clone();
    let mut changed = jump.clone();
    changed.login.auth = crate::connection_store::Auth::KeyFile {
        path: root.join("unreviewed-jump-key"),
        passphrase: None,
    };
    connections.save(changed).unwrap();
    reject(workspace, group, epoch);
    connections.save(jump).unwrap();
    renew(workspace, group, epoch)
}

fn reject(workspace: &mut Workspace, group: window::Id, epoch: u64) {
    assert_eq!(
        workspace
            .swarm_action(group, Message::StartFollowUp(epoch))
            .units(),
        0
    );
    let group = &workspace.terminal_agents.swarms[&group];
    assert!(group.members.is_empty() && group.queue.is_none());
    assert!(group.conversation.as_ref().unwrap().review.is_none());
    assert!(group.notice.contains("changed"), "{}", group.notice);
    assert!(workspace.terminal_agents.runs.is_empty());
}

fn renew(workspace: &mut Workspace, group: window::Id, old: u64) -> u64 {
    assert_eq!(
        workspace
            .swarm_action(group, Message::ReviewFollowUp)
            .units(),
        0
    );
    let epoch = workspace.terminal_agents.swarms[&group]
        .conversation
        .as_ref()
        .unwrap()
        .review
        .as_ref()
        .unwrap()
        .epoch;
    assert!(epoch > old);
    epoch
}
