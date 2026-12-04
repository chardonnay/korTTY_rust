use std::fs;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use kortty_vault::{CredentialInput, CredentialKind, Secret, Vault};
use serde::Deserialize;

use crate::connection_store::{Auth, SavedLogin};
use crate::vault_window::{self, VaultWindow};

use super::native_wire::{
    catalog, enter_teamwork_key, finish_wire_attempt, fixture_profile, wait_for_output,
};
use super::*;

mod password_auth;

#[cfg(unix)]
const AUTO_RECONNECT_TEST: &str = "workspace::ssh_access::tests::native_transport_loss::openssh_transport_loss_reconnects_the_same_pane";
#[cfg(unix)]
const QUICK_AUTO_RECONNECT_TEST: &str = "workspace::ssh_access::tests::native_transport_loss::openssh_transport_loss_reconnects_quick_connect";
#[cfg(unix)]
const TEAMWORK_AUTO_RECONNECT_TEST: &str = "workspace::ssh_access::tests::native_transport_loss::openssh_transport_loss_reconnects_teamwork";

#[cfg(unix)]
#[test]
#[ignore = "requires an isolated local OpenSSH daemon"]
fn openssh_transport_loss_reconnects_the_same_pane() {
    local_transport_loss(AUTO_RECONNECT_TEST, ReconnectOrigin::Saved);
}

#[cfg(unix)]
#[test]
#[ignore = "requires an isolated local OpenSSH daemon"]
fn openssh_transport_loss_reconnects_quick_connect() {
    local_transport_loss(QUICK_AUTO_RECONNECT_TEST, ReconnectOrigin::Quick);
}

#[cfg(unix)]
#[test]
#[ignore = "requires OpenSSH and KORTTY_SSH_TEST_EXE pointing to the built app"]
fn openssh_transport_loss_reconnects_teamwork() {
    local_transport_loss(TEAMWORK_AUTO_RECONNECT_TEST, ReconnectOrigin::Teamwork);
}

#[derive(Clone, Copy, Debug)]
enum ReconnectOrigin {
    Saved,
    Quick,
    Teamwork,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Recovery {
    Automatic,
    Vault,
    LockedVault,
    FreshSignIn,
    RemovedTeamwork,
}

const JUMP_TEST: &str =
    "workspace::ssh_access::tests::native_transport_loss::openssh_transport_loss_via_jump";
const AUTH_TEST: &str =
    "workspace::ssh_access::tests::native_transport_loss::openssh_transport_loss_rechecks_sign_in";
const READY: &str = "automatic-reconnect-ready";
const TARGET_PASSPHRASE: &str = "ssh reconnect fixture target key";
const JUMP_PASSPHRASE: &str = "ssh reconnect fixture jump key";

struct PinnedLogin {
    endpoint: LoginTarget,
    key: PathBuf,
    pin: HostKey,
}

impl PinnedLogin {
    fn saved(&self) -> SavedLogin {
        SavedLogin {
            preferences: Default::default(),
            endpoint: self.endpoint.clone(),
            auth: Auth::KeyFile {
                path: self.key.clone(),
                passphrase: None,
            },
            keyboard_interactive: false,
        }
    }

    fn trust(&self) {
        let endpoint = Endpoint::new(&self.endpoint.host, self.endpoint.port).unwrap();
        trust_store()
            .unwrap()
            .remember(&endpoint, &self.pin)
            .unwrap();
    }
}

#[cfg(unix)]
fn local_transport_loss(test: &str, origin: ReconnectOrigin) {
    use crate::ssh_worker::OpenSshFixture;

    let Some(root) = fixture_profile(test) else {
        return;
    };
    let peer = OpenSshFixture::new();
    let key = peer.directory().join("client");
    let host_key = fs::read_to_string(peer.directory().join("host.pub")).unwrap();
    let target = PinnedLogin {
        endpoint: peer.request(key.clone()).target.endpoint,
        key,
        pin: HostKey::from_openssh(host_key.trim()).unwrap(),
    };
    let shell = peer.directory().join("automatic-reconnect-shell");
    fs::write(&shell, format!("printf '{READY}\\n'\nIFS= read -r line\n")).unwrap();
    let shell = shell.to_str().unwrap().replace('\'', "'\\''");
    let force_shell = format!("PermitUserRC no\nForceCommand /bin/sh '{shell}'\n");

    exercise(&root, target, None, origin, Recovery::Automatic, || {
        let server = peer.serve_with_extra("host", &force_shell);
        move || {
            server.join().unwrap();
        }
    });
}

#[derive(Deserialize)]
struct ExternalPeer {
    endpoint: LoginTarget,
    host_key: String,
}

impl ExternalPeer {
    fn login(&self, key: PathBuf) -> PinnedLogin {
        PinnedLogin {
            endpoint: self.endpoint.clone(),
            key,
            pin: HostKey::from_openssh(&self.host_key).unwrap(),
        }
    }
}

#[derive(Deserialize)]
struct ExternalRoute {
    target: ExternalPeer,
    jump: ExternalPeer,
}

fn external_route() -> (ExternalRoute, PathBuf) {
    let path = PathBuf::from(
        std::env::var_os("KORTTY_TEST_SSH_LOSS_ROUTE").expect("set the private route fixture path"),
    );
    let route: ExternalRoute = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let keys = path.parent().unwrap().to_owned();
    assert_eq!(route.target.endpoint.host, "127.0.0.1");
    assert_ne!(route.target.host_key, route.jump.host_key);
    (route, keys)
}

#[test]
#[ignore = "requires reconnect_peer.py, KORTTY_TEST_SSH_LOSS_ROUTE and the built app"]
fn openssh_transport_loss_via_jump() {
    let Some(root) = fixture_profile(JUMP_TEST) else {
        return;
    };
    let (route, keys) = external_route();
    for origin in [
        ReconnectOrigin::Saved,
        ReconnectOrigin::Quick,
        ReconnectOrigin::Teamwork,
    ] {
        eprintln!("Forwarded transport loss for {origin:?}");
        exercise(
            &root,
            route.target.login(keys.join("target-client")),
            Some(route.jump.login(keys.join("jump-client"))),
            origin,
            Recovery::Automatic,
            || || {},
        );
    }
}

#[test]
#[ignore = "requires reconnect_peer.py, KORTTY_TEST_SSH_LOSS_ROUTE and the built app"]
fn openssh_transport_loss_rechecks_sign_in() {
    let Some(root) = fixture_profile(AUTH_TEST) else {
        return;
    };
    let (route, keys) = external_route();
    crate::private_files::Directory::open(&root, true).unwrap();
    #[cfg(unix)]
    let (target_key, jump_key) = {
        let target = root.join("protected-target");
        let jump = root.join("protected-jump");
        protect_key(&keys.join("target-client"), &target, TARGET_PASSPHRASE);
        protect_key(&keys.join("jump-client"), &jump, JUMP_PASSPHRASE);
        (target, jump)
    };
    #[cfg(windows)]
    let (target_key, jump_key) = (keys.join("target-protected"), keys.join("jump-protected"));

    for (origin, recovery) in [
        (ReconnectOrigin::Saved, Recovery::Vault),
        (ReconnectOrigin::Saved, Recovery::LockedVault),
        (ReconnectOrigin::Quick, Recovery::FreshSignIn),
    ] {
        exercise(
            &root,
            route.target.login(target_key.clone()),
            Some(route.jump.login(jump_key.clone())),
            origin,
            recovery,
            || || {},
        );
    }
    exercise(
        &root,
        route.target.login(keys.join("target-client")),
        Some(route.jump.login(keys.join("jump-client"))),
        ReconnectOrigin::Teamwork,
        Recovery::RemovedTeamwork,
        || || {},
    );
}

#[cfg(unix)]
fn protect_key(source: &Path, destination: &Path, passphrase: &str) {
    fs::copy(source, destination).unwrap();
    let result = Command::new("ssh-keygen")
        .args(["-q", "-p", "-P", "", "-N", passphrase, "-f"])
        .arg(destination)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn fixture_vault(path: &Path, connection: &mut Connection, password: &[u8]) -> VaultWindow {
    let mut vault = Vault::create(path, password).unwrap();
    let jump = connection.jump.as_mut().expect("fixture jump");
    for (login, label, passphrase) in [
        (&mut connection.login, "Target fixture", TARGET_PASSPHRASE),
        (jump, "Jump fixture", JUMP_PASSPHRASE),
    ] {
        let id = vault
            .save(
                CredentialInput {
                    label: label.into(),
                    username: login.endpoint.username.clone(),
                    server_pattern: login.endpoint.host.clone(),
                    kind: CredentialKind::KeyPassphrase,
                    ..CredentialInput::default()
                },
                Secret::new(passphrase.into()),
            )
            .unwrap();
        let Auth::KeyFile { passphrase, .. } = &mut login.auth else {
            panic!("expected an encrypted fixture key");
        };
        *passphrase = Some(id);
    }
    VaultWindow::with_unlocked_fixture(path.to_owned(), vault)
}

fn passphrase_edits(target: &Path, jump: &Path) -> impl Iterator<Item = ssh_dialog::Message> {
    fn fields(path: &Path, passphrase: &str) -> [LoginMessage; 3] {
        [
            LoginMessage::Authentication(ssh_dialog::Method::PrivateKey),
            LoginMessage::KeyFile(path.to_str().unwrap().into()),
            LoginMessage::Passphrase(ssh_dialog::Password::new(passphrase.into())),
        ]
    }

    fields(target, TARGET_PASSPHRASE)
        .into_iter()
        .map(ssh_dialog::Message::Target)
        .chain(
            fields(jump, JUMP_PASSPHRASE)
                .into_iter()
                .map(ssh_dialog::Message::Jump),
        )
}

struct Relay {
    ends: mpsc::Receiver<(TcpStream, TcpStream)>,
    worker: thread::JoinHandle<()>,
}

impl Relay {
    fn start(listener: &TcpListener, upstream: &(String, u16)) -> Self {
        let listener = listener.try_clone().unwrap();
        let upstream = upstream.clone();
        let (ready, ends) = mpsc::sync_channel(1);
        let worker = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            // The first worker launch can be slow on a busy test VM.
            let deadline = Instant::now() + Duration::from_secs(30);
            let mut client = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        assert!(Instant::now() < deadline, "terminal did not dial");
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("relay accept: {error}"),
                }
            };
            client.set_nonblocking(false).unwrap();
            let mut server = TcpStream::connect(upstream).unwrap();
            ready
                .send((client.try_clone().unwrap(), server.try_clone().unwrap()))
                .unwrap();
            thread::scope(|scope| {
                let mut client_read = client.try_clone().unwrap();
                let mut server_write = server.try_clone().unwrap();
                scope.spawn(move || {
                    let _ = io::copy(&mut client_read, &mut server_write);
                    let _ = server_write.shutdown(Shutdown::Both);
                });
                let _ = io::copy(&mut server, &mut client);
                let _ = client.shutdown(Shutdown::Both);
            });
        });
        Self { ends, worker }
    }

    fn stop(self) {
        let (client, server) = self.ends.recv_timeout(Duration::from_secs(2)).unwrap();
        let _ = client.shutdown(Shutdown::Both);
        let _ = server.shutdown(Shutdown::Both);
        self.worker.join().unwrap();
    }
}

fn wait_for_transport_loss(session: &Session) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !matches!(session.frame().status, Status::SshTransportLost(_)) {
        assert!(
            Instant::now() < deadline,
            "terminal did not report transport loss"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn saved_connection(login: SavedLogin, jump: Option<SavedLogin>) -> Connection {
    Connection {
        id: 0,
        name: "Transport loss fixture".into(),
        tag: String::new(),
        login,
        jump,
        emulation: PROFILE.term_name().into(),
        tunnels: Vec::new(),
        incognito: false,
        isolation: IsolationLevel::None,
        inherit_isolation: true,
        startup: Default::default(),
        logging: Default::default(),
        terminal_effect: None,
        command_timestamps: None,
        tab_color: None,
        paste_warning: None,
        window_geometry: None,
        terminal: Default::default(),
    }
}

fn exercise<F: FnOnce()>(
    root: &Path,
    mut target: PinnedLogin,
    mut jump: Option<PinnedLogin>,
    origin: ReconnectOrigin,
    recovery: Recovery,
    start_peer: impl Fn() -> F,
) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let outer_login = jump.as_mut().unwrap_or(&mut target);
    let upstream = (outer_login.endpoint.host.clone(), outer_login.endpoint.port);
    outer_login.endpoint.host = "127.0.0.1".into();
    outer_login.endpoint.port = listener.local_addr().unwrap().port();
    crate::private_files::Directory::open(root, true).unwrap();
    target.trust();
    if let Some(jump) = &jump {
        jump.trust();
    }

    let mut connection = saved_connection(target.saved(), jump.as_ref().map(PinnedLogin::saved));

    let mut workspace = Workspace::default();
    let (owner, _) = workspace.open_window(false);
    let vault_path = root.join(match recovery {
        Recovery::LockedVault => "locked-vault.bin",
        _ => "reconnect-vault.bin",
    });
    let vault_password = matches!(recovery, Recovery::Vault | Recovery::LockedVault)
        .then(vault_window::test_vault_password);
    if let Some(password) = &vault_password {
        workspace.vault = Some(fixture_vault(&vault_path, &mut connection, &password[..]));
    }
    let finish_first_peer = start_peer();
    let first = Relay::start(&listener, &upstream);
    let (launch, isolation) = match origin {
        ReconnectOrigin::Saved => {
            let mut store = Store::open(crate::profile::connections_path().unwrap()).unwrap();
            let id = store.save(connection).unwrap();
            let _ = workspace.show_saved_ssh(owner, store.get(id).unwrap().clone(), false);
            (workspace.connect_ssh(owner), IsolationLevel::None)
        }
        ReconnectOrigin::Quick => {
            let mut form = SshDialog::from_saved(PROFILE, &connection);
            if recovery == Recovery::FreshSignIn {
                for edit in passphrase_edits(&target.key, &jump.as_ref().unwrap().key) {
                    form.update(edit);
                }
            }
            (
                workspace.start_quick_ssh(owner, form, QuickLaunch::default()),
                IsolationLevel::None,
            )
        }
        ReconnectOrigin::Teamwork => {
            let catalog = catalog(
                root,
                &target.endpoint,
                jump.as_ref().map(|jump| &jump.endpoint),
            );
            let path = crate::profile::connections_path().unwrap();
            let mut store = Store::open(path.clone()).unwrap();
            let folder = store.create_group(None, "Fixtures").unwrap();
            store
                .set_group_isolation(&folder, None, Some(IsolationLevel::Process))
                .unwrap();
            let selection = TeamworkSelection::new(catalog.entries().next().unwrap(), path);
            workspace.set_teamwork_catalog_for_test(catalog);
            let _ = workspace.show_teamwork_ssh(owner, selection, false);
            enter_teamwork_key(&mut workspace, owner, &target.key, false);
            if let Some(jump) = &jump {
                enter_teamwork_key(&mut workspace, owner, &jump.key, true);
            }
            (workspace.connect_ssh(owner), IsolationLevel::Process)
        }
    };
    finish_wire_attempt(&mut workspace, owner, launch, isolation);
    let tab = workspace.windows[&owner].tab().unwrap();
    let tab_id = tab.id;
    let pane = tab.focused;
    let source = tab.focused_session().unwrap();
    wait_for_output(&workspace.sessions[&source].session, READY);
    let _ = workspace.update(WorkspaceMessage::SessionUpdate(source));
    let reusable = recovery != Recovery::FreshSignIn;
    assert_eq!(
        workspace.sessions[&source].ssh_reconnect_route.is_some(),
        reusable
    );
    first.stop();
    finish_first_peer();

    wait_for_transport_loss(&workspace.sessions[&source].session);
    let _ = workspace.update(WorkspaceMessage::SessionUpdate(source));
    assert_eq!(workspace.ssh_auto_retries.contains_key(&source), reusable);
    let _ = workspace.poll_ssh_auto_reconnects(Instant::now() + Duration::from_secs(1));
    assert!(workspace.pending_ssh(owner).is_none());
    let launch = match recovery {
        Recovery::FreshSignIn => {
            let inactive =
                workspace.poll_ssh_auto_reconnects(Instant::now() + Duration::from_secs(4));
            assert_eq!(inactive.units(), 0);
            assert!(workspace.pending_ssh(owner).is_none());
            let _ = workspace.reconnect_tab(owner, tab_id);
            let revision = workspace.guarded_ssh_form_key(owner);
            assert!(matches!(revision, Some(FormKey::Reconnect(_))));
            assert!(matches!(
                workspace.pending_ssh(owner).unwrap().stage,
                Stage::Form(_)
            ));
            for edit in passphrase_edits(&target.key, &jump.as_ref().unwrap().key) {
                let _ = workspace.update_ssh(form_message(owner, revision, edit));
            }
            workspace.connect_ssh(owner)
        }
        Recovery::LockedVault => {
            let _ = workspace
                .vault
                .as_mut()
                .unwrap()
                .update(vault_window::Message::Lock);
            let inactive =
                workspace.poll_ssh_auto_reconnects(Instant::now() + Duration::from_secs(4));
            assert_eq!(inactive.units(), 0);
            assert!(workspace.pending_ssh(owner).is_none());
            assert!(workspace.ssh_auto_retries.is_empty());
            assert_eq!(
                workspace.windows[&owner].notice.as_deref(),
                Some(vault_window::VAULT_LOCKED)
            );
            let password = vault_password.as_ref().expect("fixture vault password");
            let unlocked = Vault::unlock(&vault_path, &password[..]).unwrap();
            workspace.vault = Some(VaultWindow::with_unlocked_fixture(vault_path, unlocked));
            let inactive =
                workspace.poll_ssh_auto_reconnects(Instant::now() + Duration::from_secs(10));
            assert_eq!(inactive.units(), 0);
            workspace.reconnect_tab(owner, tab_id)
        }
        _ => {
            let launch =
                workspace.poll_ssh_auto_reconnects(Instant::now() + Duration::from_secs(4));
            assert!(workspace.ssh_background_dial(owner));
            launch
        }
    };
    let finish_second_peer = start_peer();
    let second = Relay::start(&listener, &upstream);
    assert_eq!(
        workspace.windows[&owner].tab().unwrap().grid.get(pane),
        Some(&source)
    );

    finish_wire_attempt(&mut workspace, owner, launch, isolation);
    if recovery == Recovery::RemovedTeamwork {
        let candidate = *workspace
            .pending_reconnects
            .keys()
            .next()
            .expect("pending replacement");
        wait_for_output(&workspace.sessions[&candidate].session, READY);
        workspace.set_teamwork_catalog_for_test(teamwork::Catalog::default());
        workspace.wait_for_test_reconnect(candidate);
        let tab = workspace.windows[&owner].tab().unwrap();
        assert_eq!(tab.id, tab_id);
        assert_eq!(tab.focused, pane);
        assert_eq!(tab.grid.get(pane), Some(&source));
        assert!(!workspace.sessions.contains_key(&candidate));
        assert!(workspace.ssh_auto_retries.is_empty());
        assert_eq!(
            workspace.windows[&owner].notice.as_deref(),
            Some("SSH connection settings or trusted keys changed. Reconnect to review them.")
        );
        second.stop();
        for shutdown in std::mem::take(&mut workspace.pending_shutdown) {
            let _ = shutdown.recv_blocking();
        }
        finish_second_peer();
        return;
    }
    if let Some(candidate) = workspace.pending_reconnects.keys().next().copied() {
        workspace.wait_for_test_reconnect(candidate);
    }
    let tab = workspace.windows[&owner].tab().unwrap();
    assert_eq!(tab.id, tab_id);
    assert_eq!(tab.focused, pane);
    let replacement = *tab.grid.get(pane).unwrap();
    assert_ne!(replacement, source);
    assert!(workspace.ssh_auto_retries.is_empty());
    let replacement_pane = &workspace.sessions[&replacement];
    wait_for_output(&replacement_pane.session, READY);
    if reusable {
        assert!(
            replacement_pane
                .ssh_reconnect_route
                .as_ref()
                .unwrap()
                .is_current(&workspace)
        );
    }
    if matches!(origin, ReconnectOrigin::Teamwork) {
        assert!(replacement_pane.teamwork_ssh.is_some());
        workspace.set_teamwork_catalog_for_test(teamwork::Catalog::default());
        let route = workspace.sessions[&replacement]
            .ssh_reconnect_route
            .as_ref()
            .unwrap();
        assert!(!route.is_current(&workspace));
    }
    second.stop();
    workspace.stop_session(replacement);
    for shutdown in std::mem::take(&mut workspace.pending_shutdown) {
        let _ = shutdown.recv_blocking();
    }
    finish_second_peer();
}
