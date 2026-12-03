use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use iced::futures::{StreamExt, executor::block_on};
use iced_runtime::{Action, task};

use super::*;

const HOME_MARKER: &str = "KORTTY_ISOLATION_RECONNECT_TEST_HOME";

pub(super) fn fixture_profile(test: &str) -> Option<PathBuf> {
    let Some(home) = std::env::var_os(HOME_MARKER).map(PathBuf::from) else {
        let scratch = tempfile::Builder::new()
            .prefix("kortty-isolation-reconnect-home-")
            .tempdir()
            .unwrap();
        let home = scratch.path();
        #[cfg(unix)]
        let home = home.canonicalize().unwrap();
        let home = home.as_os_str();
        let run = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", test, "--nocapture"])
            .env(HOME_MARKER, home)
            .env("HOME", home)
            .env("XDG_CONFIG_HOME", home)
            .env("LOCALAPPDATA", home)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&run.stdout);
        assert!(
            run.status.success() && stdout.contains("1 passed"),
            "{stdout}\n{}",
            String::from_utf8_lossy(&run.stderr)
        );
        return None;
    };
    let root = crate::profile::root().unwrap();
    assert!(
        home.file_name().is_some_and(|name| name
            .to_string_lossy()
            .starts_with("kortty-isolation-reconnect-home-"))
            && root.starts_with(&home)
            && !root.exists(),
        "reconnect fixture requires a fresh private profile"
    );
    Some(root)
}

pub(super) fn catalog(
    directory: &Path,
    endpoint: &LoginTarget,
    jump: Option<&LoginTarget>,
) -> teamwork::Catalog {
    let jump = jump.map_or_else(String::new, |jump| {
        format!(
            "<jumpServer><enabled>true</enabled><host>{}</host><port>{}</port><username>{}</username></jumpServer>",
            jump.host, jump.port, jump.username
        )
    });
    let path = directory.join("shared.xml");
    fs::write(&path, format!(
        r#"<connections schemaVersion="2"><connection id="shared-isolation-fixture">
          <name>Shared isolation fixture</name><host>{}</host><port>{}</port><username>{}</username>
          <group>Fixtures</group><terminalEmulationType>{}</terminalEmulationType><isolationMode>none</isolationMode>{jump}
        </connection></connections>"#,
        endpoint.host, endpoint.port, endpoint.username, PROFILE.term_name()
    )).unwrap();
    let settings = teamwork::Settings {
        sources: vec![teamwork::Source {
            location: path.to_str().unwrap().into(),
            enabled: true,
            kind: teamwork::SourceKind::File,
            check_interval_minutes: teamwork::DEFAULT_CHECK_INTERVAL_MINUTES,
        }],
        ..Default::default()
    };
    teamwork::Catalog::default().refreshed(&settings.active_sources(true, &[]).unwrap())
}

pub(super) fn enter_teamwork_key(
    workspace: &mut Workspace,
    owner: window::Id,
    client: &Path,
    jump: bool,
) {
    let key = workspace.guarded_ssh_form_key(owner);
    assert!(matches!(
        key,
        Some(FormKey::Teamwork(_) | FormKey::Reconnect(_))
    ));
    for edit in [
        LoginMessage::Authentication(ssh_dialog::Method::PrivateKey),
        LoginMessage::KeyFile(client.to_str().unwrap().into()),
    ] {
        let edit = if jump {
            ssh_dialog::Message::Jump(edit)
        } else {
            ssh_dialog::Message::Target(edit)
        };
        let _ = workspace.update_ssh(form_message(owner, key, edit));
    }
}

pub(super) fn finish_wire_attempt(
    workspace: &mut Workspace,
    owner: window::Id,
    dial: Task<WorkspaceMessage>,
    level: IsolationLevel,
) {
    let Stage::Dialing { target, .. } =
        &workspace.pending_ssh(owner).expect("expected login").stage
    else {
        panic!(
            "expected a wire dial at {level}: {:?}",
            workspace.windows[&owner].notice
        );
    };
    assert_eq!(target.isolation, level);
    let mut actions = task::into_stream(dial).unwrap();
    let Some(Action::Output(WorkspaceMessage::Ssh(Message::Dialed(window, id, response)))) =
        block_on(actions.next())
    else {
        panic!("expected a native dial response");
    };
    assert_eq!(window, owner);
    {
        let result = response.0.lock().unwrap();
        match result.as_ref().unwrap() {
            Ok(connection) => assert_eq!(
                matches!(connection, Connected::Worker(_)),
                level >= IsolationLevel::Process
            ),
            Err(error) => panic!("native SSH dial failed: {error}"),
        }
    }
    let _ = workspace.update_ssh(Message::Dialed(window, id, response));
}

pub(super) fn wait_for_output(session: &Session, marker: &str) {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        let frame = session.frame();
        if frame
            .screen
            .cells
            .iter()
            .map(|cell| cell.text.as_str())
            .collect::<String>()
            .contains(marker)
        {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "no marker from live SSH session: {:?}",
            frame.status
        );
        thread::sleep(Duration::from_millis(10));
    }
}
