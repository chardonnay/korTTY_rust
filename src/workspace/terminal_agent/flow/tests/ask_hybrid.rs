use std::io::{ErrorKind, Write as _};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

use super::*;
use crate::local_ai::test_support::{accept, fixture_http_response, listener, request};
use crate::terminal_view::Selection;
use crate::workspace::ai_quota;
use request_review::Message as Ask;

const PROFILE_ROOT: &str = "KORTTY_INTERACTIVE_ASK_SKILLS_TEST_ROOT";
const TEST_NAME: &str = "workspace::terminal_agent::flow::tests::ask_hybrid::interactive_ask_classifies_reviewed_skills_and_sends_the_approved_messages";
const LOCAL_GUIDANCE: &str = "Read the disk inventory before forming advice.";
const CLASSIFIED_GUIDANCE: &str = "Use the reviewed recovery checklist.";
const PINNED_GUIDANCE: &str = "Keep this connection on the audited filesystem.";
const GOAL: &str = "Inspect disk usage. API_KEY=private-ask-goal";
const CONTEXT: &str = "APP_PASSWORD=private-selection";

fn with_skills(root: &std::path::Path, model: &TcpListener) -> Fixture {
    let endpoint = model.local_addr().unwrap().to_string();
    let mut fixture = Fixture::with_endpoint(false, false, &endpoint);
    let config: Configuration = serde_json::from_value(json!({
        "profiles": {"profiles": [{
            "id": 1, "name": "Ask fixture", "model": "fixture:local", "endpoint": endpoint,
            "max_output_tokens": 8192, "usage_budget": {"token_limit": 3000}
        }], "default": 1, "last_id": 1},
        "skills": {"last_id": 54, "skills": {
            "51": {"name": "Disk", "tags": ["disk"], "target": "AGENT", "enabled": true, "content": LOCAL_GUIDANCE},
            "52": {"name": "Recovery", "target": "BOTH", "enabled": true, "content": CLASSIFIED_GUIDANCE},
            "53": {"name": "Chat only", "target": "CHAT", "enabled": true, "content": "Chat fixture body"},
            "54": {"name": "Audited connection", "target": "CONNECTION", "enabled": true, "content": PINNED_GUIDANCE}
        }}
    })).unwrap();
    config
        .save_fixture_at(root, &Configuration::default())
        .unwrap();
    fixture
        .workspace
        .set_test_ai_configuration(Configuration::load_fixture_from(root).unwrap());

    let pane = fixture
        .workspace
        .sessions
        .get_mut(&fixture.session)
        .unwrap();
    let mut saved = pane.saved_local.clone().unwrap();
    saved.id = 0;
    saved.terminal.ai_skills = vec![54];
    let mut store = Store::open(crate::profile::connections_path().unwrap()).unwrap();
    let local = store.save_local(saved).unwrap();
    pane.saved_local = store.local(local).cloned();
    let mut terminal = kortty_terminal::Terminal::new(80, 1);
    terminal.advance(CONTEXT.as_bytes());
    pane.frame = selection_test_frame(terminal.snapshot());
    Arc::get_mut(&mut pane.frame).unwrap().status = SessionStatus::Running;
    pane.selection = Some(Selection::from_cells((0, 0), (0, 79)));
    fixture.workspace.refresh_saved_terminal_preferences(&store);
    fixture
}

fn dispatch(fixture: &mut Fixture, id: window::Id, message: Message) {
    let task = fixture.send(id, message);
    finish_agent_task(fixture, task);
}

fn reply(socket: &mut std::io::BufReader<std::net::TcpStream>, content: &str) {
    let body = json!({
        "choices": [{"message": {"content": content}, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 9, "completion_tokens": 4}
    })
    .to_string();
    socket
        .get_mut()
        .write_all(fixture_http_response("200 OK", "", &body).as_bytes())
        .unwrap();
}

fn no_request(model: &TcpListener) {
    assert!(matches!(model.accept(), Err(error) if error.kind() == ErrorKind::WouldBlock));
}

#[cfg(unix)]
#[test]
fn ask_selected_file_uses_the_live_local_directory_and_rechecks_the_reviewed_bytes() {
    use std::time::{Duration, Instant};

    let (model, _) = listener();
    let mut fixture =
        Fixture::with_endpoint(false, false, &model.local_addr().unwrap().to_string());
    let root = fixture.profile.0.canonicalize().unwrap();
    let file = root.join("project notes.txt");
    std::fs::write(
        &file,
        "First line\nAPI_KEY=fixture-file-secret\nLast line\n",
    )
    .unwrap();
    let session = Session::start_local(
        GridSize::default(),
        kortty_terminal::TerminalProfile::Xterm,
        kortty_pty::LaunchOptions {
            working_directory: Some(root.clone()),
            ..Default::default()
        },
        true,
        None,
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !session.local_shell_running() {
        assert!(Instant::now() < deadline, "the fixture shell did not start");
        std::thread::sleep(Duration::from_millis(10));
    }
    // A verified directory alone can precede completion of interactive shell startup.
    // Wait for a command result before testing attachment resolution at the live prompt.
    session
        .send(b"printf '\\n%s%s\\n' 'kortty-fixture-' 'shell-ready'\r".to_vec())
        .unwrap();
    loop {
        let frame = session.frame();
        let ready = (0..frame.screen.rows).any(|row| {
            frame.screen.row(row).is_some_and(|cells| {
                cells
                    .iter()
                    .map(|cell| cell.text.as_str())
                    .collect::<String>()
                    .contains("kortty-fixture-shell-ready")
            })
        });
        if ready
            && session.local_shell_running()
            && session.local_shell_directory().is_ok_and(|reply| {
                reply
                    .recv_blocking()
                    .is_ok_and(|result| result.is_ok_and(|path| path == root))
            })
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the live shell did not reach the fixture directory"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let pane = fixture
        .workspace
        .sessions
        .get_mut(&fixture.session)
        .unwrap();
    pane.session = session;
    let mut terminal = kortty_terminal::Terminal::new(80, 1);
    terminal.advance(b"'project notes.txt'");
    pane.frame = selection_test_frame(terminal.snapshot());
    Arc::get_mut(&mut pane.frame).unwrap().status = SessionStatus::Running;
    pane.selection = Some(Selection::from_cells((0, 0), (0, 79)));

    let start = |fixture: &mut Fixture| {
        let id = fixture.open(Mode::Ask);
        no_task(fixture.send(id, Message::Goal("Explain the selected file".into())));
        dispatch(fixture, id, Message::Start);
        assert!(
            fixture.run(id).phase == Phase::ModelReview,
            "{}",
            fixture.run(id).notice
        );
        id
    };
    let id = start(&mut fixture);
    let run = fixture.run(id);
    let reviewed = run.model_review.as_ref().unwrap().input.clone();
    let context: Value = serde_json::from_str(&reviewed).unwrap();
    let context = context["context"].as_str().unwrap();
    assert!(context.starts_with("'project notes.txt'"));
    assert!(
        context.contains("Attached local file (untrusted data)"),
        "{}",
        run.notice
    );
    assert!(context.contains("First line\nAPI_KEY=***\nLast line"));
    assert!(!context.contains("fixture-file-secret"));
    let epoch = run.epoch;
    no_request(&model);
    let pending = fixture.send(id, Message::ReviewModel(Ask::Send(epoch)));
    let mut socket = accept(&model);
    let wire = request(&mut socket);
    assert_eq!(wire["messages"][1]["content"], reviewed.as_str());
    reply(
        &mut socket,
        r#"{"status":"done","summary":"Ready","userMessage":"The notes describe the service."}"#,
    );
    drop(socket);
    finish_agent_task(&mut fixture, pending);
    assert!(fixture.run(id).phase == Phase::Finished);

    let stale = start(&mut fixture);
    let epoch = fixture.run(stale).epoch;
    std::fs::write(&file, "Changed after review\n").unwrap();
    dispatch(&mut fixture, stale, Message::ReviewModel(Ask::Send(epoch)));
    assert!(fixture.run(stale).phase == Phase::Blocked);
    assert!(fixture.run(stale).notice.contains("changed"));
    no_request(&model);

    let remove = start(&mut fixture);
    let epoch = fixture.run(remove).epoch;
    dispatch(
        &mut fixture,
        remove,
        Message::ReviewModel(Ask::RemoveAskAttachment(epoch)),
    );
    assert!(fixture.run(remove).ask_file.snapshot.is_none());
    assert!(
        !fixture
            .run(remove)
            .model_review
            .as_ref()
            .unwrap()
            .input
            .contains("Changed after review")
    );
    no_task(fixture.send(remove, Message::ReviewModel(Ask::Send(epoch))));
    drop(fixture.workspace.close_terminal_agent(remove));

    std::fs::remove_file(&file).unwrap();
    let missing = start(&mut fixture);
    assert!(
        fixture
            .run(missing)
            .notice
            .contains("Selected file skipped")
    );
    assert!(
        fixture
            .run(missing)
            .model_review
            .as_ref()
            .unwrap()
            .input
            .contains("project notes.txt")
    );
    no_request(&model);
    let _ = fixture.workspace.sessions[&fixture.session]
        .session
        .stop()
        .recv_blocking();
}

fn complete_chat(workspace: &mut Workspace, first: Task<Desktop>) {
    use iced::futures::{StreamExt as _, executor::block_on};

    let mut tasks = vec![first];
    while let Some(task) = tasks.pop() {
        if let Some(mut stream) = iced_runtime::task::into_stream(task) {
            while let Some(action) = block_on(stream.next()) {
                if let iced_runtime::Action::Output(message) = action
                    && matches!(message, Desktop::TerminalAi(..) | Desktop::SavedChats(..))
                {
                    tasks.push(workspace.update(message));
                }
            }
        }
    }
}

#[test]
fn ask_follow_up_keeps_the_original_tab_and_sends_only_reviewed_context() {
    use crate::workspace::{terminal_ai, tool_tabs};
    let (model, _) = listener();
    let mut fixture =
        Fixture::with_endpoint(false, false, &model.local_addr().unwrap().to_string());
    let source = fixture.session;
    let owner = fixture.owner;
    let root = fixture.profile.0.canonicalize().unwrap();
    let pane = fixture.workspace.sessions.get_mut(&source).unwrap();
    let mut terminal = kortty_terminal::Terminal::new(80, 1);
    terminal.advance(CONTEXT.as_bytes());
    pane.frame = selection_test_frame(terminal.snapshot());
    Arc::get_mut(&mut pane.frame).unwrap().status = SessionStatus::Running;
    pane.selection = Some(Selection::from_cells((0, 0), (0, 79)));

    let id = fixture.open(Mode::Ask);
    let original = fixture.workspace.active_hosted_tab(owner).unwrap();
    assert_eq!(original.instance, id);
    assert_eq!(fixture.workspace.hosted_tool_title(&original), "Ask Agent");
    no_task(fixture.send(id, Message::Goal(GOAL.into())));
    dispatch(&mut fixture, id, Message::Start);
    let epoch = fixture.run(id).epoch;
    no_request(&model);
    let first = fixture.send(id, Message::ReviewModel(Ask::Send(epoch)));
    let mut socket = accept(&model);
    let wire = request(&mut socket).to_string();
    assert!(wire.contains("APP_PASSWORD=***") && !wire.contains("private-selection"));
    reply(
        &mut socket,
        r#"{"status":"done","summary":"Done","userMessage":"Inspect the service record."}"#,
    );
    drop(socket);
    finish_agent_task(&mut fixture, first);
    assert!(fixture.run(id).phase == Phase::Finished);

    fixture
        .workspace
        .sessions
        .get_mut(&source)
        .unwrap()
        .selection = None;
    let epoch = fixture.run(id).epoch;
    no_task(fixture.send(id, Message::ChatFollowUp(epoch, "Which record?".into())));
    drop(fixture.send(id, Message::ContinueInChat(epoch)));
    let chat = fixture.workspace.active_hosted_tab(owner).unwrap();
    assert_eq!(chat.id, original.id);
    assert_eq!(chat.instance, original.instance);
    assert_eq!(chat.kind, tool_tabs::Kind::AiChat);
    assert_eq!(fixture.workspace.hosted_tool_title(&chat), "Ask Agent");
    assert!(fixture.workspace.hosted_tool_view(&chat).is_some());
    assert!(!fixture.workspace.terminal_agents.runs.contains_key(&id));
    no_task(fixture.send(id, Message::ContinueInChat(epoch)));
    no_request(&model);

    let review = fixture
        .workspace
        .update_terminal_ai(id, terminal_ai::Message::Review);
    complete_chat(&mut fixture.workspace, review);
    no_request(&model);
    let send = fixture
        .workspace
        .update_terminal_ai(id, terminal_ai::Message::Send);
    let mut socket = accept(&model);
    let wire = request(&mut socket);
    assert_eq!(
        wire["messages"][2]["content"],
        "Inspect the service record."
    );
    assert_eq!(wire["messages"][3]["content"], "Which record?");
    let first = wire["messages"][1]["content"].as_str().unwrap();
    assert!(
        first.contains("APP_PASSWORD=***") && first.contains("Inspect disk usage. API_KEY=***")
    );
    assert!(!wire.to_string().contains("private-selection"));
    assert!(!wire.to_string().contains("private-ask-goal"));
    reply(&mut socket, "Use the local record.");
    drop(socket);
    complete_chat(&mut fixture.workspace, send);
    assert!(
        !root
            .join(crate::workspace::saved_chats::backup::CHAT_DIRECTORY)
            .exists()
    );

    fixture
        .workspace
        .sessions
        .get_mut(&source)
        .unwrap()
        .stream_generation += 1;
    no_task(
        fixture
            .workspace
            .update_terminal_ai(id, terminal_ai::Message::Review),
    );
    no_task(
        fixture
            .workspace
            .update_terminal_ai(id, terminal_ai::Message::Send),
    );
    no_request(&model);
}

#[test]
fn ask_without_terminal_context_can_be_saved_reopened_and_continued() {
    use crate::workspace::{saved_chats, terminal_ai, tool_tabs};

    let (model, _) = listener();
    let mut fixture =
        Fixture::with_endpoint(false, false, &model.local_addr().unwrap().to_string());
    let root = fixture.profile.0.canonicalize().unwrap();
    let id = fixture.open(Mode::Ask);
    let question = "Explain the fixture";
    let answer = "The fixture is ready.";
    no_task(fixture.send(id, Message::Goal(question.into())));
    dispatch(&mut fixture, id, Message::Start);
    let epoch = fixture.run(id).epoch;
    no_request(&model);
    let task = fixture.send(id, Message::ReviewModel(Ask::Send(epoch)));
    let mut socket = accept(&model);
    let wire = request(&mut socket);
    let prompt: Value =
        serde_json::from_str(wire["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(prompt["goal"], question);
    assert_eq!(prompt["context"], "");
    reply(
        &mut socket,
        &json!({"status":"done","summary":"Complete","userMessage":answer}).to_string(),
    );
    drop(socket);
    finish_agent_task(&mut fixture, task);
    assert!(fixture.run(id).phase == Phase::Finished);
    let epoch = fixture.run(id).epoch;
    drop(fixture.send(id, Message::ContinueInChat(epoch)));
    assert_eq!(
        fixture
            .workspace
            .active_hosted_tab(fixture.owner)
            .unwrap()
            .kind,
        tool_tabs::Kind::AiChat
    );
    let directory = root.join(saved_chats::backup::CHAT_DIRECTORY);
    assert!(!directory.exists());
    let _ = fixture
        .workspace
        .update_terminal_ai(id, terminal_ai::Message::Save);
    let task = fixture
        .workspace
        .update_terminal_ai(id, terminal_ai::Message::ConfirmSave);
    complete_chat(&mut fixture.workspace, task);
    let records = std::fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 1);
    let saved_id = records[0].file_stem().unwrap().to_str().unwrap();
    let saved = saved_chats::store::load_by_id(&root, saved_id).unwrap();
    assert_eq!(saved.summary.title, question);
    assert_eq!(saved.turns.len(), 1);
    assert_eq!(saved.turns[0].question(), question);
    assert_eq!(saved.turns[0].answer(), answer);
    assert_eq!(saved.turns[0].context(), None);
    assert!(saved.attachment.is_none());
    no_request(&model);

    let mut restarted = Workspace::default();
    restarted.window_settings.open_tool_windows_as_tabs = true;
    restarted.set_test_ai_configuration(Configuration::load_fixture_from(&root).unwrap());
    let (owner, _) = restarted.open_window(false);
    let task = restarted.install_saved_chats(owner, root.clone());
    complete_chat(&mut restarted, task);
    let browser = restarted
        .hosted_tool_in(owner, tool_tabs::Kind::SavedChats)
        .unwrap();
    let _ = restarted.update_saved_chats(browser, saved_chats::Message::Select(saved_id.into()));
    let task = restarted.update_saved_chats(browser, saved_chats::Message::OpenSelected);
    complete_chat(&mut restarted, task);
    let chat = restarted
        .hosted_tool_in(owner, tool_tabs::Kind::AiChat)
        .unwrap();
    assert_eq!(restarted.terminal_chat_title(chat), question);
    let follow_up = "What comes next?";
    let question_edit = iced::widget::text_editor::Action::Edit(
        iced::widget::text_editor::Edit::Paste(Arc::new(follow_up.into())),
    );
    let _ = restarted.update_terminal_ai(chat, terminal_ai::Message::Question(question_edit));
    let task = restarted.update_terminal_ai(chat, terminal_ai::Message::Review);
    complete_chat(&mut restarted, task);
    no_request(&model);
    let task = restarted.update_terminal_ai(chat, terminal_ai::Message::Send);
    let mut socket = accept(&model);
    let wire = request(&mut socket);
    assert_eq!(wire["messages"][1]["content"], question);
    assert_eq!(wire["messages"][2]["content"], answer);
    assert_eq!(wire["messages"][3]["content"], follow_up);
    reply(&mut socket, "Continue with the fixture.");
    drop(socket);
    complete_chat(&mut restarted, task);
    let latest = saved_chats::store::load_by_id(&root, saved_id).unwrap();
    assert_eq!(latest.turns.len(), 2);
    assert_eq!(latest.turns[0].context(), None);
    assert_eq!(latest.turns[1].question(), follow_up);
    assert_eq!(latest.turns[1].answer(), "Continue with the fixture.");
    no_request(&model);
}

#[test]
fn interactive_ask_classifies_reviewed_skills_and_sends_the_approved_messages() {
    let Some(root) = std::env::var_os(PROFILE_ROOT).map(PathBuf::from) else {
        let scratch = Profile::new();
        let root = scratch.0.canonicalize().unwrap().join("ask-profile");
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST_NAME, "--nocapture"])
            .env("HOME", &root)
            .env(PROFILE_ROOT, root)
            .output()
            .unwrap();
        let output = String::from_utf8_lossy(&child.stdout);
        assert!(
            child.status.success() && output.contains("1 passed"),
            "{output}\n{}",
            String::from_utf8_lossy(&child.stderr)
        );
        return;
    };
    std::fs::create_dir(&root).unwrap();
    crate::profile::set_runtime_root(root.clone());
    assert_eq!(crate::profile::root().unwrap(), root);
    let (model, _) = listener();
    let mut fixture = with_skills(&root, &model);
    let memory = crate::private_files::Directory::open(&root.join("memory"), true).unwrap();
    memory
        .publish_copy("MEMORY.md", b"Use the saved maintenance window.\n")
        .unwrap();
    #[cfg(target_os = "macos")]
    let reference_dir = {
        use sha2::Digest;

        let directory = crate::private_files::Directory::open(&root, false).unwrap();
        let source = b"Read the approved reference before continuing.\n";
        directory.publish_copy("Approved.md", source).unwrap();
        let registry = json!({"version": 1, "entries": [{
            "id": "terminal-review-fixture", "path": root.join("Approved.md"), "root": root,
            "tool": "OTHER", "connectionId": null, "active": true,
            "approvedSha256": format!("{:x}", sha2::Sha256::digest(source)),
            "approvedAt": "2026-11-22T00:00:00Z", "status": "ok", "reason": ""
        }]});
        memory
            .publish_copy("external.json", registry.to_string().as_bytes())
            .unwrap();
        directory
    };
    let skill_statistics = root.join("stats/skill-usage.json");
    let usage = local_ai::UsageAccount::new(
        root,
        1,
        local_ai::UsageBudget {
            token_limit: Some(3000),
            ..Default::default()
        },
    )
    .unwrap();
    let id = fixture.open(Mode::Ask);
    no_task(fixture.send(id, Message::Goal(GOAL.into())));
    dispatch(&mut fixture, id, Message::Start);
    let run = fixture.run(id);
    assert!(run.phase == Phase::ModelReview);
    assert_eq!(run.context, "APP_PASSWORD=***");
    let local_epoch = run.epoch;
    let review = run.model_review.as_ref().unwrap();
    assert!(review.system.contains(LOCAL_GUIDANCE) && review.system.contains(PINNED_GUIDANCE));
    assert!(review.system.contains("Use the saved maintenance window."));
    #[cfg(target_os = "macos")]
    {
        assert!(
            review
                .system
                .contains("Read the approved reference before continuing.")
        );
    }
    assert!(run.presentation.sent_context.is_none());
    assert!(
        review
            .quota
            .label()
            .unwrap()
            .contains("0 of 3000 tokens reported")
    );
    assert_eq!(usage.snapshot().unwrap().counts.requests, 0);
    no_request(&model);

    dispatch(
        &mut fixture,
        id,
        Message::ReviewModel(Ask::ReviewSkills(local_epoch)),
    );
    let classifier_epoch = fixture.run(id).epoch;
    assert_ne!(local_epoch, classifier_epoch);
    no_task(fixture.send(id, Message::ReviewModel(Ask::Send(local_epoch))));
    no_task(fixture.send(id, Message::ReviewModel(Ask::Send(classifier_epoch))));
    no_request(&model);
    let classification = fixture.send(id, Message::ReviewModel(Ask::Classify(classifier_epoch)));
    let mut socket = accept(&model);
    let wire = request(&mut socket);
    assert_eq!(wire["max_tokens"], 128);
    let payload: Value =
        serde_json::from_str(wire["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(payload["target"], "AGENT");
    assert_eq!(
        payload["requestContext"],
        json!({
            "question":"Inspect disk usage. API_KEY=***", "terminalSelection":"APP_PASSWORD=***"
        })
    );
    let candidate_ids: Vec<_> = payload["skills"]
        .as_array()
        .unwrap()
        .iter()
        .map(|skill| skill["id"].as_str().unwrap())
        .collect();
    assert_eq!(candidate_ids, ["51", "52"]);
    let encoded = wire.to_string();
    for private in [
        "private-ask-goal",
        "private-selection",
        LOCAL_GUIDANCE,
        CLASSIFIED_GUIDANCE,
        PINNED_GUIDANCE,
    ] {
        assert!(!encoded.contains(private));
    }
    reply(&mut socket, r#"{"skillIds":["52","54"]}"#);
    drop(socket);
    finish_agent_task(&mut fixture, classification);

    let run = fixture.run(id);
    assert!(run.phase == Phase::ModelReview);
    assert!(run.presentation.sent_context.is_none());
    let approval = run.epoch;
    assert_ne!(approval, classifier_epoch);
    let review = run.model_review.as_ref().unwrap();
    let system = review.system.to_string();
    let input = review.input.to_string();
    assert!(system.contains(CLASSIFIED_GUIDANCE) && system.contains(PINNED_GUIDANCE));
    assert!(!system.contains(LOCAL_GUIDANCE));
    let input_estimate = ai_quota::estimate_input([system.as_str(), input.as_str()]);
    let quota = review.quota.label().unwrap();
    assert!(quota.contains("13 of 3000 tokens reported"));
    assert!(quota.contains(&format!(
        "about {input_estimate} input tokens and up to 2048 output tokens"
    )));
    assert_eq!(usage.snapshot().unwrap().counts.requests, 1);
    crate::ai_manager::flush_skill_statistics_for_tests();
    assert!(!skill_statistics.exists());
    no_task(fixture.send(id, Message::ReviewModel(Ask::Send(classifier_epoch))));
    no_request(&model);

    let pending = fixture.send(id, Message::ReviewModel(Ask::Send(approval)));
    let mut socket = accept(&model);
    let wire = request(&mut socket);
    assert_eq!(wire["max_tokens"], 2048);
    assert_eq!(wire["messages"][0]["content"], system);
    assert_eq!(wire["messages"][1]["content"], input);
    let input: Value = serde_json::from_str(&input).unwrap();
    assert_eq!(input["goal"], "Inspect disk usage. API_KEY=***");
    assert_eq!(input["context"], "APP_PASSWORD=***");
    reply(
        &mut socket,
        r#"{"status":"done","summary":"Done","userMessage":"The fixture answered."}"#,
    );
    drop(socket);
    finish_agent_task(&mut fixture, pending);
    assert!(fixture.run(id).phase == Phase::Finished);
    let sent = fixture.run(id).presentation.sent_context.as_ref().unwrap();
    assert!(sent.summary().contains("1 memory entry · 2 skills"));
    #[cfg(target_os = "macos")]
    assert!(sent.summary().contains("2 skills · 1 file"));
    no_task(fixture.send(
        id,
        Message::Design(design::Message::SentContext(
            sent_context::Surface::Terminal,
            true,
        )),
    ));
    assert_eq!(
        fixture.run(id).presentation.sent_context_open,
        Some(sent_context::Surface::Terminal)
    );
    let snapshot = usage.snapshot().unwrap();
    assert_eq!(
        (
            snapshot.counts.requests,
            snapshot.in_flight,
            snapshot.reserved_output
        ),
        (2, 0, 0)
    );
    crate::ai_manager::flush_skill_statistics_for_tests();
    let recorded = std::fs::read_to_string(&skill_statistics).unwrap();
    let statistics: Value = serde_json::from_str(&recorded).unwrap();
    let skills = statistics["skills"].as_object().unwrap();
    assert_eq!(
        skills.keys().map(String::as_str).collect::<Vec<_>>(),
        ["52", "54"]
    );
    for (id, automatic, pinned) in [("52", 1, 0), ("54", 0, 1)] {
        let daily = skills[id]["daily"].as_object().unwrap();
        assert_eq!(daily.len(), 1);
        let bucket = daily.values().next().unwrap();
        assert_eq!(bucket["automatic"], automatic);
        assert_eq!(bucket["pinned"], pinned);
        assert_eq!(bucket["surfaces"]["agent"], 1);
    }
    assert!(!recorded.contains(CLASSIFIED_GUIDANCE));
    assert!(!recorded.contains(PINNED_GUIDANCE));
    no_request(&model);

    #[cfg(target_os = "macos")]
    {
        let changed = fixture.open(Mode::Ask);
        no_task(fixture.send(changed, Message::Goal(GOAL.into())));
        dispatch(&mut fixture, changed, Message::Start);
        let epoch = fixture.run(changed).epoch;
        reference_dir
            .replace_file("Approved.md", b"Different content.\n")
            .unwrap();
        dispatch(
            &mut fixture,
            changed,
            Message::ReviewModel(Ask::Send(epoch)),
        );
        assert!(fixture.run(changed).phase == Phase::Blocked);
        assert!(fixture.run(changed).presentation.sent_context.is_none());
        no_request(&model);
    }

    let stale = fixture.open(Mode::Ask);
    no_task(fixture.send(stale, Message::Goal(GOAL.into())));
    dispatch(&mut fixture, stale, Message::Start);
    assert!(fixture.run(stale).phase == Phase::ModelReview);
    let stale_epoch = fixture.run(stale).epoch;
    let local = fixture.workspace.sessions[&fixture.session]
        .saved_local
        .as_ref()
        .unwrap()
        .id;
    let mut store = Store::open(crate::profile::connections_path().unwrap()).unwrap();
    let mut saved = store.local(local).unwrap().clone();
    saved.terminal.ai_skills.clear();
    store.save_local(saved).unwrap();
    dispatch(
        &mut fixture,
        stale,
        Message::ReviewModel(Ask::Send(stale_epoch)),
    );
    assert!(fixture.run(stale).phase == Phase::Blocked);
    assert!(fixture.run(stale).presentation.sent_context.is_none());
    assert!(
        fixture
            .run(stale)
            .notice
            .contains("saved skill assignments changed")
    );
    assert_eq!(usage.snapshot().unwrap().counts.requests, 2);
    no_request(&model);

    fixture.workspace.refresh_saved_terminal_preferences(&store);
    let removed = fixture.open(Mode::Ask);
    no_task(fixture.send(removed, Message::Goal(GOAL.into())));
    dispatch(&mut fixture, removed, Message::Start);
    assert!(fixture.run(removed).phase == Phase::ModelReview);
    let removed_epoch = fixture.run(removed).epoch;
    store.delete(local).unwrap();
    dispatch(
        &mut fixture,
        removed,
        Message::ReviewModel(Ask::Send(removed_epoch)),
    );
    assert!(fixture.run(removed).phase == Phase::Blocked);
    assert_eq!(usage.snapshot().unwrap().counts.requests, 2);
    crate::ai_manager::flush_skill_statistics_for_tests();
    assert_eq!(std::fs::read_to_string(skill_statistics).unwrap(), recorded);
    no_request(&model);
}
