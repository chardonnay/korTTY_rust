//! A scheduled shared route rechecks the locally authenticated bastion as well as its target.

use super::*;

const TEST_NAME: &str = "workspace::scheduler_access::firing::tests::openssh::teamwork::jump::openssh_teamwork_agent_binds_both_hops_and_the_local_jump_login";
const RECEIPT: &str = "reviewed-teamwork-jump-marker";

#[test]
#[ignore = "requires two private OpenSSH endpoints, ssh-keygen and a local account"]
fn openssh_teamwork_agent_binds_both_hops_and_the_local_jump_login() {
    let Some(home) = std::env::var_os(SSH_HOME_MARKER).map(PathBuf::from) else {
        run_private_child(TEST_NAME, 65);
        return;
    };
    let root = profile::root().unwrap();
    assert!(home.is_dir() && root.starts_with(&home) && !root.exists());
    std::fs::create_dir_all(&root).unwrap();
    let target_ssh = OpenSshFixture::new();
    let jump_ssh = OpenSshFixture::new();
    let local_target = save_pinned_target(&target_ssh, None, None);
    let local_jump = save_pinned_target(&jump_ssh, None, None);
    let target = share_jump(&root, &local_target, &local_jump);
    assert_eq!(target.jump.as_ref(), Some(&local_jump.target));
    check_jump_changes(&target, &local_jump, &jump_ssh);
    let directory = target_ssh.directory().canonicalize().unwrap();
    let marker = directory.join(RECEIPT);
    let (model, _) = test_support::listener();
    let jobs = profile::jobs_path().unwrap();
    let (mut workspace, view) = approved_workspace(
        &root,
        &jobs,
        &model,
        std::slice::from_ref(&target),
        &directory,
        FixtureJob::agent(None),
    );
    let commands = [format!("printf 'reviewed-through-jump\\n' >> {RECEIPT}")];
    let start = workspace.update_scheduler(view, SchedulerMessage::Run(false));
    let deadline = Instant::now() + Duration::from_secs(40);
    let ticket = generate_commands(
        &mut workspace,
        start,
        &model,
        target.id,
        &directory,
        &commands,
        deadline,
    );
    assert_proposal(&workspace, &ticket, &commands);
    assert_no_connection(&model);
    assert!(!marker.exists());
    select(&mut workspace, view, &ticket);
    let jump_server = jump_ssh.serve_with_extra("host", "LogLevel DEBUG2\n");
    let (done, result) = execute_commands(
        &mut workspace,
        view,
        &ticket,
        &target_ssh,
        None,
        &marker,
        deadline,
    );
    assert_eq!(done.units(), 0);
    assert_eq!(result.completion.outcome, RunOutcome::Success);
    assert_eq!(
        std::fs::read_to_string(&marker).unwrap(),
        "reviewed-through-jump\n"
    );
    wait_until(deadline, || jump_server.is_finished());
    let output = jump_server.join().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let log = String::from_utf8_lossy(&output.stderr);
    assert_eq!(log.matches("Accepted publickey for ").count(), 1, "{log}");
    assert!(
        log.contains("direct-tcpip"),
        "the reviewed route did not forward through its jump host: {log}"
    );
    reject_stale_swarm_ticket(&mut workspace, view, &ticket);
    assert_finished(&jobs, &ticket, RunOutcome::Success, 1);
    assert_no_connection(&model);
}

fn check_jump_changes(target: &ConnectionRef, jump: &ConnectionRef, fixture: &OpenSshFixture) {
    let mut store = ConnectionStore::open(profile::connections_path().unwrap()).unwrap();
    let trust = crate::ssh_connection::trust_store().unwrap();
    let captured = agent::Target::capture_saved(target, &store, &trust).unwrap();
    assert_eq!(captured.pins.len(), 2);
    for login in std::iter::once(&target.target).chain(target.jump.iter()) {
        let endpoint = Endpoint::new(&login.host, login.port).unwrap();
        let (_, pin) = trust
            .selected_pins(std::slice::from_ref(&endpoint))
            .unwrap()
            .pop()
            .unwrap();
        assert!(trust.remove_pin(&endpoint, &pin).unwrap());
        assert!(agent::Target::capture_saved(target, &store, &trust).is_err());
        trust.remember(&endpoint, &pin).unwrap();
    }
    let original = store.get(jump.id).unwrap().clone();
    let mut changed = original.clone();
    changed.login.auth = Auth::KeyFile {
        path: fixture.directory().join("rotated"),
        passphrase: None,
    };
    store.save(changed).unwrap();
    assert!(agent::Target::capture_saved(target, &store, &trust).is_err());
    store.save(original.clone()).unwrap();
    let mut duplicate = original;
    duplicate.id = 0;
    duplicate.name = "Ambiguous local jump login".into();
    let id = store.save(duplicate).unwrap();
    assert!(agent::Target::capture_saved(target, &store, &trust).is_err());
    store.delete(id).unwrap();
    assert!(
        agent::Target::capture_saved(target, &store, &trust)
            .is_ok_and(|current| current == captured)
    );
}
