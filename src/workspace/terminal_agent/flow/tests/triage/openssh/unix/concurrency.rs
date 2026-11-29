use super::*;

#[test]
#[ignore = "requires OpenSSH sshd and ssh-keygen and a local account"]
fn live_ssh_run_ask_and_planning_keep_separate_reviews_after_worker_contention() {
    let _serial = exclusive_run();
    let (model, _) = listener();
    let mut fixture =
        Fixture::with_endpoint(false, false, &model.local_addr().unwrap().to_string());
    fixture
        .workspace
        .window_settings
        .terminal_notifications
        .ai_runs = false;
    let ssh = OpenSshFixture::new();
    let root = ssh.directory().canonicalize().unwrap();
    let receipt = root.join("reviewed-exec");
    let server = start_shell(&ssh, &root, &root, &receipt);
    attach_shell(&mut fixture, &ssh, &root);

    let run = fixture.open(Mode::Run);
    let ask = fixture.open(Mode::Ask);
    let plan = fixture.open(Mode::Plan);
    for (id, goal) in [
        (run, "Run inventory"),
        (ask, "Ask inventory"),
        (plan, "Plan inventory"),
    ] {
        no_task(fixture.send(id, Message::Goal(goal.into())));
        let start = fixture.send(id, Message::Start);
        finish_agent_task(&mut fixture, start);
        assert_eq!(fixture.run(id).binding.session(), Some(fixture.session));
    }
    assert!(fixture.run(run).phase == Phase::ProbeApproval);
    assert!(fixture.run(plan).phase == Phase::ProbeApproval);
    assert!(fixture.run(ask).phase == Phase::ModelReview);
    let ask_epoch = fixture.run(ask).epoch;
    let wire = |id| {
        engine::wrap_ssh_command(
            root.to_str().unwrap(),
            fixture.run(id).reviewed_command().unwrap().1,
        )
        .unwrap()
    };
    let run_wire = wire(run);
    let both_wires = format!("{run_wire}\n{}\n", wire(plan));
    assert!(!receipt.exists());
    assert_idle(&model);

    let dispatch = fixture.send(run, Message::Approve(fixture.run(run).epoch));
    assert!(fixture.run(run).phase == Phase::Probe);
    let stale_probe = fixture.run(plan).epoch;
    let busy = fixture.send(plan, Message::Approve(stale_probe));
    finish_agent_task(&mut fixture, busy);
    assert!(fixture.run(plan).phase == Phase::ProbeApproval);
    assert!(fixture.run(plan).notice.contains("Another Agent command"));
    let fresh_probe = fixture.run(plan).epoch;
    assert_ne!(fresh_probe, stale_probe);
    assert_eq!(fixture.run(ask).epoch, ask_epoch);
    finish_agent_task(&mut fixture, dispatch);
    assert_eq!(
        fs::read_to_string(&receipt).unwrap(),
        format!("{run_wire}\n")
    );
    no_task(fixture.send(plan, Message::Approve(stale_probe)));
    assert_eq!(fixture.run(plan).epoch, fresh_probe);
    assert!(!fixture.run(plan).probe_reviewed);
    assert_idle(&model);

    let dispatch = fixture.send(plan, Message::Approve(fresh_probe));
    finish_agent_task(&mut fixture, dispatch);
    assert!(
        fixture.run(plan).phase == Phase::ModelReview,
        "{}",
        fixture.run(plan).notice
    );
    assert_eq!(
        fixture
            .run(plan)
            .model_review
            .as_ref()
            .unwrap()
            .plan_stage(),
        Some(Stage::Questions)
    );
    assert_eq!(fs::read_to_string(&receipt).unwrap(), both_wires);
    let skip = fixture.send(
        run,
        Message::ReviewModel(request_review::Message::SkipTriage(fixture.run(run).epoch)),
    );
    finish_agent_task(&mut fixture, skip);
    for id in [run, ask, plan] {
        assert!(
            fixture.run(id).phase == Phase::ModelReview,
            "{}",
            fixture.run(id).notice
        );
    }
    let reviewed_plan = fixture
        .run(plan)
        .model_review
        .as_ref()
        .unwrap()
        .input
        .clone();
    let reviewed_ask = fixture
        .run(ask)
        .model_review
        .as_ref()
        .unwrap()
        .input
        .clone();
    let reviewed_run = fixture
        .run(run)
        .model_review
        .as_ref()
        .unwrap()
        .input
        .clone();
    assert_idle(&model);

    // Two approved requests occupy the provider workers while Planning retains its review.
    let (_, run_send) = approve_model(&mut fixture, run, &model);
    assert!(
        fixture.run(run).phase == Phase::Thinking,
        "{}",
        fixture.run(run).notice
    );
    let mut run_socket = accept(&model);
    assert_eq!(
        request(&mut run_socket)["messages"][1]["content"],
        reviewed_run
    );
    assert_eq!(fixture.run(ask).epoch, ask_epoch);
    assert!(fixture.run(plan).phase == Phase::ModelReview);
    let (_, ask_send) = approve_model(&mut fixture, ask, &model);
    assert!(
        fixture.run(ask).phase == Phase::Thinking,
        "{}",
        fixture.run(ask).notice
    );
    let mut ask_socket = accept(&model);
    assert_eq!(
        request(&mut ask_socket)["messages"][1]["content"],
        reviewed_ask
    );
    let (stale_model, busy) = approve_model(&mut fixture, plan, &model);
    finish_agent_task(&mut fixture, busy);
    assert!(fixture.run(plan).phase == Phase::ModelReview);
    assert!(fixture.run(plan).notice.contains("AI workers are busy"));
    let fresh_model = fixture.run(plan).epoch;
    assert_ne!(fresh_model, stale_model);
    assert_eq!(
        fixture.run(plan).model_review.as_ref().unwrap().input,
        reviewed_plan
    );
    assert_idle(&model);

    let complete = |socket: &mut std::io::BufReader<std::net::TcpStream>, answer: &str| {
        let reply = json!({"status":"done", "summary":answer, "userMessage":answer});
        socket
            .get_mut()
            .write_all(
                crate::local_ai::test_support::fixture_response("200 OK", "", &reply.to_string())
                    .as_bytes(),
            )
            .unwrap();
    };
    complete(&mut run_socket, "Run complete");
    drop(run_socket);
    finish_agent_task(&mut fixture, run_send);
    assert!(
        fixture.run(run).phase == Phase::Finished,
        "{}",
        fixture.run(run).notice
    );
    assert!(fixture.run(ask).phase == Phase::Thinking);
    assert_idle(&model);
    no_task(fixture.send(
        plan,
        Message::ReviewModel(request_review::Message::Send(stale_model)),
    ));
    assert_eq!(fixture.run(plan).epoch, fresh_model);
    assert_idle(&model);
    let (_, plan_send) = approve_model(&mut fixture, plan, &model);
    let mut plan_socket = accept(&model);
    assert_eq!(
        request(&mut plan_socket)["messages"][1]["content"],
        reviewed_plan
    );
    let reply = json!({"status":"questions", "summary":"Plan only", "userMessage":"Review scope",
        "questions":[{"id":"scope", "question":"Which scope?", "options":["Current directory", "Subdirectories"], "allowCustomAnswer":false}]});
    plan_socket
        .get_mut()
        .write_all(
            crate::local_ai::test_support::fixture_response("200 OK", "", &reply.to_string())
                .as_bytes(),
        )
        .unwrap();
    drop(plan_socket);
    finish_agent_task(&mut fixture, plan_send);
    assert!(
        fixture.run(plan).phase == Phase::PlanQuestions,
        "{}",
        fixture.run(plan).notice
    );
    complete(&mut ask_socket, "Ask complete");
    drop(ask_socket);
    finish_agent_task(&mut fixture, ask_send);
    assert!(
        fixture.run(ask).phase == Phase::Finished,
        "{}",
        fixture.run(ask).notice
    );
    assert_idle(&model);
    assert_eq!(fs::read_to_string(&receipt).unwrap(), both_wires);
    println!(
        "Live SSH: three modes on one pane; two separately approved probes; three separately approved model requests; stale shell and model approvals rejected after worker release."
    );
    let _ = fixture.workspace.sessions[&fixture.session]
        .session
        .stop()
        .recv_blocking();
    drop(fixture);
    let output = server.join().unwrap();
    assert!(String::from_utf8_lossy(&output.stderr).contains("Accepted publickey for "));
}

/// Recheck a changed usage reservation, then explicitly approve its new review.
fn approve_model(
    fixture: &mut Fixture,
    id: window::Id,
    model: &TcpListener,
) -> (u64, Task<Desktop>) {
    let mut epoch = fixture.run(id).epoch;
    let mut task = fixture.send(
        id,
        Message::ReviewModel(request_review::Message::Send(epoch)),
    );
    if fixture.run(id).phase == Phase::ModelReview
        && fixture.run(id).notice == "Review the refreshed quota before sending."
    {
        assert_idle(model);
        finish_agent_task(fixture, task);
        let fresh = fixture.run(id).epoch;
        assert_ne!(epoch, fresh);
        no_task(fixture.send(
            id,
            Message::ReviewModel(request_review::Message::Send(epoch)),
        ));
        assert_idle(model);
        epoch = fresh;
        task = fixture.send(
            id,
            Message::ReviewModel(request_review::Message::Send(epoch)),
        );
    }
    (epoch, task)
}
