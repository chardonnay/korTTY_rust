use iced::advanced::widget::operation::Outcome;
use iced::keyboard::{Key, key::Named};
use iced::{Font, Renderer, Size};
use iced_runtime::accessibility::{
    Action as NativeAction, ActionRequest, Dispatch, NativeFocus, Role, Snapshot, TreeId,
    TreeUpdate,
};
use iced_runtime::{UserInterface, user_interface::Cache};

use super::*;
use crate::workspace::terminal_agent::knowledge_review::Message as KnowledgeMessage;

const HOME: &str = "KORTTY_SCHEDULER_KNOWLEDGE_TEST_HOME";
const INDEX_FIXTURE: &str = "KORTTY_SCHEDULER_KNOWLEDGE_INDEX_FIXTURE";
const TEST: &str = "workspace::scheduler_access::firing::tests::knowledge::scheduler_knowledge_review_keeps_retrieval_and_model_approval_separate";
const QUERY: &str = "Inspect the fixture containing ***";
const TEXT: &str = "The handover is on Tuesday.";
const STORE: &str = "Knowledge store";
const RETRIEVE: &str = "Retrieve reviewed query";
const CANCEL: &str = "Cancel retrieval";

type Ui<'a> = UserInterface<'a, Message, iced::Theme, Renderer>;

fn render<'a>(
    workspace: &'a Workspace,
    id: window::Id,
    cache: Cache,
    renderer: &mut Renderer,
) -> Ui<'a> {
    UserInterface::build(
        workspace.scheduler_view(id).unwrap(),
        Size::new(700.0, 440.0),
        cache,
        renderer,
    )
}

fn tree(ui: &mut Ui<'_>, renderer: &Renderer) -> TreeUpdate {
    let mut snapshot = Snapshot::default();
    ui.operate(renderer, &mut snapshot);
    snapshot.finish("JobScheduler", 1.0)
}

fn assert_focus(ui: &mut Ui<'_>, renderer: &Renderer, name: &str) {
    let tree = tree(ui, renderer);
    assert!(
        tree.nodes.iter().any(|(id, node)| {
            *id == tree.focus
                && node.label() == Some(name)
                && node.bounds().is_some_and(|bounds| bounds.height() > 0.0)
        }),
        "expected visible focus on {name}"
    );
}

fn knowledge_action(
    ui: &mut Ui<'_>,
    renderer: &mut Renderer,
    key: Named,
) -> (String, u64, KnowledgeMessage) {
    let captured = crate::settings_search::test_input::press(ui, renderer, Key::Named(key), None);
    let [Message::Scheduler(_, SchedulerMessage::ProposalKnowledge(preview, revision, message))] =
        captured.as_slice()
    else {
        panic!("expected a separately reviewed knowledge action");
    };
    (preview.clone(), *revision, message.clone())
}

fn response(stream: &mut std::io::BufReader<std::net::TcpStream>) {
    let response = test_support::fixture_http_response("200 OK", "", r#"{"embeddings":[[1,0]]}"#);
    stream.get_mut().write_all(response.as_bytes()).unwrap();
}

fn request(listener: &TcpListener, expected: &str) -> std::io::BufReader<std::net::TcpStream> {
    let mut socket = test_support::accept(listener);
    let body = test_support::wire_request(&mut socket, "POST /api/embed HTTP/1.1");
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["input"], json!([expected]));
    socket
}

#[test]
fn scheduler_knowledge_review_keeps_retrieval_and_model_approval_separate() {
    if std::env::var_os(INDEX_FIXTURE).is_some() {
        let root = profile::root().unwrap().canonicalize().unwrap();
        let scratch = std::env::temp_dir().canonicalize().unwrap();
        assert!(root.starts_with(scratch) && root.ends_with("kortty"));
        let config = Configuration::load_fixture_from(&root).unwrap();
        config
            .autonomous_knowledge(1, &root)
            .pop()
            .unwrap()
            .index_for_test()
            .unwrap();
        return;
    }
    if std::env::var_os(HOME).is_none() {
        let profile = Profile::new();
        let home = profile.0.canonicalize().unwrap();
        let result = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST, "--nocapture"])
            .env(HOME, &home)
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env("LOCALAPPDATA", &home)
            .env("XDG_CONFIG_HOME", &home)
            .output()
            .unwrap();
        assert!(
            result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
            "{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }

    let root = profile::root().unwrap();
    assert!(!root.exists() && root.starts_with(std::env::var_os(HOME).unwrap()));
    std::fs::create_dir_all(&root).unwrap();
    let source = root.join("guide.txt");
    std::fs::write(&source, TEXT).unwrap();
    let (embedding, _) = test_support::listener();
    let (model, _) = test_support::listener();
    let (ssh, _) = test_support::listener();
    let config: Configuration = serde_json::from_value(json!({
        "profiles":{"profiles":[{"id":1,"name":"Fixture model","endpoint":model.local_addr().unwrap().to_string(),
            "model":"fixture"}],"default":1,"last_id":1},
        "local":{"endpoint":embedding.local_addr().unwrap().to_string(),"embedding":"fixture",
            "stores":[{"name":"Fixture reference","sources":[&source],"autonomous_enabled":true}]}
    })).unwrap();
    config
        .save_fixture_at(&root, &Configuration::default())
        .unwrap();
    let config = Configuration::load_fixture_from(&root).unwrap();
    std::thread::scope(|scope| {
        scope.spawn(|| response(&mut request(&embedding, TEXT)));
        config
            .autonomous_knowledge(1, &root)
            .pop()
            .unwrap()
            .index_for_test()
            .unwrap();
    });
    let (reference, vault) = saved_target(ssh.local_addr().unwrap().port());
    let action: SshCommand = serde_json::from_value(json!({
        "connection": reference, "working_directory": "/srv",
        "agent": {"kind":"agent","probe":"per_firing","profile":1,"goal":GOAL}
    }))
    .unwrap();
    let job = Job::new(
        JobId::new("knowledge").unwrap(),
        "Review knowledge fixture",
        action,
    )
    .unwrap()
    .with_enabled(false);
    let jobs = profile::jobs_path().unwrap();
    SchedulerStore::open(&jobs)
        .unwrap()
        .commit_with_actions(&JobGraph::new(vec![job]).unwrap(), &[], &[])
        .unwrap();
    let baseline = std::fs::read(&jobs).unwrap();
    let mut scheduler = SchedulerWindow::open(jobs.clone()).unwrap();
    scheduler.set_execution_allowed(true);
    let view = scheduler.new_view();
    let id = window::Id::unique();
    let mut workspace = Workspace {
        scheduler: Some(scheduler),
        vault: Some(vault),
        ..Workspace::default()
    };
    workspace.scheduler_views.insert(id, view);
    workspace.set_test_ai_configuration(config);
    let _ = workspace.update_scheduler(id, SchedulerMessage::Page(Page::Action));
    let opening = workspace.update_scheduler(id, SchedulerMessage::ReviewAgent);
    let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
    let mut ui = render(&workspace, id, Cache::default(), &mut renderer);
    crate::settings_search::test_input::apply(&mut ui, &renderer, opening);
    let snapshot = tree(&mut ui, &renderer);
    let (picker, _) = snapshot
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some(STORE))
        .unwrap();
    let mut focus = Dispatch::new(ActionRequest {
        target_tree: TreeId::ROOT,
        target_node: *picker,
        action: NativeAction::Focus,
        data: None,
    });
    ui.operate(&renderer, &mut focus);
    let (matched, widget) = focus.finish();
    assert!(matched);
    crate::settings_search::test_input::apply(
        &mut ui,
        &renderer,
        iced_runtime::task::effect(Action::widget(NativeFocus::new(widget.unwrap()))),
    );
    for key in [Named::Space, Named::ArrowDown] {
        assert!(
            crate::settings_search::test_input::press(
                &mut ui,
                &mut renderer,
                Key::Named(key),
                None
            )
            .is_empty()
        );
    }
    let (preview, revision, select) = knowledge_action(&mut ui, &mut renderer, Named::Enter);
    assert!(matches!(select, KnowledgeMessage::Select(1)));
    let cache = ui.into_cache();
    let task = workspace.update_scheduler(
        id,
        SchedulerMessage::ProposalKnowledge(preview, revision, select),
    );
    let mut ui = render(&workspace, id, cache, &mut renderer);
    crate::settings_search::test_input::apply(&mut ui, &renderer, task);
    assert_focus(&mut ui, &renderer, STORE);
    assert_no_connection(&embedding);

    let mut stale_cancel = None;
    let (cache, finished) = loop {
        let focus = workspace.scheduler_views[&id].focus_knowledge_result();
        crate::settings_search::test_input::apply(&mut ui, &renderer, focus);
        assert_focus(&mut ui, &renderer, RETRIEVE);
        let (preview, revision, retrieve) = knowledge_action(&mut ui, &mut renderer, Named::Enter);
        assert!(matches!(retrieve, KnowledgeMessage::Retrieve));
        let cache = ui.into_cache();
        let task = workspace.update_scheduler(
            id,
            SchedulerMessage::ProposalKnowledge(preview, revision, retrieve),
        );
        let mut actions = iced_runtime::task::into_stream(task).unwrap();
        ui = render(&workspace, id, cache, &mut renderer);
        for _ in 0..2 {
            let Some(Action::Widget(mut operation)) = block_on(actions.next()) else {
                panic!("retrieval must focus and reveal Cancel before delivering a result");
            };
            loop {
                ui.operate(&renderer, operation.as_mut());
                let Outcome::Chain(next) = operation.finish() else {
                    break;
                };
                operation = next;
            }
        }
        assert_focus(&mut ui, &renderer, CANCEL);
        let mut socket = request(&embedding, QUERY);
        if let Some(old) = stale_cancel {
            let cache = ui.into_cache();
            let task = workspace.update_scheduler(id, old);
            assert!(iced_runtime::task::into_stream(task).is_none());
            ui = render(&workspace, id, cache, &mut renderer);
            assert_focus(&mut ui, &renderer, CANCEL);
            response(&mut socket);
            let Some(Action::Output(Message::Scheduler(owner, finished))) =
                block_on(actions.next())
            else {
                panic!("the current retrieval must return its excerpts");
            };
            assert_eq!(owner, id);
            break (ui.into_cache(), finished);
        }
        let (preview, revision, cancel) = knowledge_action(&mut ui, &mut renderer, Named::Enter);
        assert!(matches!(cancel, KnowledgeMessage::Cancel));
        let cancel = SchedulerMessage::ProposalKnowledge(preview, revision, cancel);
        stale_cancel = Some(cancel.clone());
        let cache = ui.into_cache();
        let focus = workspace.update_scheduler(id, cancel);
        drop(socket);
        drop(actions);
        ui = render(&workspace, id, cache, &mut renderer);
        crate::settings_search::test_input::apply(&mut ui, &renderer, focus);
        assert_focus(&mut ui, &renderer, RETRIEVE);
    };
    let task = workspace.update_scheduler(id, finished);
    let mut ui = render(&workspace, id, cache, &mut renderer);
    crate::settings_search::test_input::apply(&mut ui, &renderer, task);
    assert_focus(&mut ui, &renderer, "Retrieved knowledge excerpts");
    let tree = tree(&mut ui, &renderer);
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == Role::Label
        && node.label().is_some_and(|label| label.contains(TEXT))));
    drop(ui);
    assert_eq!(std::fs::read(&jobs).unwrap(), baseline);
    let ticket = workspace.scheduler_views[&id]
        .firing_review_ticket()
        .unwrap()
        .to_owned();
    let _ = workspace.update_scheduler(id, SchedulerMessage::ApproveFiringRequest(ticket));
    let _ = workspace.update_scheduler(id, SchedulerMessage::Save);
    assert_ne!(std::fs::read(&jobs).unwrap(), baseline);
    let persisted = persisted_journal(&jobs);
    assert!(
        persisted["actions"]["knowledge"]["agent"]["approval"]["knowledge"]["context"]
            .as_str()
            .unwrap()
            .contains(TEXT)
    );
    assert_no_connection(&model);
    assert_no_connection(&ssh);
}
