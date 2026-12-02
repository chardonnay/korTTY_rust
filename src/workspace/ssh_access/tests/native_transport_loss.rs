use std::fs;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::connection_store::{Auth, SavedLogin};

use super::native_wire::{
    catalog, enter_teamwork_key, finish_wire_attempt, fixture_profile, wait_for_output,
};
use super::*;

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

const JUMP_TEST: &str =
    "workspace::ssh_access::tests::native_transport_loss::openssh_transport_loss_via_jump";
const READY: &str = "automatic-reconnect-ready";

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

    exercise(&root, target, None, origin, || {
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

#[test]
#[ignore = "requires reconnect_peer.py, KORTTY_TEST_SSH_LOSS_ROUTE and the built app"]
fn openssh_transport_loss_via_jump() {
    let Some(root) = fixture_profile(JUMP_TEST) else {
        return;
    };
    let path = PathBuf::from(
        std::env::var_os("KORTTY_TEST_SSH_LOSS_ROUTE").expect("set the private route fixture path"),
    );
    let route: ExternalRoute = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let keys = path.parent().unwrap();
    assert_eq!(route.target.endpoint.host, "127.0.0.1");
    assert_ne!(route.target.host_key, route.jump.host_key);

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
            || || {},
        );
    }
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
            let deadline = Instant::now() + Duration::from_secs(8);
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

fn exercise<F: FnOnce()>(
    root: &Path,
    mut target: PinnedLogin,
    mut jump: Option<PinnedLogin>,
    origin: ReconnectOrigin,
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

    let connection = Connection {
        id: 0,
        name: "Transport loss fixture".into(),
        tag: String::new(),
        login: target.saved(),
        jump: jump.as_ref().map(PinnedLogin::saved),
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
    };

    let mut workspace = Workspace::default();
    let (owner, _) = workspace.open_window(false);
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
            let form = SshDialog::from_saved(PROFILE, &connection);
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
    assert!(workspace.sessions[&source].ssh_reconnect_route.is_some());
    first.stop();
    finish_first_peer();

    let deadline = Instant::now() + Duration::from_secs(5);
    while !matches!(
        workspace.sessions[&source].session.frame().status,
        Status::SshTransportLost(_)
    ) {
        assert!(
            Instant::now() < deadline,
            "terminal did not report transport loss"
        );
        thread::sleep(Duration::from_millis(10));
    }
    let _ = workspace.update(WorkspaceMessage::SessionUpdate(source));
    assert!(workspace.ssh_auto_retries.contains_key(&source));
    let _ = workspace.poll_ssh_auto_reconnects(Instant::now() + Duration::from_secs(1));
    assert!(workspace.pending_ssh(owner).is_none());
    let finish_second_peer = start_peer();
    let second = Relay::start(&listener, &upstream);
    let launch = workspace.poll_ssh_auto_reconnects(Instant::now() + Duration::from_secs(4));
    assert!(workspace.ssh_background_dial(owner));
    assert_eq!(
        workspace.windows[&owner].tab().unwrap().grid.get(pane),
        Some(&source)
    );

    finish_wire_attempt(&mut workspace, owner, launch, isolation);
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
    assert!(
        replacement_pane
            .ssh_reconnect_route
            .as_ref()
            .unwrap()
            .is_current(&workspace)
    );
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
