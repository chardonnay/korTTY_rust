use kortty_ssh::ConnectOptions;

use super::*;
use crate::connection_store::protocol::{Kind, Profile as SavedProfile};
use crate::connection_window::form::{Edit, LoginEdit};
use crate::connection_window::local::Edit as Local;
use crate::ssh_dialog::StartupField;

#[test]
fn mixed_protocol_tag_search_folder_counts_and_library_actions_share_saved_profiles() {
    use crate::connection_store::{LocalProfile, TelnetProfile, protocol::EditorSettings};
    use crate::connection_window::tree_context::{Message as Context, Page};

    let directory = Profile::new();
    let mut store = Store::open(directory.path()).unwrap();
    let group = store.create_group(None, "Mixed").unwrap();
    let ssh = store
        .save_in_group(connection("Remote", ""), Some(&group))
        .unwrap();
    let telnet = store
        .save_protocol(
            None,
            SavedProfile::Telnet(Box::new(TelnetProfile {
                id: 0,
                name: "Console".into(),
                host: "127.0.0.1".into(),
                port: 2323,
                emulation: "xterm-256color".into(),
                startup: Default::default(),
            })),
            Vec::new(),
            Some(&group),
            Some(EditorSettings {
                command_timestamps: Some(true),
                ..Default::default()
            }),
        )
        .unwrap();
    let local = store
        .save_local_in_group(
            LocalProfile {
                id: 0,
                name: "Shell".into(),
                shell: Default::default(),
                command: None,
                working_directory: None,
                isolation: Default::default(),
                shell_integration: false,
                emulation: "xterm-256color".into(),
                terminal_effect: None,
                terminal: Default::default(),
            },
            Some(&group),
        )
        .unwrap();
    assert_eq!(
        store.profile_ids().collect::<Vec<_>>(),
        [ssh, telnet, local]
    );
    let mut manager = ConnectionWindow::open(directory.path()).unwrap();
    assert_eq!(manager.folder_profile_count(&group), 3);
    let _ = manager.update(Message::Scope(Scope::Group(group.clone())));
    manager.set_open_counts(OpenCounts {
        saved: BTreeMap::from([(telnet, 1), (local, 2)]),
        ..Default::default()
    });
    let _ = manager.update(Message::Select(ssh));
    manager.set_modifiers(Modifiers::COMMAND);
    let _ = manager.update(Message::SelectTelnet(telnet));
    manager.set_modifiers(Modifiers::empty());
    assert_eq!(manager.selected_profile_ids(), [ssh, telnet]);
    let sources = manager.overview_sources().unwrap();
    assert_eq!(
        sources.selected,
        [ssh, telnet].map(overview::OverviewId::Saved)
    );
    assert_eq!(
        sources.all,
        [ssh, telnet, local].map(overview::OverviewId::Saved)
    );
    assert_eq!(
        manager.export_connections_sources().unwrap().1,
        [ssh, telnet]
    );
    assert!(manager.connect_selection().is_none());
    let _ = manager.update(Message::OpenTreeContext(
        RowKey::Telnet(telnet),
        Point::ORIGIN,
    ));
    let _ = manager.update(Message::TreeContext(Context::Activate(Page::Root, 5)));
    let _ = manager.update(Message::TreeContext(Context::Tag("Bench".into())));
    complete_persisted(&mut manager, Message::TreeContext(Context::SaveTag));
    assert_eq!(manager.profile_tag(ssh), Some("Bench"));
    assert_eq!(manager.profile_tag(telnet), Some("Bench"));
    let _ = manager.update(Message::Select(ssh));
    let _ = manager.update(Message::OpenTreeContext(
        RowKey::Connection(ssh),
        Point::ORIGIN,
    ));
    complete_persisted(
        &mut manager,
        Message::TreeContext(Context::Activate(Page::Root, 7)),
    );
    assert_eq!(manager.profile_tag(ssh), Some(""));
    let _ = manager.update(Message::SelectLocal(local));
    let _ = manager.update(Message::OpenTreeContext(
        RowKey::Local(local),
        Point::ORIGIN,
    ));
    let _ = manager.update(Message::TreeContext(Context::Activate(Page::Root, 4)));
    let _ = manager.update(Message::TreeContext(Context::Tag("Bench".into())));
    complete_persisted(&mut manager, Message::TreeContext(Context::SaveTag));
    assert_eq!(manager.profile_tag(local), Some("Bench"));
    assert_eq!(
        manager
            .store
            .editor_settings(telnet)
            .unwrap()
            .command_timestamps,
        Some(true)
    );
    assert_eq!(manager.store.search_telnet("B*ch").count(), 1);
    assert_eq!(manager.store.search_local("bench").count(), 1);
    let _ = manager.update(Message::Scope(Scope::Tag("bench".into())));
    assert_eq!(
        manager.visible_row_keys(),
        [RowKey::Telnet(telnet), RowKey::Local(local)]
    );
    let _ = manager.update(Message::Scope(Scope::Open));
    assert_eq!(
        manager.visible_row_keys(),
        [RowKey::Telnet(telnet), RowKey::Local(local)]
    );

    let _ = manager.update(Message::SelectTelnet(telnet));
    let _ = manager.update(Message::Delete);
    assert_eq!(manager.confirming_delete, [telnet]);
    let mut other = Store::open(directory.path()).unwrap();
    other.set_connection_tags(&[telnet], "Changed").unwrap();
    manager.update_store(other);
    assert!(manager.confirming_delete.is_empty());
    let _ = manager.update(Message::Scope(Scope::Tag("bench".into())));
    assert_eq!(manager.visible_row_keys(), [RowKey::Local(local)]);
    assert_eq!(
        manager.library_tags().collect::<Vec<_>>(),
        ["Changed", "Bench"]
    );
}

#[test]
fn connection_editor_persists_telnet_startup_without_altering_retained_ssh_options() {
    let directory = Profile::new();
    let mut store = Store::open(directory.path()).unwrap();
    let mut ssh = connection("Shared profile", "");
    ssh.startup = ConnectOptions::new(21, 3).unwrap();
    let id = store.save(ssh).unwrap();
    let mut manager = ConnectionWindow::open(directory.path()).unwrap();
    let _ = manager.update(Message::Select(id));
    let _ = manager.update(Message::EditSelected);
    let _ = manager.update(Message::Protocol(Kind::Telnet));
    for edit in [
        Edit::TelnetHost("127.0.0.1".into()),
        Edit::TelnetPort("2323".into()),
        Edit::Startup(StartupField::Timeout, "6".into()),
        Edit::Startup(StartupField::Attempts, "2".into()),
    ] {
        let _ = manager.update(Message::Edit(edit));
    }
    complete_persisted(&mut manager, Message::Save);

    let store = Store::open(directory.path()).unwrap();
    let telnet = store.telnet(id).unwrap();
    assert_eq!(telnet.port, 2323);
    assert_eq!(
        (telnet.startup.seconds(), telnet.startup.attempts()),
        (6, 2)
    );
    let [SavedProfile::Ssh(retained)] = store.retained_protocols(id) else {
        panic!("expected the original SSH profile");
    };
    assert_eq!(
        (retained.startup.seconds(), retained.startup.attempts()),
        (21, 3)
    );
}

#[test]
fn new_connection_can_switch_before_entering_a_host_and_cancel_without_writing() {
    let directory = Profile::new();
    let mut manager = ConnectionWindow::open(directory.path()).unwrap();
    let _ = manager.update(Message::New);
    let _ = manager.update(Message::Edit(Edit::Name("Local draft".into())));
    let _ = manager.update(Message::Protocol(Kind::Local));
    assert!(matches!(
        manager.draft.as_ref().unwrap().prepared().unwrap().selected,
        SavedProfile::Local(_)
    ));
    let _ = manager.update(Message::Local(Local::Custom(true)));
    let _ = manager.update(Message::Local(Local::Program("echo".into())));
    let _ = manager.update(Message::Protocol(Kind::Ssh));
    assert!(manager.draft.as_ref().unwrap().prepared().is_err());
    let _ = manager.update(Message::Protocol(Kind::Local));
    assert_eq!(edited_local(&manager).command, Some(vec!["echo".into()]));
    let _ = manager.update(Message::CancelEdit);
    assert!(
        Store::open(directory.path())
            .unwrap()
            .local_profiles()
            .is_empty()
    );
}

#[test]
fn one_editor_saves_all_protocols_with_stable_identity_and_retained_settings() {
    let directory = Profile::new();
    let mut store = Store::open(directory.path()).unwrap();
    let mut original = connection("Protocol fixture", "retained tag");
    original.terminal.encoding = Some(kortty_terminal::TextEncoding::Latin1);
    original.window_geometry = Some(crate::connection_store::WindowGeometry {
        width: 900,
        ..Default::default()
    });
    let id = store.save(original).unwrap();
    let mut manager = ConnectionWindow::open(directory.path()).unwrap();
    let _ = manager.update(Message::Select(id));
    let _ = manager.update(Message::EditSelected);
    let _ = manager.update(Message::Protocol(Kind::Local));
    let _ = manager.update(Message::Local(Local::Custom(true)));
    let _ = manager.update(Message::Local(Local::Program("echo".into())));
    let _ = manager.update(Message::Local(Local::AddArgument));
    let _ = manager.update(Message::Local(Local::Argument(0, " exact value ".into())));
    complete_persisted(&mut manager, Message::Save);
    let local = manager.store.local(id).unwrap();
    assert_eq!(
        local.terminal.encoding,
        Some(kortty_terminal::TextEncoding::Latin1)
    );
    assert!(manager.store.get(id).is_none());
    assert_eq!(manager.store.retained_protocols(id).len(), 1);

    let mut manager = ConnectionWindow::open(directory.path()).unwrap();
    let _ = manager.update(Message::SelectLocal(id));
    let _ = manager.update(Message::EditSelected);
    let _ = manager.update(Message::Protocol(Kind::Serial));
    let _ = manager.update(Message::Serial(crate::serial_dialog::Message::Device(
        "COM24".into(),
    )));
    let _ = manager.update(Message::Serial(crate::serial_dialog::Message::Baud(
        "19200".into(),
    )));
    complete_persisted(&mut manager, Message::Save);
    assert_eq!(
        manager
            .store
            .serial(id)
            .unwrap()
            .connection
            .settings
            .baud_rate,
        19200
    );

    let mut manager = ConnectionWindow::open(directory.path()).unwrap();
    let _ = manager.update(Message::SelectSerial(id));
    let _ = manager.update(Message::EditSelected);
    let _ = manager.update(Message::Protocol(Kind::Ssh));
    let _ = manager.update(Message::Edit(Edit::Name("Renamed protocol fixture".into())));
    complete_persisted(&mut manager, Message::Save);
    let ssh = manager.store.get(id).unwrap();
    assert_eq!(ssh.name, "Renamed protocol fixture");
    assert_eq!(ssh.tag, "retained tag");
    assert_eq!(ssh.window_geometry.as_ref().unwrap().width, 900);
    assert_eq!(
        ssh.terminal.encoding,
        Some(kortty_terminal::TextEncoding::Latin1)
    );
    let _ = manager.update(Message::EditSelected);
    let _ = manager.update(Message::Protocol(Kind::Local));
    assert_eq!(
        edited_local(&manager).command,
        Some(vec!["echo".into(), " exact value ".into()])
    );
    let _ = manager.update(Message::CancelEdit);
}

#[test]
fn protocol_editor_rejects_a_changed_source_revision() {
    let directory = Profile::new();
    let mut store = Store::open(directory.path()).unwrap();
    let id = store.save(connection("First", "")).unwrap();
    let mut manager = ConnectionWindow::open(directory.path()).unwrap();
    let _ = manager.update(Message::Select(id));
    let _ = manager.update(Message::EditSelected);
    let _ = manager.update(Message::Protocol(Kind::Local));
    let mut changed = store.get(id).unwrap().clone();
    changed.name = "External".into();
    store.save(changed).unwrap();
    manager.update_store(store.clone());
    assert!(manager.draft_conflict);
    assert!(iced_runtime::task::into_stream(manager.update(Message::Save)).is_none());
    assert_eq!(
        Store::open(directory.path()).unwrap().get(id).unwrap().name,
        "External"
    );
}

#[test]
fn incomplete_inactive_ssh_edits_are_not_silently_discarded() {
    let directory = Profile::new();
    let mut manager = ConnectionWindow::open(directory.path()).unwrap();
    let _ = manager.update(Message::New);
    let _ = manager.update(Message::Edit(Edit::Name("Draft".into())));
    let _ = manager.update(Message::Edit(Edit::Login(
        false,
        LoginEdit::Host("bad host".into()),
    )));
    let _ = manager.update(Message::Protocol(Kind::Local));
    assert!(
        manager
            .draft
            .as_ref()
            .unwrap()
            .prepared()
            .unwrap_err()
            .contains("SSH")
    );
    let _ = manager.update(Message::Protocol(Kind::Ssh));
    let _ = manager.update(Message::Edit(Edit::Login(
        false,
        LoginEdit::Host("fixed.example".into()),
    )));
    let _ = manager.update(Message::Protocol(Kind::Local));
    assert!(manager.draft.as_ref().unwrap().prepared().is_ok());
}

#[test]
fn switching_to_local_preserves_an_explicit_isolation_level() {
    let directory = Profile::new();
    let mut store = Store::open(directory.path()).unwrap();
    let mut ssh = connection("Isolated", "");
    ssh.isolation = IsolationLevel::Sandbox;
    ssh.inherit_isolation = false;
    let id = store.save(ssh).unwrap();
    let mut manager = ConnectionWindow::open(directory.path()).unwrap();
    let _ = manager.update(Message::Select(id));
    let _ = manager.update(Message::EditSelected);
    let _ = manager.update(Message::Protocol(Kind::Local));
    assert_eq!(
        edited_local(&manager).isolation,
        crate::session_security::LocalIsolation::Sandbox
    );
}

#[test]
fn shell_selector_retains_custom_arguments_and_inactive_callbacks_are_ignored() {
    let directory = Profile::new();
    let mut store = Store::open(directory.path()).unwrap();
    let id = store.save(connection("Protocol controls", "")).unwrap();
    let mut manager = ConnectionWindow::open(directory.path()).unwrap();
    let _ = manager.update(Message::Select(id));
    let _ = manager.update(Message::EditSelected);
    let _ = manager.update(Message::Protocol(Kind::Local));
    let _ = manager.update(Message::Local(Local::SelectShell(None)));
    let _ = manager.update(Message::Local(Local::Program("echo".into())));
    let _ = manager.update(Message::Local(Local::AddArgument));
    let _ = manager.update(Message::Local(Local::Argument(
        0,
        " retained argument ".into(),
    )));
    let _ = manager.update(Message::Local(Local::SelectShell(Some(
        kortty_pty::LocalShell::Bash,
    ))));
    assert_eq!(edited_local(&manager).shell, kortty_pty::LocalShell::Bash);
    assert!(edited_local(&manager).command.is_none());
    let _ = manager.update(Message::Local(Local::SelectShell(None)));
    let expected = vec!["echo".to_owned(), " retained argument ".to_owned()];
    assert_eq!(edited_local(&manager).command, Some(expected.clone()));
    let _ = manager.update(Message::Protocol(Kind::Ssh));
    let _ = manager.update(Message::Local(Local::Program("discarded callback".into())));
    let _ = manager.update(Message::Serial(crate::serial_dialog::Message::Baud(
        "38400".into(),
    )));
    let _ = manager.update(Message::Protocol(Kind::Local));
    assert_eq!(edited_local(&manager).command, Some(expected));
    let _ = manager.update(Message::Protocol(Kind::Serial));
    let _ = manager.update(Message::Serial(crate::serial_dialog::Message::Device(
        "COM24".into(),
    )));
    assert_eq!(edited_serial(&manager).connection.settings.baud_rate, 9600);
}

#[test]
fn opening_protocol_selectors_does_not_mark_a_new_draft_changed() {
    let directory = Profile::new();
    let mut manager = ConnectionWindow::open(directory.path()).unwrap();
    let _ = manager.update(Message::NewLocal);
    let _ = manager.update(Message::Local(Local::Focus(iced::widget::Id::unique())));
    assert!(!manager.draft.as_ref().unwrap().changed);
    let _ = manager.update(Message::CancelEdit);
    let _ = manager.update(Message::NewSerial);
    let _ = manager.update(Message::Serial(crate::serial_dialog::Message::Focus(
        iced::widget::Id::unique(),
    )));
    assert!(!manager.draft.as_ref().unwrap().changed);
    let _ = manager.update(Message::CancelEdit);
    assert!(manager.store.local_profiles().is_empty());
    assert!(manager.store.serial_profiles().is_empty());
}
