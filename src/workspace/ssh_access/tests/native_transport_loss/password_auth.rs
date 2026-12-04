use iced::futures::{StreamExt, executor::block_on};
use iced_runtime::{Action, task};

use super::*;

const PREFIX: &str = "workspace::ssh_access::tests::native_transport_loss::password_auth";
const PASSWORD: &str = "ssh reconnect fixture account password";

#[derive(Deserialize)]
struct PromptPeer {
    address: String,
    host_key: String,
    password_port: u16,
    challenge_port: u16,
}

#[test]
#[ignore = "requires reconnect_prompt_peer.py and KORTTY_TEST_SSH_AUTH_ROUTE"]
fn vault_password_reconnects_without_input() {
    exercise_password("vault_password_reconnects_without_input", false);
}

#[test]
#[ignore = "requires reconnect_prompt_peer.py and KORTTY_TEST_SSH_AUTH_ROUTE"]
fn fresh_challenge_requires_explicit_reconnect() {
    exercise_password("fresh_challenge_requires_explicit_reconnect", true);
}

fn exercise_password(test: &str, interactive: bool) {
    let Some(root) = fixture_profile(&format!("{PREFIX}::{test}")) else {
        return;
    };
    let path = std::env::var_os("KORTTY_TEST_SSH_AUTH_ROUTE").expect("set the peer fixture path");
    let peer: PromptPeer = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let upstream = (
        peer.address,
        if interactive {
            peer.challenge_port
        } else {
            peer.password_port
        },
    );
    let username = if cfg!(windows) {
        "test-windows"
    } else if cfg!(target_os = "macos") {
        "test-apple"
    } else {
        "test-fedora"
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    crate::private_files::Directory::open(&root, true).unwrap();
    let host = "127.0.0.1";
    trust_store()
        .unwrap()
        .remember(
            &Endpoint::new(host, port).unwrap(),
            &HostKey::from_openssh(&peer.host_key).unwrap(),
        )
        .unwrap();

    let vault_path = root.join("password-vault.bin");
    let mut vault = Vault::create(&vault_path, &vault_window::test_vault_password()[..]).unwrap();
    let credential = vault
        .save(
            CredentialInput {
                label: "Reconnect password fixture".into(),
                username: username.into(),
                server_pattern: host.into(),
                kind: CredentialKind::Password,
                ..CredentialInput::default()
            },
            Secret::new(PASSWORD.into()),
        )
        .unwrap();
    let login = SavedLogin {
        endpoint: LoginTarget {
            host: host.into(),
            port,
            username: username.into(),
        },
        auth: Auth::VaultPassword(credential),
        keyboard_interactive: interactive,
        preferences: Default::default(),
    };

    let mut workspace = Workspace {
        vault: Some(VaultWindow::with_unlocked_fixture(vault_path, vault)),
        ..Workspace::default()
    };
    let (owner, _) = workspace.open_window(false);
    let mut store = Store::open(crate::profile::connections_path().unwrap()).unwrap();
    let id = store.save(saved_connection(login, None)).unwrap();
    let _ = workspace.show_saved_ssh(owner, store.get(id).unwrap().clone(), false);
    let first = Relay::start(&listener, &upstream);
    let launch = workspace.connect_ssh(owner);
    if interactive {
        interactive_dial(&mut workspace, owner, launch, Some("first-fixture-code"));
    } else {
        finish_wire_attempt(&mut workspace, owner, launch, IsolationLevel::None);
    }

    let tab = workspace.windows[&owner].tab().unwrap();
    let tab_id = tab.id;
    let pane = tab.focused;
    let source = tab.focused_session().unwrap();
    wait_for_output(&workspace.sessions[&source].session, &format!("{READY}-1"));
    let _ = workspace.update(WorkspaceMessage::SessionUpdate(source));
    first.stop();
    wait_for_transport_loss(&workspace.sessions[&source].session);
    let _ = workspace.update(WorkspaceMessage::SessionUpdate(source));
    assert!(workspace.ssh_auto_retries.contains_key(&source));

    let second = Relay::start(&listener, &upstream);
    let launch = workspace.poll_ssh_auto_reconnects(Instant::now() + Duration::from_secs(4));
    assert!(workspace.ssh_background_dial(owner));
    let (active, expected_attempt) = if interactive {
        interactive_dial(&mut workspace, owner, launch, None);
        assert!(workspace.pending_ssh(owner).is_none());
        assert!(workspace.ssh_auto_retries.is_empty());
        assert!(workspace.pending_reconnects.is_empty());
        assert_eq!(
            workspace.windows[&owner].notice.as_deref(),
            Some("SSH sign-in is required. Reconnect to continue.")
        );
        assert_eq!(
            workspace.windows[&owner].tab().unwrap().grid.get(pane),
            Some(&source)
        );
        second.stop();
        let third = Relay::start(&listener, &upstream);
        let launch = workspace.reconnect_tab(owner, tab_id);
        assert!(!workspace.ssh_background_dial(owner));
        interactive_dial(&mut workspace, owner, launch, Some("new-fixture-code"));
        (third, 3)
    } else {
        finish_wire_attempt(&mut workspace, owner, launch, IsolationLevel::None);
        (second, 2)
    };

    let replacement = *workspace
        .pending_reconnects
        .keys()
        .next()
        .expect("replacement pending in the original pane");
    workspace.wait_for_test_reconnect(replacement);
    let tab = workspace.windows[&owner].tab().unwrap();
    assert_eq!(tab.id, tab_id);
    assert_eq!(tab.focused, pane);
    assert_eq!(tab.focused_session(), Some(replacement));
    assert_ne!(replacement, source);
    assert!(workspace.ssh_auto_retries.is_empty());
    wait_for_output(
        &workspace.sessions[&replacement].session,
        &format!("{READY}-{expected_attempt}"),
    );
    active.stop();
    workspace.stop_session(replacement);
    for shutdown in std::mem::take(&mut workspace.pending_shutdown) {
        let _ = shutdown.recv_blocking();
    }
}

fn interactive_dial(
    workspace: &mut Workspace,
    owner: window::Id,
    launch: Task<WorkspaceMessage>,
    answer: Option<&str>,
) {
    let mut events = task::into_stream(launch).unwrap();
    let (id, ticket) = match block_on(events.next()) {
        Some(Action::Output(WorkspaceMessage::Ssh(Message::Challenge(window, id, ticket)))) => {
            assert_eq!(window, owner);
            (id, ticket)
        }
        Some(Action::Output(WorkspaceMessage::Ssh(Message::Dialed(_, _, response)))) => {
            let result = response.0.lock().unwrap();
            if let Some(Err(error)) = result.as_ref() {
                panic!("SSH failed before issuing a challenge: {error}");
            }
            panic!("SSH completed without the expected challenge");
        }
        _ => panic!("missing live SSH challenge"),
    };
    assert!(ticket.active());
    let round = ticket.round;
    let _ = workspace.update_ssh(Message::Challenge(owner, id, ticket.clone()));
    let Some(answer) = answer else {
        assert!(!ticket.active());
        return;
    };
    assert!(matches!(
        workspace.pending_ssh(owner).unwrap().stage,
        Stage::Dialing {
            challenge: Some(_),
            ..
        }
    ));
    let _ = workspace.update_ssh(Message::PromptAnswer(
        owner,
        id,
        round,
        0,
        ssh_dialog::Password::new(answer.into()),
    ));
    let _ = workspace.update_ssh(Message::PromptSubmit(owner, id, round));
    let Some(Action::Output(WorkspaceMessage::Ssh(Message::Dialed(window, dial, response)))) =
        block_on(events.next())
    else {
        panic!("no SSH result after answering the live challenge");
    };
    assert_eq!((window, dial), (owner, id));
    if let Some(Err(error)) = response.0.lock().unwrap().as_ref() {
        panic!("SSH failed after a fresh challenge answer: {error}");
    }
    let _ = workspace.update_ssh(Message::Dialed(owner, id, response));
}
