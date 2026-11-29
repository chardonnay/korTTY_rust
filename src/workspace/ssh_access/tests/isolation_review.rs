use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;

use super::*;

const FIXTURE: &str = "KORTTY_ISOLATION_POLICY_FIXTURE";
const PREFIX: &str = "workspace::ssh_access::tests::isolation_review::";
const PROCESS: &str = "[meta]\nschema-version=1\n[[rule]]\n[rule.isolation]\nminimum=\"process\"\n";
const DENY_LOCAL: &str =
    "[meta]\nschema-version=1\n[[rule]]\n[rule.servers]\nmode=\"deny\"\nhosts=[\"127.0.0.1\"]\n";

fn review_widgets(task: Task<WorkspaceMessage>) -> Vec<Box<dyn iced::advanced::widget::Operation>> {
    use iced::futures::{StreamExt, executor::block_on};
    let mut stream =
        iced_runtime::task::into_stream(task).expect("review must refresh native focus");
    let mut widgets = Vec::new();
    while let Some(action) = block_on(stream.next()) {
        let iced_runtime::Action::Widget(operation) = action else {
            panic!("a renewed review must only operate on native widgets, never dial");
        };
        widgets.push(operation);
    }
    assert!(!widgets.is_empty());
    widgets
}

fn installed_fixture(name: &str) -> Option<PathBuf> {
    if let Some(root) = std::env::var_os(FIXTURE) {
        let root = PathBuf::from(root);
        assert!(std::env::current_exe().unwrap().starts_with(&root));
        assert_eq!(crate::profile::root().unwrap(), root.join("profile"));
        return Some(root);
    }
    // Exercise real policy discovery beside a private copy of this executable.
    // The wrapper owns the copy and profile; the shared installation is untouched.
    let directory = crate::ssh_test_fixture::TempDirectory::new("isolation-policy-review");
    let binary = directory.0.join("installed/bin/kortty-policy-tests");
    fs::create_dir_all(binary.parent().unwrap()).unwrap();
    fs::create_dir_all(directory.0.join("installed/policy")).unwrap();
    fs::copy(std::env::current_exe().unwrap(), &binary).unwrap();
    let result = Command::new(binary)
        .args([
            "--exact",
            &format!("{PREFIX}{name}"),
            "--nocapture",
            "--include-ignored",
        ])
        .env(FIXTURE, &directory.0)
        .env("KORTTY_TEST_PROFILE_ROOT", directory.0.join("profile"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    None
}

fn enter_form(workspace: &mut Workspace, owner: window::Id, port: u16) {
    for field in [
        LoginMessage::Host("127.0.0.1".into()),
        LoginMessage::Port(port.to_string()),
        LoginMessage::Username("fixture".into()),
        LoginMessage::Password(ssh_dialog::Password::new(TEST_PASSWORD.into())),
    ] {
        let _ = workspace.update_ssh(Message::Form(owner, ssh_dialog::Message::Target(field)));
    }
}

#[test]
fn open_ssh_and_sftp_forms_review_a_stronger_installed_minimum_before_dispatch() {
    let Some(root) = installed_fixture(
        "open_ssh_and_sftp_forms_review_a_stronger_installed_minimum_before_dispatch",
    ) else {
        return;
    };
    let policy = root.join("installed/policy/kortty-policy.toml");
    for sftp in [false, true] {
        let _ = fs::remove_file(&policy);
        assert_eq!(
            crate::clipboard_policy::ClipboardPolicy::load().minimum_isolation,
            IsolationLevel::None
        );
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = if sftp {
            workspace.show_sftp_login(owner)
        } else {
            workspace.show_shell_ssh(owner, None, false)
        };
        enter_form(&mut workspace, owner, 2222);
        assert!(matches!(
            workspace.pending_ssh(owner).unwrap().stage,
            Stage::Form(_)
        ));

        fs::write(&policy, PROCESS).unwrap();
        let first = workspace.connect_ssh(owner);
        let _ = review_widgets(first);
        let Stage::Form(form) = &mut workspace.pending_ssh_mut(owner).unwrap().stage else {
            panic!("the stronger installed minimum requires a renewed form review");
        };
        assert!(
            form.can_connect(),
            "the original password draft must remain available"
        );
        form.update(ssh_dialog::Message::Isolation(IsolationLevel::None));
        let second = workspace.connect_ssh(owner);
        assert!(iced_runtime::task::into_stream(second).is_some());
        let Stage::Dialing { target, .. } = &workspace.pending_ssh(owner).unwrap().stage else {
            panic!("renewed approval must dispatch the refreshed selection");
        };
        assert_eq!(target.isolation, IsolationLevel::Process);
    }
}

#[test]
fn queued_ssh_dial_rechecks_installed_isolation_and_policy_errors_before_tcp() {
    let Some(root) = installed_fixture(
        "queued_ssh_dial_rechecks_installed_isolation_and_policy_errors_before_tcp",
    ) else {
        return;
    };
    for source in [PROCESS, "[meta\nmalformed=true", DENY_LOCAL] {
        fs::write(root.join("installed/policy/kortty-policy.toml"), source).unwrap();
        let peer = TcpListener::bind("127.0.0.1:0").unwrap();
        peer.set_nonblocking(true).unwrap();
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_shell_ssh(owner, None, false);
        enter_form(&mut workspace, owner, peer.local_addr().unwrap().port());
        let Stage::Form(form) = &mut workspace.pending_ssh_mut(owner).unwrap().stage else {
            panic!("expected a request prepared with the startup policy");
        };
        let mut request = form.take_request().unwrap();
        request.options = ConnectOptions::new(1, 0).unwrap();
        let (events, _messages) = async_channel::bounded(4);
        let prompt = challenge::Forwarder {
            events,
            window: owner,
            dial: 1,
            cancellation: DialCancellation::default(),
            rounds: Arc::default(),
            secrets: None,
        };
        let result = dial(
            request,
            false,
            &prompt,
            kortty_ssh::WindowSize {
                columns: 80,
                rows: 24,
                pixel_width: 0,
                pixel_height: 0,
            },
            Some(TrustStore::new(
                root.join("known_hosts"),
                kortty_ssh::TrustMode::Strict,
            )),
        );
        assert_eq!(
            peer.accept().err().map(|error| error.kind()),
            Some(io::ErrorKind::WouldBlock),
            "the stale request must not open an SSH transport"
        );
        assert!(
            matches!(result, Err(ConnectError::Io(error)) if error.kind() == io::ErrorKind::PermissionDenied)
        );
    }
}

#[test]
fn open_forms_recheck_installed_target_and_jump_rules_before_dispatch() {
    let Some(root) =
        installed_fixture("open_forms_recheck_installed_target_and_jump_rules_before_dispatch")
    else {
        return;
    };
    let policy = root.join("installed/policy/kortty-policy.toml");
    for kind in 0..3 {
        for jump in [false, true] {
            for allow in [false, true] {
                let _ = fs::remove_file(&policy);
                let (mut workspace, main, owner) = server_policy_workspace(kind);
                let old = workspace.guarded_ssh_form_key(owner);
                fs::write(&policy, changed_server_rule(jump, allow)).unwrap();
                let task = workspace.connect_ssh(owner);
                assert!(
                    matches!(workspace.pending_ssh(owner).unwrap().stage, Stage::Form(_)),
                    "a newly denied route must remain in review"
                );
                let _ = review_widgets(task);
                let reviewed = workspace.guarded_ssh_form_key(owner);
                assert!(matches!(reviewed, Some(FormKey::Isolation(_))));
                assert_ne!(reviewed, old);
                if owner == main {
                    assert!(
                        workspace.windows[&main]
                            .notice
                            .as_ref()
                            .unwrap()
                            .contains(if jump {
                                "gateway.example:2200"
                            } else {
                                "target.example:2222"
                            })
                    );
                }
                fs::remove_file(&policy).unwrap();
                let stale =
                    workspace.update_ssh(form_message(owner, old, ssh_dialog::Message::Connect));
                assert!(iced_runtime::task::into_stream(stale).is_none());
                assert!(matches!(
                    workspace.pending_ssh(owner).unwrap().stage,
                    Stage::Form(_)
                ));
                drop(workspace.update_ssh(form_message(
                    owner,
                    reviewed,
                    ssh_dialog::Message::Connect,
                )));
                assert!(matches!(
                    workspace.pending_ssh(owner).unwrap().stage,
                    Stage::Dialing { .. }
                ));
            }
        }
    }
}

#[test]
fn completed_dials_discard_newly_denied_target_and_jump_routes() {
    let Some(root) =
        installed_fixture("completed_dials_discard_newly_denied_target_and_jump_routes")
    else {
        return;
    };
    let policy = root.join("installed/policy/kortty-policy.toml");
    for kind in 0..3 {
        for jump in [false, true] {
            for allow in [false, true] {
                let _ = fs::remove_file(&policy);
                let (mut workspace, main, owner) = server_policy_workspace(kind);
                let tabs = workspace.windows[&main].tabs.len();
                drop(workspace.connect_ssh(owner));
                let Stage::Dialing {
                    id, _cancellation, ..
                } = &workspace.pending_ssh(owner).unwrap().stage
                else {
                    panic!("expected an admitted dial")
                };
                let id = *id;
                let cancellation = _cancellation.0.clone();
                fs::write(&policy, changed_server_rule(jump, allow)).unwrap();
                let response = DialResponse(Arc::new(Mutex::new(Some(Err(ConnectError::Io(
                    io::Error::other("controlled completed transport"),
                ))))));
                drop(workspace.ssh_dialed(owner, id, response.clone()));
                assert!(response.0.lock().unwrap().is_none());
                assert!(cancellation.is_cancelled());
                assert!(workspace.pending_ssh(owner).is_none());
                assert_eq!(workspace.windows[&main].tabs.len(), tabs);
                if owner == main {
                    assert!(
                        workspace.windows[&main]
                            .notice
                            .as_ref()
                            .unwrap()
                            .contains(if jump {
                                "gateway.example:2200"
                            } else {
                                "target.example:2222"
                            })
                    );
                }
                fs::remove_file(&policy).unwrap();
                let _ = workspace.ssh_dialed(owner, id, DialResponse(Arc::default()));
                assert!(workspace.pending_ssh(owner).is_none());
            }
        }
    }
}

fn changed_server_rule(jump: bool, allow: bool) -> String {
    let host = if jump != allow {
        "gateway.example:2200"
    } else {
        "target.example:2222"
    };
    format!(
        "[meta]\nschema-version=1\n[[rule]]\n[rule.servers]\nmode=\"{}\"\nhosts=[\"{host}\"]\n",
        if allow { "allow" } else { "deny" }
    )
}

fn server_policy_workspace(kind: u8) -> (Workspace, window::Id, window::Id) {
    let mut workspace = Workspace::default();
    let (main, _) = workspace.open_window(false);
    let _ = workspace.show_shell_ssh(main, None, false);
    let owner = if kind == 2 {
        let mut pending = workspace
            .windows
            .get_mut(&main)
            .unwrap()
            .pending_ssh
            .take()
            .unwrap();
        pending.sftp = true;
        let owner = window::Id::unique();
        workspace.sftp_logins.insert(owner, pending);
        owner
    } else {
        workspace.pending_ssh_mut(main).unwrap().sftp = kind == 1;
        main
    };
    enter_form(&mut workspace, owner, 2222);
    for message in [
        ssh_dialog::Message::Target(LoginMessage::Host("target.example".into())),
        ssh_dialog::Message::UseJump(true),
        ssh_dialog::Message::Jump(LoginMessage::Host("gateway.example".into())),
        ssh_dialog::Message::Jump(LoginMessage::Port("2200".into())),
        ssh_dialog::Message::Jump(LoginMessage::Username("fixture".into())),
        ssh_dialog::Message::Jump(LoginMessage::Password(ssh_dialog::Password::new(
            TEST_PASSWORD.into(),
        ))),
    ] {
        let _ = workspace.update_ssh(Message::Form(owner, message));
    }
    (workspace, main, owner)
}

fn saved_review_workspace(
    kind: u8,
    inherit: bool,
) -> (Workspace, window::Id, window::Id, Store, String, u64) {
    let mut store = Store::open(crate::profile::connections_path().unwrap()).unwrap();
    let folder = store
        .create_group(None, &format!("In-flight {}", store.connections().len()))
        .unwrap();
    let mut connection: Connection = serde_json::from_value(serde_json::json!({
        "id": 0, "name": "In-flight saved review", "tag": "",
        "login": {"endpoint": {"host": "127.0.0.1", "port": 2222, "username": "fixture"}, "auth": "prompt"},
        "jump": null, "emulation": "xterm-256color", "tunnels": [],
        "isolation": "none", "inherit_isolation": inherit
    }))
    .unwrap();
    let id = store
        .save_in_group(connection.clone(), Some(&folder))
        .unwrap();
    connection.id = id;
    let mut workspace = Workspace::default();
    let (main, _) = workspace.open_window(false);
    drop(workspace.show_saved_ssh(main, connection, kind != 0));
    let owner = if kind == 2 {
        let pending = workspace
            .windows
            .get_mut(&main)
            .unwrap()
            .pending_ssh
            .take()
            .unwrap();
        let owner = window::Id::unique();
        workspace.sftp_logins.insert(owner, pending);
        owner
    } else {
        main
    };
    enter_form(&mut workspace, owner, 2222);
    (workspace, main, owner, store, folder, id)
}

#[test]
fn completed_saved_dials_recheck_inherited_folder_isolation_and_renew_each_review() {
    let Some(_root) = installed_fixture(
        "completed_saved_dials_recheck_inherited_folder_isolation_and_renew_each_review",
    ) else {
        return;
    };
    for kind in 0..3 {
        let (mut workspace, main, owner, mut store, folder, _) = saved_review_workspace(kind, true);
        let sessions = workspace.sessions.len();
        let tabs = workspace.windows[&main].tabs.len();
        for minimum in [IsolationLevel::Process, IsolationLevel::Sandbox] {
            let old = workspace.guarded_ssh_form_key(owner);
            drop(workspace.connect_ssh(owner));
            let Stage::Dialing {
                id,
                target,
                _cancellation,
                ..
            } = &workspace.pending_ssh(owner).unwrap().stage
            else {
                panic!("expected the explicitly approved saved dial");
            };
            assert!(target.isolation < minimum);
            let id = *id;
            let cancellation = _cancellation.0.clone();
            store
                .set_group_isolation(&folder, None, Some(minimum))
                .unwrap();
            let response = DialResponse(Arc::new(Mutex::new(Some(Err(ConnectError::Io(
                io::Error::other("controlled completed transport"),
            ))))));
            let task = workspace.ssh_dialed(owner, id, response.clone());
            let Stage::Form(form) = &mut workspace.pending_ssh_mut(owner).unwrap().stage else {
                panic!("changed folder isolation must return the completed dial to review");
            };
            assert!(
                !form.require_minimum_isolation(minimum),
                "completed dial ignored changed folder isolation"
            );
            let _ = review_widgets(task);
            assert!(response.0.lock().unwrap().is_none());
            assert!(cancellation.is_cancelled());
            let fresh = workspace.guarded_ssh_form_key(owner);
            assert_ne!(fresh, old);
            assert!(matches!(fresh, Some(FormKey::Isolation(_))));
            assert_eq!(workspace.sessions.len(), sessions);
            assert_eq!(workspace.windows[&main].tabs.len(), tabs);
            assert!(workspace.sftp.is_empty());
            // Relaxing the folder must neither resume nor lower this review.
            store
                .set_group_isolation(&folder, Some(minimum), None)
                .unwrap();
            drop(workspace.update_ssh(form_message(owner, old, ssh_dialog::Message::Connect)));
            drop(workspace.update_ssh(form_message(
                owner,
                old,
                ssh_dialog::Message::Target(LoginMessage::Host("obsolete.example".into())),
            )));
            drop(workspace.ssh_dialed(owner, id, DialResponse(Arc::default())));
            let Stage::Form(form) = &mut workspace.pending_ssh_mut(owner).unwrap().stage else {
                unreachable!()
            };
            form.update(ssh_dialog::Message::Isolation(IsolationLevel::None));
            assert!(!form.require_minimum_isolation(minimum));
            assert_eq!(form.target_endpoint().unwrap().host, "127.0.0.1");
            if minimum == IsolationLevel::Process {
                // Ordinary retry restores editable credentials, without reviving
                // either the old Connect event or its old transport result.
                drop(workspace.update_ssh(form_message(
                    owner,
                    fresh,
                    ssh_dialog::Message::Target(LoginMessage::Password(ssh_dialog::Password::new(
                        TEST_PASSWORD.into(),
                    ))),
                )));
            }
        }
    }
}

#[test]
fn completed_saved_dials_recheck_changed_global_default_and_renew_each_review() {
    let Some(_root) = installed_fixture(
        "completed_saved_dials_recheck_changed_global_default_and_renew_each_review",
    ) else {
        return;
    };
    let settings = crate::profile::window_settings_path().unwrap();
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    for kind in 0..3 {
        fs::write(&settings, r#"{"default_session_isolation":"none"}"#).unwrap();
        let (mut workspace, main, owner, _, _, _) = saved_review_workspace(kind, true);
        let sessions = workspace.sessions.len();
        let tabs = workspace.windows[&main].tabs.len();
        let old = workspace.guarded_ssh_form_key(owner);
        drop(workspace.connect_ssh(owner));
        let Stage::Dialing {
            id,
            target,
            _cancellation,
            ..
        } = &workspace.pending_ssh(owner).unwrap().stage
        else {
            panic!("expected the explicitly approved inherited-default dial");
        };
        assert_eq!(target.isolation, IsolationLevel::None);
        let id = *id;
        let cancellation = _cancellation.0.clone();
        // Another owner or application instance can save preferences while
        // this approved transport is establishing its connection.
        fs::write(&settings, r#"{"default_session_isolation":"process"}"#).unwrap();
        assert_eq!(workspace.window_settings.default_session_isolation, None);
        let response = DialResponse(Arc::new(Mutex::new(Some(Err(ConnectError::Io(
            io::Error::other("controlled completed transport"),
        ))))));
        let task = workspace.ssh_dialed(owner, id, response.clone());
        let Stage::Form(form) = &mut workspace.pending_ssh_mut(owner).unwrap().stage else {
            panic!("a changed default requires a renewed review");
        };
        assert!(
            !form.require_minimum_isolation(IsolationLevel::Process),
            "completed dial ignored the newly saved global default"
        );
        let _ = review_widgets(task);
        assert!(response.0.lock().unwrap().is_none());
        assert!(cancellation.is_cancelled());
        let fresh = workspace.guarded_ssh_form_key(owner);
        assert_ne!(fresh, old);
        assert!(matches!(fresh, Some(FormKey::Isolation(_))));
        fs::write(&settings, r#"{"default_session_isolation":"none"}"#).unwrap();
        drop(workspace.update_ssh(form_message(owner, old, ssh_dialog::Message::Connect)));
        drop(workspace.ssh_dialed(owner, id, DialResponse(Arc::default())));
        let Stage::Form(form) = &mut workspace.pending_ssh_mut(owner).unwrap().stage else {
            panic!("restoring preferences must not dispatch the old request");
        };
        assert!(!form.require_minimum_isolation(IsolationLevel::Process));
        assert_eq!(workspace.sessions.len(), sessions);
        assert_eq!(workspace.windows[&main].tabs.len(), tabs);
        assert!(workspace.sftp.is_empty());
    }
    fs::remove_file(settings).unwrap();
}

#[test]
fn saved_and_teamwork_launches_resolve_fresh_default_and_keep_request_precedence() {
    let Some(_root) = installed_fixture(
        "saved_and_teamwork_launches_resolve_fresh_default_and_keep_request_precedence",
    ) else {
        return;
    };
    let settings = crate::profile::window_settings_path().unwrap();
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(&settings, "{}").unwrap();
    let (workspace, _, _, store, _, id) = saved_review_workspace(0, true);
    let connection = store.get(id).unwrap();
    let shared = TeamworkFixture::new();
    let catalog = shared.catalog("target.example");
    let selection = shared.selection(&catalog);
    assert_eq!(
        workspace
            .saved_launch_isolation(connection, None, None)
            .unwrap(),
        IsolationLevel::None
    );
    assert_eq!(
        workspace
            .teamwork_launch_isolation(&selection, None)
            .unwrap(),
        IsolationLevel::Process
    );
    fs::write(&settings, r#"{"default_session_isolation":"sandbox"}"#).unwrap();
    assert_eq!(
        workspace
            .saved_launch_isolation(connection, None, None)
            .unwrap(),
        IsolationLevel::Sandbox
    );
    assert_eq!(
        workspace
            .teamwork_launch_isolation(&selection, None)
            .unwrap(),
        IsolationLevel::Sandbox
    );
    assert_eq!(
        workspace
            .saved_launch_isolation(connection, None, Some(IsolationLevel::None))
            .unwrap(),
        IsolationLevel::None
    );
    assert_eq!(
        workspace
            .teamwork_launch_isolation(&selection, Some(IsolationLevel::None))
            .unwrap(),
        IsolationLevel::Sandbox
    );
    fs::write(&settings, "{invalid").unwrap();
    assert!(
        workspace
            .saved_launch_isolation(connection, None, None)
            .is_err()
    );
    assert!(
        workspace
            .teamwork_launch_isolation(&selection, None)
            .is_err()
    );
    assert_eq!(
        workspace
            .saved_launch_isolation(connection, None, Some(IsolationLevel::None))
            .unwrap(),
        IsolationLevel::None
    );
    fs::remove_file(settings).unwrap();
}

#[test]
fn saved_forms_recheck_default_changes_before_dispatch_and_preserve_override_precedence() {
    let Some(_root) = installed_fixture(
        "saved_forms_recheck_default_changes_before_dispatch_and_preserve_override_precedence",
    ) else {
        return;
    };
    let settings = crate::profile::window_settings_path().unwrap();
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    for kind in 0..3 {
        for inherit in [false, true] {
            for folder_override in [false, true] {
                fs::write(&settings, r#"{"default_session_isolation":"none"}"#).unwrap();
                let (mut workspace, _, owner, mut store, folder, _) =
                    saved_review_workspace(kind, inherit);
                if folder_override {
                    store
                        .set_group_isolation(&folder, None, Some(IsolationLevel::None))
                        .unwrap();
                }
                let old = workspace.guarded_ssh_form_key(owner);
                fs::write(&settings, r#"{"default_session_isolation":"process"}"#).unwrap();
                let task = workspace.connect_ssh(owner);
                if inherit && !folder_override {
                    let _ = review_widgets(task);
                    let fresh = workspace.guarded_ssh_form_key(owner);
                    assert_ne!(old, fresh);
                    assert!(matches!(fresh, Some(FormKey::Isolation(_))));
                    drop(workspace.update_ssh(form_message(
                        owner,
                        old,
                        ssh_dialog::Message::Connect,
                    )));
                    assert!(matches!(
                        workspace.pending_ssh(owner).unwrap().stage,
                        Stage::Form(_)
                    ));
                    drop(workspace.update_ssh(form_message(
                        owner,
                        fresh,
                        ssh_dialog::Message::Connect,
                    )));
                } else {
                    drop(task);
                }
                let Stage::Dialing { target, .. } = &workspace.pending_ssh(owner).unwrap().stage
                else {
                    panic!("explicit approval must preserve connection and folder precedence");
                };
                assert_eq!(
                    target.isolation,
                    if inherit && !folder_override {
                        IsolationLevel::Process
                    } else {
                        IsolationLevel::None
                    }
                );
            }
        }
    }
    fs::remove_file(settings).unwrap();
}

#[test]
fn malformed_saved_defaults_cancel_inherited_results_without_reviving_old_approvals() {
    let Some(_root) = installed_fixture(
        "malformed_saved_defaults_cancel_inherited_results_without_reviving_old_approvals",
    ) else {
        return;
    };
    let settings = crate::profile::window_settings_path().unwrap();
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    for kind in 0..3 {
        for completed in [false, true] {
            fs::write(&settings, "{}").unwrap();
            let (mut workspace, main, owner, _, _, _) = saved_review_workspace(kind, true);
            let sessions = workspace.sessions.len();
            let tabs = workspace.windows[&main].tabs.len();
            let old = workspace.guarded_ssh_form_key(owner);
            let dial = if completed {
                drop(workspace.connect_ssh(owner));
                let Stage::Dialing {
                    id, _cancellation, ..
                } = &workspace.pending_ssh(owner).unwrap().stage
                else {
                    unreachable!()
                };
                Some((*id, _cancellation.0.clone()))
            } else {
                None
            };
            fs::write(&settings, "{invalid").unwrap();
            if let Some((id, cancellation)) = dial {
                let response = DialResponse(Arc::new(Mutex::new(Some(Err(ConnectError::Io(
                    io::Error::other("controlled completed transport"),
                ))))));
                drop(workspace.ssh_dialed(owner, id, response.clone()));
                assert!(response.0.lock().unwrap().is_none());
                assert!(cancellation.is_cancelled());
            } else {
                drop(workspace.connect_ssh(owner));
            }
            assert!(workspace.pending_ssh(owner).is_none());
            fs::write(&settings, "{}").unwrap();
            drop(workspace.update_ssh(form_message(owner, old, ssh_dialog::Message::Connect)));
            assert!(workspace.pending_ssh(owner).is_none());
            assert_eq!(workspace.sessions.len(), sessions);
            assert_eq!(workspace.windows[&main].tabs.len(), tabs);
            assert!(workspace.sftp.is_empty());
        }
    }
    fs::remove_file(settings).unwrap();
}

#[test]
fn completed_saved_dials_discard_changed_target_and_jump_routes_or_unreadable_profiles() {
    let Some(_root) = installed_fixture(
        "completed_saved_dials_discard_changed_target_and_jump_routes_or_unreadable_profiles",
    ) else {
        return;
    };
    for kind in 0..3 {
        for inherit in [false, true] {
            for change in 0..9 {
                let (mut workspace, main, owner, mut store, folder, saved) =
                    saved_review_workspace(kind, inherit);
                let mut connection = store.get(saved).unwrap().clone();
                if (3..7).contains(&change) {
                    let mut jump = connection.login.clone();
                    jump.endpoint.host = "gateway.example".into();
                    jump.endpoint.port = 2200;
                    connection.jump = Some(jump);
                    store
                        .save_in_group(connection.clone(), Some(&folder))
                        .unwrap();
                    // Reopen the saved draft with this reviewed jump identity.
                    workspace.sftp_logins.remove(&owner);
                    drop(workspace.show_saved_ssh(main, connection.clone(), kind != 0));
                    if kind == 2 {
                        let pending = workspace
                            .windows
                            .get_mut(&main)
                            .unwrap()
                            .pending_ssh
                            .take()
                            .unwrap();
                        workspace.sftp_logins.insert(owner, pending);
                    }
                    enter_form(&mut workspace, owner, 2222);
                    drop(workspace.update_ssh(Message::Form(
                        owner,
                        ssh_dialog::Message::Jump(LoginMessage::Password(
                            ssh_dialog::Password::new(TEST_PASSWORD.into()),
                        )),
                    )));
                }
                let path = crate::profile::connections_path().unwrap();
                let before = fs::read(&path).unwrap();
                let sessions = workspace.sessions.len();
                let tabs = workspace.windows[&main].tabs.len();
                drop(workspace.connect_ssh(owner));
                let Stage::Dialing {
                    id,
                    target,
                    _cancellation,
                    ..
                } = &workspace.pending_ssh(owner).unwrap().stage
                else {
                    panic!("expected an approved saved route");
                };
                assert_eq!(target.saved, Some(saved));
                let id = *id;
                let cancellation = _cancellation.0.clone();
                match change {
                    0 => connection.login.endpoint.host = "changed.example".into(),
                    1 => connection.login.endpoint.port += 1,
                    2 => connection.login.endpoint.username = "changed-user".into(),
                    3 => {
                        connection.jump.as_mut().unwrap().endpoint.host =
                            "changed-gateway.example".into()
                    }
                    4 => connection.jump.as_mut().unwrap().endpoint.port += 1,
                    5 => {
                        connection.jump.as_mut().unwrap().endpoint.username =
                            "changed-gateway-user".into()
                    }
                    6 => connection.jump = None,
                    7 => store.delete(saved).unwrap(),
                    8 => fs::write(&path, "{invalid").unwrap(),
                    _ => unreachable!(),
                }
                if change < 7 {
                    store.save_in_group(connection, Some(&folder)).unwrap();
                }
                let response = DialResponse(Arc::new(Mutex::new(Some(Err(ConnectError::Io(
                    io::Error::other("controlled obsolete transport"),
                ))))));
                drop(workspace.ssh_dialed(owner, id, response.clone()));
                assert!(response.0.lock().unwrap().is_none());
                assert!(cancellation.is_cancelled());
                assert!(
                    workspace.pending_ssh(owner).is_none(),
                    "obsolete saved route must require a new selection"
                );
                assert_eq!(workspace.sessions.len(), sessions);
                assert_eq!(workspace.windows[&main].tabs.len(), tabs);
                assert!(workspace.sftp.is_empty());
                fs::write(&path, before).unwrap();
                drop(workspace.ssh_dialed(owner, id, DialResponse(Arc::default())));
                assert!(workspace.pending_ssh(owner).is_none());
            }
        }
    }
}

#[test]
fn completed_saved_dials_preserve_explicit_isolation_and_stronger_inherited_requests() {
    let Some(_root) = installed_fixture(
        "completed_saved_dials_preserve_explicit_isolation_and_stronger_inherited_requests",
    ) else {
        return;
    };
    for kind in 0..3 {
        for inherit in [false, true] {
            let (mut workspace, _, owner, mut store, folder, _) =
                saved_review_workspace(kind, inherit);
            if inherit {
                store
                    .set_group_isolation(&folder, None, Some(IsolationLevel::Process))
                    .unwrap();
                let _ = review_widgets(workspace.connect_ssh(owner));
            }
            drop(workspace.connect_ssh(owner));
            let Stage::Dialing { id, target, .. } = &workspace.pending_ssh(owner).unwrap().stage
            else {
                panic!("expected the approved isolation choice");
            };
            let id = *id;
            assert_eq!(
                target.isolation,
                if inherit {
                    IsolationLevel::Process
                } else {
                    IsolationLevel::None
                }
            );
            store
                .set_group_isolation(
                    &folder,
                    inherit.then_some(IsolationLevel::Process),
                    (!inherit).then_some(IsolationLevel::Sandbox),
                )
                .unwrap();
            assert_eq!(
                workspace.current_ssh_isolation_floor(owner).unwrap(),
                IsolationLevel::None
            );
            let response = DialResponse(Arc::new(Mutex::new(Some(Err(ConnectError::Io(
                io::Error::other("unchanged route reaches the ordinary transport error"),
            ))))));
            drop(workspace.ssh_dialed(owner, id, response.clone()));
            assert!(response.0.lock().unwrap().is_none());
            assert!(matches!(
                workspace.pending_ssh(owner).unwrap().stage,
                Stage::Form(_)
            ));
            assert_eq!(workspace.guarded_ssh_form_key(owner), None);
        }
    }
}

#[test]
fn queued_policy_denials_renew_review_even_if_policy_is_restored_before_the_reply() {
    let Some(root) = installed_fixture(
        "queued_policy_denials_renew_review_even_if_policy_is_restored_before_the_reply",
    ) else {
        return;
    };
    let policy = root.join("installed/policy/kortty-policy.toml");
    for sftp in [false, true] {
        for source in [PROCESS, DENY_LOCAL, "[meta\ninvalid=true"] {
            let _ = fs::remove_file(&policy);
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let mut workspace = Workspace::default();
            let (main, _) = workspace.open_window(false);
            let _ = workspace.show_shell_ssh(main, None, false);
            let owner = if sftp {
                let mut pending = workspace
                    .windows
                    .get_mut(&main)
                    .unwrap()
                    .pending_ssh
                    .take()
                    .unwrap();
                pending.sftp = true;
                let owner = window::Id::unique();
                workspace.sftp_logins.insert(owner, pending);
                owner
            } else {
                main
            };
            enter_form(&mut workspace, owner, listener.local_addr().unwrap().port());
            let old = workspace.guarded_ssh_form_key(owner);
            let Stage::Form(form) = &mut workspace.pending_ssh_mut(owner).unwrap().stage else {
                unreachable!()
            };
            let request = form.take_request().unwrap();
            form.update(ssh_dialog::Message::Target(LoginMessage::Password(
                ssh_dialog::Password::new(TEST_PASSWORD.into()),
            )));
            drop(workspace.connect_ssh(owner));
            let Stage::Dialing {
                id, _cancellation, ..
            } = &workspace.pending_ssh(owner).unwrap().stage
            else {
                panic!("expected an admitted task")
            };
            let id = *id;
            let (events, _messages) = async_channel::bounded(4);
            let prompt = challenge::Forwarder {
                events,
                window: owner,
                dial: id,
                cancellation: _cancellation.0.clone(),
                rounds: Arc::default(),
                secrets: None,
            };
            fs::write(&policy, source).unwrap();
            let result = dial(
                request,
                sftp,
                &prompt,
                kortty_ssh::WindowSize {
                    columns: 80,
                    rows: 24,
                    pixel_width: 0,
                    pixel_height: 0,
                },
                None,
            );
            assert!(
                matches!(&result, Err(ConnectError::Io(error)) if error.kind()==io::ErrorKind::PermissionDenied)
            );
            assert_eq!(
                listener.accept().err().map(|error| error.kind()),
                Some(io::ErrorKind::WouldBlock)
            );
            fs::remove_file(&policy).unwrap();
            let _ = review_widgets(workspace.ssh_dialed(
                owner,
                id,
                DialResponse(Arc::new(Mutex::new(Some(result)))),
            ));
            let reviewed = workspace.guarded_ssh_form_key(owner);
            assert!(matches!(reviewed, Some(FormKey::Isolation(_))));
            assert_ne!(old, reviewed);
            drop(workspace.update_ssh(form_message(
                owner,
                old,
                ssh_dialog::Message::Target(LoginMessage::Host("stale.invalid".into())),
            )));
            let stale =
                workspace.update_ssh(form_message(owner, old, ssh_dialog::Message::Connect));
            assert!(iced_runtime::task::into_stream(stale).is_none());
            let Stage::Form(form) = &workspace.pending_ssh(owner).unwrap().stage else {
                unreachable!()
            };
            assert_eq!(form.target_endpoint().unwrap().host, "127.0.0.1");
        }
    }
}

#[test]
fn completed_ssh_and_standalone_sftp_dials_renew_changed_installed_policy_review() {
    let Some(root) = installed_fixture(
        "completed_ssh_and_standalone_sftp_dials_renew_changed_installed_policy_review",
    ) else {
        return;
    };
    let policy = root.join("installed/policy/kortty-policy.toml");
    for sftp in [false, true] {
        for malformed in [false, true] {
            let _ = fs::remove_file(&policy);
            let mut workspace = Workspace::default();
            let (main, _) = workspace.open_window(false);
            let original_tabs = workspace.windows[&main].tabs.len();
            let _ = workspace.show_shell_ssh(main, None, false);
            let owner = if sftp {
                let mut pending = workspace
                    .windows
                    .get_mut(&main)
                    .unwrap()
                    .pending_ssh
                    .take()
                    .unwrap();
                pending.sftp = true;
                let owner = window::Id::unique();
                workspace.sftp_logins.insert(owner, pending);
                owner
            } else {
                main
            };
            enter_form(&mut workspace, owner, 2222);
            let old_form = workspace.guarded_ssh_form_key(owner);
            // The dial task is deliberately unpolled; this test controls only
            // completion ordering, not a real TCP or SSH transport.
            drop(workspace.connect_ssh(owner));
            let Stage::Dialing {
                id, _cancellation, ..
            } = &workspace.pending_ssh(owner).unwrap().stage
            else {
                panic!("expected an admitted dial task");
            };
            let id = *id;
            let cancellation = _cancellation.0.clone();
            let response = DialResponse(Arc::new(Mutex::new(Some(Err(ConnectError::Io(
                io::Error::other("controlled completed transport"),
            ))))));
            fs::write(
                &policy,
                if malformed {
                    "[meta\ninvalid=true"
                } else {
                    PROCESS
                },
            )
            .unwrap();
            let review = workspace.ssh_dialed(owner, id, response.clone());
            let _ = review_widgets(review);
            assert!(cancellation.is_cancelled());
            assert!(
                response.0.lock().unwrap().is_none(),
                "discard the completed result even if another message retains its Arc"
            );
            let reviewed = workspace.guarded_ssh_form_key(owner);
            assert!(matches!(reviewed, Some(FormKey::Isolation(_))));
            assert_ne!(reviewed, old_form);
            if !sftp {
                let notice = workspace.windows[&owner].notice.as_ref().unwrap();
                assert!(notice.contains(if malformed {
                    "Managed policy"
                } else {
                    "isolation requirements changed"
                }));
            }

            let stale =
                workspace.update_ssh(form_message(owner, old_form, ssh_dialog::Message::Connect));
            assert!(iced_runtime::task::into_stream(stale).is_none());
            let _ = workspace.ssh_dialed(owner, id, DialResponse(Arc::default()));
            assert_eq!(workspace.guarded_ssh_form_key(owner), reviewed);
            // Restoring the installation does not dispatch the reopened form.
            fs::remove_file(&policy).unwrap();
            assert!(matches!(
                workspace.pending_ssh(owner).unwrap().stage,
                Stage::Form(_)
            ));
            let Stage::Form(form) = &mut workspace.pending_ssh_mut(owner).unwrap().stage else {
                unreachable!()
            };
            form.update(ssh_dialog::Message::Isolation(IsolationLevel::None));
            form.update(ssh_dialog::Message::Target(LoginMessage::Password(
                ssh_dialog::Password::new(TEST_PASSWORD.into()),
            )));
            let request = form.take_request().unwrap();
            assert_eq!(
                request.isolation,
                if malformed {
                    IsolationLevel::None
                } else {
                    IsolationLevel::Process
                }
            );
            assert_eq!(workspace.windows[&main].tabs.len(), original_tabs);
        }
    }
}

#[test]
#[ignore = "requires OpenSSH sshd and ssh-keygen and a local account"]
fn completed_live_ssh_and_sftp_connections_are_discarded_after_installed_policy_changes() {
    let Some(root) = installed_fixture(
        "completed_live_ssh_and_sftp_connections_are_discarded_after_installed_policy_changes",
    ) else {
        return;
    };
    let policy = root.join("installed/policy/kortty-policy.toml");
    for sftp in [false, true] {
        for change in ["minimum", "malformed", "server-deny"] {
            let _ = fs::remove_file(&policy);
            let ssh = crate::ssh_worker::OpenSshFixture::new();
            let mut request = ssh.request(ssh.directory().join("client"));
            request.isolation = IsolationLevel::None;
            let mut workspace = Workspace::default();
            let (main, _) = workspace.open_window(false);
            let _ = workspace.show_shell_ssh(main, None, false);
            let owner = if sftp {
                let mut pending = workspace
                    .windows
                    .get_mut(&main)
                    .unwrap()
                    .pending_ssh
                    .take()
                    .unwrap();
                pending.sftp = true;
                let owner = window::Id::unique();
                workspace.sftp_logins.insert(owner, pending);
                owner
            } else {
                main
            };
            enter_form(&mut workspace, owner, request.target.endpoint.port);
            for field in [
                LoginMessage::Username(request.target.endpoint.username.clone()),
                LoginMessage::Authentication(ssh_dialog::Method::PrivateKey),
                LoginMessage::KeyFile(ssh.directory().join("client").to_str().unwrap().into()),
            ] {
                let _ =
                    workspace.update_ssh(Message::Form(owner, ssh_dialog::Message::Target(field)));
            }
            let session_count = workspace.sessions.len();
            let tabs = workspace.windows[&main].tabs.len();
            drop(workspace.connect_ssh(owner));
            let Stage::Dialing {
                id, _cancellation, ..
            } = &workspace.pending_ssh(owner).unwrap().stage
            else {
                panic!("expected the reviewed fixture dial");
            };
            let id = *id;
            let cancellation = _cancellation.0.clone();
            let (events, _messages) = async_channel::bounded(4);
            let prompt = challenge::Forwarder {
                events,
                window: owner,
                dial: id,
                cancellation: cancellation.clone(),
                rounds: Arc::default(),
                secrets: None,
            };
            let ready = ssh.directory().join("startup-ready");
            let script = ssh.directory().join("startup.sh");
            fs::write(
                &script,
                format!(
                    "printf ready > \"{}\"\nexec {}\n",
                    ready.display(),
                    if sftp {
                        "/usr/libexec/sftp-server"
                    } else {
                        "/bin/cat"
                    },
                ),
            )
            .unwrap();
            let server = ssh.serve_with_extra(
                "host",
                &format!(
                    "PermitUserRC no\nForceCommand /bin/sh \"{}\"\n",
                    script.display()
                ),
            );
            let connected = dial_direct(
                request,
                sftp,
                &prompt,
                ssh.pinned_trust(),
                kortty_ssh::WindowSize {
                    columns: 80,
                    rows: 24,
                    pixel_width: 0,
                    pixel_height: 0,
                },
            )
            .unwrap();
            // Wait for the remote process, not just channel acceptance. Closing
            // a macOS fixture PTY before its child opens the slave can leave
            // sshd-session blocked in open(2), outside the test process group.
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while !ready.exists() {
                assert!(
                    std::time::Instant::now() < deadline,
                    "fixture startup did not finish"
                );
                thread::sleep(std::time::Duration::from_millis(5));
            }
            // The actual pinned transport and startup channel have completed;
            // only desktop result adoption is delayed by this test harness.
            fs::write(
                &policy,
                match change {
                    "malformed" => "[meta\ninvalid=true",
                    "server-deny" => DENY_LOCAL,
                    _ => PROCESS,
                },
            )
            .unwrap();
            let response = DialResponse(Arc::new(Mutex::new(Some(Ok(connected)))));
            let reviewed = workspace.ssh_dialed(owner, id, response.clone());
            if change == "server-deny" {
                drop(reviewed);
                assert!(workspace.pending_ssh(owner).is_none());
            } else {
                let _ = review_widgets(reviewed);
                assert!(matches!(
                    workspace.guarded_ssh_form_key(owner),
                    Some(FormKey::Isolation(_))
                ));
            }
            assert!(response.0.lock().unwrap().is_none());
            assert!(cancellation.is_cancelled());
            assert_eq!(workspace.sessions.len(), session_count);
            assert_eq!(workspace.windows[&main].tabs.len(), tabs);
            assert!(workspace.sftp.is_empty());
            let result = server.join().unwrap();
            let log = String::from_utf8_lossy(&result.stderr);
            assert!(log.contains("Accepted publickey"), "{log}");
            assert!(result.status.success(), "{log}");
            eprintln!(
                "post-transport policy review: sftp={sftp}, change={change}, sshd={}",
                result.status
            );
        }
    }
}

#[test]
#[ignore = "requires OpenSSH sshd and ssh-keygen and a local account"]
fn completed_live_saved_connections_recheck_folder_and_route_changes() {
    let Some(root) =
        installed_fixture("completed_live_saved_connections_recheck_folder_and_route_changes")
    else {
        return;
    };
    let policy = root.join("installed/policy/kortty-policy.toml");
    for sftp in [false, true] {
        for change in [
            "folder",
            "route",
            "unreadable-profile",
            "default",
            "unreadable-default",
        ] {
            let _ = fs::remove_file(&policy);
            let settings = crate::profile::window_settings_path().unwrap();
            fs::create_dir_all(settings.parent().unwrap()).unwrap();
            fs::write(&settings, "{}").unwrap();
            let ssh = crate::ssh_worker::OpenSshFixture::new();
            let mut request = ssh.request(ssh.directory().join("client"));
            request.isolation = IsolationLevel::None;
            let (old_workspace, _, _, mut store, folder, saved) = saved_review_workspace(0, true);
            drop(old_workspace);
            let mut connection = store.get(saved).unwrap().clone();
            connection.login.endpoint = request.target.endpoint.clone();
            connection.login.auth = crate::connection_store::Auth::KeyFile {
                path: ssh.directory().join("client"),
                passphrase: None,
            };
            store
                .save_in_group(connection.clone(), Some(&folder))
                .unwrap();
            let mut workspace = Workspace::default();
            let (main, _) = workspace.open_window(false);
            drop(workspace.show_saved_ssh(main, connection.clone(), sftp));
            let owner = if sftp {
                let pending = workspace
                    .windows
                    .get_mut(&main)
                    .unwrap()
                    .pending_ssh
                    .take()
                    .unwrap();
                let owner = window::Id::unique();
                workspace.sftp_logins.insert(owner, pending);
                owner
            } else {
                main
            };
            let session_count = workspace.sessions.len();
            let tabs = workspace.windows[&main].tabs.len();
            drop(workspace.connect_ssh(owner));
            let Stage::Dialing {
                id, _cancellation, ..
            } = &workspace.pending_ssh(owner).unwrap().stage
            else {
                panic!("expected the reviewed fixture dial");
            };
            let id = *id;
            let cancellation = _cancellation.0.clone();
            let (events, _messages) = async_channel::bounded(4);
            let prompt = challenge::Forwarder {
                events,
                window: owner,
                dial: id,
                cancellation: cancellation.clone(),
                rounds: Arc::default(),
                secrets: None,
            };
            let ready = ssh.directory().join("startup-ready");
            let script = ssh.directory().join("startup.sh");
            fs::write(
                &script,
                format!(
                    "printf ready > \"{}\"\nexec {}\n",
                    ready.display(),
                    if sftp {
                        "/usr/libexec/sftp-server"
                    } else {
                        "/bin/cat"
                    },
                ),
            )
            .unwrap();
            let server = ssh.serve_with_extra(
                "host",
                &format!(
                    "PermitUserRC no\nForceCommand /bin/sh \"{}\"\n",
                    script.display()
                ),
            );
            let connected = dial_direct(
                request,
                sftp,
                &prompt,
                ssh.pinned_trust(),
                kortty_ssh::WindowSize {
                    columns: 80,
                    rows: 24,
                    pixel_width: 0,
                    pixel_height: 0,
                },
            )
            .unwrap();
            // Wait for the remote process, not just channel acceptance. Closing
            // a macOS fixture PTY before its child opens the slave can leave
            // sshd-session blocked in open(2), outside the test process group.
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while !ready.exists() {
                assert!(
                    std::time::Instant::now() < deadline,
                    "fixture startup did not finish"
                );
                thread::sleep(std::time::Duration::from_millis(5));
            }
            // The actual pinned transport and startup channel have completed;
            // only desktop result adoption is delayed by this test harness.
            let path = crate::profile::connections_path().unwrap();
            let before = fs::read(&path).unwrap();
            match change {
                "folder" => store
                    .set_group_isolation(&folder, None, Some(IsolationLevel::Process))
                    .unwrap(),
                "route" => {
                    connection.login.endpoint.port = if connection.login.endpoint.port < u16::MAX {
                        connection.login.endpoint.port + 1
                    } else {
                        1
                    };
                    store.save_in_group(connection, Some(&folder)).unwrap();
                }
                "default" => {
                    fs::write(&settings, r#"{"default_session_isolation":"process"}"#).unwrap()
                }
                "unreadable-default" => fs::write(&settings, "{invalid").unwrap(),
                _ => fs::write(&path, "{invalid").unwrap(),
            }
            let response = DialResponse(Arc::new(Mutex::new(Some(Ok(connected)))));
            let reviewed = workspace.ssh_dialed(owner, id, response.clone());
            if !matches!(change, "folder" | "default") {
                drop(reviewed);
                assert!(workspace.pending_ssh(owner).is_none());
            } else {
                let _ = review_widgets(reviewed);
                assert!(matches!(
                    workspace.guarded_ssh_form_key(owner),
                    Some(FormKey::Isolation(_))
                ));
            }
            fs::write(&path, before).unwrap();
            fs::remove_file(settings).unwrap();
            assert!(response.0.lock().unwrap().is_none());
            assert!(cancellation.is_cancelled());
            assert_eq!(workspace.sessions.len(), session_count);
            assert_eq!(workspace.windows[&main].tabs.len(), tabs);
            assert!(workspace.sftp.is_empty());
            let result = server.join().unwrap();
            let log = String::from_utf8_lossy(&result.stderr);
            assert!(log.contains("Accepted publickey"), "{log}");
            assert!(result.status.success(), "{log}");
            eprintln!(
                "post-transport saved review: sftp={sftp}, change={change}, sshd={}",
                result.status
            );
        }
    }
}

#[test]
fn refreshed_isolation_reviews_reject_old_connect_and_edit_events() {
    let Some(root) =
        installed_fixture("refreshed_isolation_reviews_reject_old_connect_and_edit_events")
    else {
        return;
    };
    let policy = root.join("installed/policy/kortty-policy.toml");
    for malformed in [false, true] {
        let _ = fs::remove_file(&policy);
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.show_shell_ssh(owner, None, false);
        enter_form(&mut workspace, owner, 2222);
        let old = workspace.guarded_ssh_form_key(owner);
        assert_eq!(old, None);
        fs::write(
            &policy,
            if malformed {
                "[meta\nbroken=true"
            } else {
                PROCESS
            },
        )
        .unwrap();
        let first = workspace.update_ssh(form_message(owner, old, ssh_dialog::Message::Connect));
        let _ = review_widgets(first);
        let reviewed = workspace.guarded_ssh_form_key(owner);
        assert!(matches!(reviewed, Some(FormKey::Isolation(_))));

        let stale = workspace.update_ssh(form_message(owner, old, ssh_dialog::Message::Connect));
        assert!(iced_runtime::task::into_stream(stale).is_none());
        let _ = workspace.update_ssh(form_message(
            owner,
            old,
            ssh_dialog::Message::Target(LoginMessage::Host("stale.invalid".into())),
        ));
        let Stage::Form(form) = &workspace.pending_ssh(owner).unwrap().stage else {
            panic!("old events must leave the renewed review open");
        };
        assert_eq!(form.target_endpoint().unwrap().host, "127.0.0.1");
        assert!(form.can_connect());

        if malformed {
            fs::write(&policy, PROCESS).unwrap();
            let retry =
                workspace.update_ssh(form_message(owner, reviewed, ssh_dialog::Message::Connect));
            let _ = review_widgets(retry);
            assert_ne!(workspace.guarded_ssh_form_key(owner), reviewed);
            let old_retry =
                workspace.update_ssh(form_message(owner, reviewed, ssh_dialog::Message::Connect));
            assert!(iced_runtime::task::into_stream(old_retry).is_none());
        }
        let current = workspace.guarded_ssh_form_key(owner);
        let approved =
            workspace.update_ssh(form_message(owner, current, ssh_dialog::Message::Connect));
        assert!(iced_runtime::task::into_stream(approved).is_some());
        assert!(matches!(
            &workspace.pending_ssh(owner).unwrap().stage,
            Stage::Dialing { target, .. } if target.isolation == IsolationLevel::Process
        ));
    }
}

#[test]
fn policy_review_focus_stays_visible_after_minimum_changes_and_error_notices() {
    use iced::advanced::widget::{Operation, operation};
    use iced::{Font, Rectangle, Renderer, Size, Vector};
    use iced_runtime::{UserInterface, user_interface::Cache};

    let Some(root) = installed_fixture(
        "policy_review_focus_stays_visible_after_minimum_changes_and_error_notices",
    ) else {
        return;
    };
    #[derive(Default)]
    struct Probe {
        focused: Vec<(Option<iced::widget::Id>, Rectangle)>,
        viewports: Vec<(Rectangle, Vector)>,
    }
    impl Operation for Probe {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn focusable(
            &mut self,
            id: Option<&iced::widget::Id>,
            bounds: Rectangle,
            state: &mut dyn operation::Focusable,
        ) {
            if state.is_focused() {
                self.focused.push((id.cloned(), bounds));
            }
        }
        fn scrollable(
            &mut self,
            _: Option<&iced::widget::Id>,
            bounds: Rectangle,
            _: Rectangle,
            translation: Vector,
            _: &mut dyn operation::Scrollable,
        ) {
            self.viewports.push((bounds, translation));
        }
    }
    let policy = root.join("installed/policy/kortty-policy.toml");
    for size in [Size::new(1000.0, 640.0), Size::new(640.0, 400.0)] {
        for malformed in [false, true] {
            let _ = fs::remove_file(&policy);
            let mut workspace = Workspace::default();
            let (owner, _) = workspace.open_window(false);
            let _ = workspace.show_shell_ssh(owner, None, false);
            enter_form(&mut workspace, owner, 2222);
            let Stage::Form(form) = &workspace.pending_ssh(owner).unwrap().stage else {
                panic!("expected a login form");
            };
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let mut ui =
                UserInterface::build(workspace.view(owner), size, Cache::default(), &mut renderer);
            crate::settings_search::test_input::apply(
                &mut ui,
                &renderer,
                form.focus_isolation()
                    .map(move |message| wrap(Message::Form(owner, message))),
            );
            let mut isolation = Probe::default();
            ui.operate(&renderer, &mut isolation);
            assert_eq!(isolation.focused.len(), 1);
            crate::settings_search::test_input::apply(
                &mut ui,
                &renderer,
                form.focus_next(false)
                    .chain(form.focus_next(false))
                    .map(move |message| wrap(Message::Form(owner, message))),
            );
            let mut connect = Probe::default();
            ui.operate(&renderer, &mut connect);
            assert_eq!(connect.focused.len(), 1);
            assert_ne!(connect.focused[0].0, isolation.focused[0].0);
            let cache = ui.into_cache();
            fs::write(
                &policy,
                if malformed {
                    "[meta\nmalformed=true"
                } else {
                    PROCESS
                },
            )
            .unwrap();
            let review = workspace.connect_ssh(owner);
            assert!(matches!(
                workspace.pending_ssh(owner).unwrap().stage,
                Stage::Form(_)
            ));
            let operations = review_widgets(review);
            let mut ui = UserInterface::build(workspace.view(owner), size, cache, &mut renderer);
            for mut operation in operations {
                loop {
                    ui.operate(&renderer, operation.as_mut());
                    let operation::Outcome::Chain(next) = operation.finish() else {
                        break;
                    };
                    operation = next;
                }
            }
            let mut refreshed = Probe::default();
            ui.operate(&renderer, &mut refreshed);
            assert_eq!(refreshed.focused.len(), 1);
            let expected = if malformed { &connect } else { &isolation };
            assert_eq!(refreshed.focused[0].0, expected.focused[0].0);
            assert_eq!(refreshed.viewports.len(), 1);
            let (viewport, translation) = refreshed.viewports[0];
            let row = refreshed.focused[0].1;
            assert!(row.y >= viewport.y + translation.y - 1.0);
            assert!(row.y + row.height <= viewport.y + viewport.height + translation.y + 1.0);
        }
    }
}
