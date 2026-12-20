use super::*;
use crate::settings_search::test_input;
use iced::advanced::widget::{Operation, operation};
use iced::{Font, Rectangle, Renderer, Size, Vector};
use iced_runtime::{UserInterface, user_interface::Cache};

struct Viewports {
    jobs: Id,
    actions: Id,
    bounds: [Option<Rectangle>; 2],
}

impl Operation for Viewports {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        _: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        if id == Some(&self.jobs) {
            self.bounds[0] = Some(bounds);
        } else if id == Some(&self.actions) {
            self.bounds[1] = Some(bounds);
        }
    }
}

#[test]
fn scheduler_permission_help_is_modal_and_preserves_the_action_draft() {
    use crate::scheduler_window::form::{Field, Source};
    use crate::scheduler_window::view::action_controls::Control as ActionControl;
    use iced::advanced::clipboard;
    use iced::keyboard::{Key, key::Named};
    use iced::{Event, Point, mouse};

    let profile = crate::scheduler_window::tests::Profile::temporary();
    let mut runtime = SchedulerWindow::open(profile.file()).unwrap();
    let mut view = runtime.new_view();
    runtime.update_view(&mut view, Message::PermissionsHelp(true));
    assert!(!view.permissions_help);
    runtime.update_view(&mut view, Message::Page(Page::Action));
    runtime.update_view(&mut view, Message::PermissionsHelp(true));
    assert!(!view.permissions_help);
    runtime.update_view(&mut view, Message::CommandSource(Source::RemoteChmod));
    runtime.update_view(
        &mut view,
        Message::Edit(Field::RemoteMode, "u+rw,o-w".into()),
    );

    let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
    let size = Size::new(700.0, 440.0);
    let mut ui = UserInterface::build(
        view.view(&runtime, true, true, None, false, Vec::new()),
        size,
        Cache::default(),
        &mut renderer,
    );
    test_input::apply(
        &mut ui,
        &renderer,
        iced::widget::operation::focus(ActionControl::PermissionsHelp.focus(&view.layout.scope)),
    );
    let mut open = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None);
    assert!(matches!(open.as_slice(), [Message::PermissionsHelp(true)]));
    let cache = ui.into_cache();
    runtime.update_view(&mut view, open.pop().unwrap());
    assert!(view.permissions_help);

    let mut ui = UserInterface::build(
        view.view(&runtime, true, true, None, false, Vec::new()),
        size,
        cache,
        &mut renderer,
    );
    let mut messages = Vec::new();
    let (_, statuses) = ui.update(
        &[
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ],
        mouse::Cursor::Available(Point::new(40.0, 200.0)),
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    assert_eq!(statuses, [iced::event::Status::Captured; 2]);
    assert!(messages.is_empty());
    assert!(test_input::press(&mut ui, &mut renderer, Key::Named(Named::Tab), None).is_empty());
    let mut close = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Escape), None);
    assert!(matches!(
        close.as_slice(),
        [Message::PermissionsHelp(false)]
    ));
    let cache = ui.into_cache();
    runtime.update_view(&mut view, close.pop().unwrap());
    assert!(!view.permissions_help);
    assert!(view.dirty);
    assert_eq!(view.draft.source, Source::RemoteChmod);

    let mut ui = UserInterface::build(
        view.view(&runtime, true, true, None, false, Vec::new()),
        size,
        cache,
        &mut renderer,
    );
    let open = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None);
    assert!(matches!(open.as_slice(), [Message::PermissionsHelp(true)]));
}

#[test]
fn imported_staging_keyboard_adopts_a_draft_and_reaches_transfer_review() {
    use crate::scheduler_window::SudoMode;
    use crate::scheduler_window::form::{Field, Source};
    use crate::scheduler_window::imported_transfer::{Mode, StagedDestination};
    use crate::scheduler_window::view::action_controls::{
        Control as ActionControl, Picker as ActionPicker,
    };
    use iced::advanced::clipboard;
    use iced::keyboard::{self, Key, key::Named};
    use kortty_jobs::{Job, JobGraph, SchedulerStore};
    use serde_json::json;

    let profile = crate::scheduler_window::tests::Profile::temporary();
    let path = profile.file();
    let route =
        json!({"id": 1, "target": {"host": "fixture.example", "port": 22, "username": "operator"}});
    let action: SshCommand = serde_json::from_value(json!({
        "connection": route,
        "imported_transfer": {"route": route, "settings": {
            "kind": "upload", "local_hint": "/java/original", "remote_hint": "relative/file"
        }}
    }))
    .unwrap();
    let job = Job::new(
        JobId::new("imported-staging").unwrap(),
        "Imported staging",
        action,
    )
    .unwrap()
    .with_enabled(false);
    SchedulerStore::open(&path)
        .unwrap()
        .commit_with_actions(&JobGraph::new(vec![job]).unwrap(), &[], &[])
        .unwrap();
    let original = std::fs::read(&path).unwrap();
    let mut runtime = SchedulerWindow::open(path.clone()).unwrap();
    runtime.set_execution_allowed(true);
    let mut view = runtime.new_view();
    runtime.update_view(&mut view, Message::Page(Page::Action));
    runtime.update_view(
        &mut view,
        Message::Edit(
            Field::LocalFile,
            path.with_file_name("source.txt").to_str().unwrap().into(),
        ),
    );
    runtime.update_view(
        &mut view,
        Message::Edit(Field::RemotePath, "/stage/file".into()),
    );

    let keys = |view: &SchedulerView, runtime: &SchedulerWindow, focus, keys: &[Named]| {
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let mut ui = UserInterface::build(
            view.view(runtime, true, true, None, false, Vec::new()),
            Size::new(700.0, 440.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(&mut ui, &renderer, iced::widget::operation::focus(focus));
        let mut messages = Vec::new();
        for key in keys {
            let mut replies = Vec::new();
            let key = Key::Named(*key);
            let _ = ui.update(
                &[iced::Event::Keyboard(keyboard::Event::KeyPressed {
                    modified_key: key.clone(),
                    key,
                    physical_key: keyboard::key::Physical::Unidentified(
                        keyboard::key::NativeCode::Unidentified,
                    ),
                    location: keyboard::Location::Standard,
                    modifiers: keyboard::Modifiers::empty(),
                    text: None,
                    repeat: false,
                })],
                iced::mouse::Cursor::Unavailable,
                &mut renderer,
                &mut clipboard::Null,
                &mut replies,
            );
            for message in replies {
                if matches!(message, Message::Traverse(false)) {
                    test_input::apply(&mut ui, &renderer, view.traverse::<Message>(false));
                } else {
                    messages.push(message);
                }
            }
        }
        messages
    };
    let scope = view.layout.scope.clone();
    let sudo = ActionPicker::ImportedSudo.focus(&scope);
    let adopt = ActionControl::AdoptImportedFile.focus(&scope);
    assert!(keys(&view, &runtime, adopt, &[Named::Enter]).is_empty());
    assert!(
        keys(
            &view,
            &runtime,
            sudo.clone(),
            &[Named::Space, Named::End, Named::Escape]
        )
        .is_empty()
    );
    let selected = keys(
        &view,
        &runtime,
        sudo.clone(),
        &[Named::Space, Named::Home, Named::Enter],
    );
    assert!(matches!(
        selected.as_slice(),
        [Message::ImportedStagingSudo(SudoMode::Passwordless)]
    ));
    runtime.update_view(&mut view, selected.into_iter().next().unwrap());
    let adoption = keys(&view, &runtime, sudo, &[Named::Tab, Named::Enter]);
    assert!(matches!(
        adoption.as_slice(),
        [Message::AdoptImportedTransfer(Mode::Staged(
            StagedDestination::NewFile
        ))]
    ));
    runtime.update_view(&mut view, adoption.into_iter().next().unwrap());
    assert_eq!(view.draft.source, Source::RemoteUpload);
    assert!(view.dirty);
    assert_eq!(std::fs::read(&path).unwrap(), original);

    let review = keys(
        &view,
        &runtime,
        ActionControl::ReviewPrivilegedTransfer.focus(&scope),
        &[Named::Enter],
    );
    assert!(matches!(review.as_slice(), [Message::ReviewPrivileged]));
    let replacement = keys(
        &view,
        &runtime,
        ActionControl::PrivilegedReplacement.focus(&scope),
        &[Named::Space],
    );
    assert!(matches!(
        replacement.as_slice(),
        [Message::PrivilegedReplaceExisting(true)]
    ));
    runtime.update_view(&mut view, replacement.into_iter().next().unwrap());
    let recurring = keys(
        &view,
        &runtime,
        ActionControl::PrivilegedRecurringReplacement.focus(&scope),
        &[Named::Space],
    );
    assert!(matches!(
        recurring.as_slice(),
        [Message::PrivilegedStanding(true)]
    ));
}

#[test]
fn transfer_review_keyboard_decisions_bind_the_visible_file_or_folder_review() {
    use iced::keyboard::{Key, key::Named};
    use kortty_jobs::{Job, JobGraph, SchedulerStore};
    use serde_json::json;

    for folder in [false, true] {
        let profile = crate::scheduler_window::tests::Profile::temporary();
        let path = profile.file();
        let local = path.with_file_name("transfer");
        let kind = if folder {
            "privileged_tree_upload"
        } else {
            "privileged"
        };
        let action: SshCommand = serde_json::from_value(json!({
            "connection": {"id": 1, "target": {"host": "fixture.example", "port": 22, "username": "operator"}},
            "sudo": "passwordless",
            "remote": {"kind": kind, "direction": "upload", "local": local, "remote": "/stage/transfer"},
        }))
        .unwrap();
        let id = JobId::new("transfer-review").unwrap();
        let job = Job::new(id.clone(), "Transfer review", action)
            .unwrap()
            .with_enabled(false);
        SchedulerStore::open(&path)
            .unwrap()
            .commit_with_actions(&JobGraph::new(vec![job]).unwrap(), &[], &[])
            .unwrap();
        let original = std::fs::read(&path).unwrap();
        let mut runtime = SchedulerWindow::open(path.clone()).unwrap();
        runtime.set_execution_allowed(true);
        let mut view = runtime.new_view();
        runtime.update_view(&mut view, Message::Page(Page::Action));

        let keys = |runtime: &SchedulerWindow, view: &SchedulerView, focus, keys: &[Named]| {
            let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
            let mut ui = UserInterface::build(
                view.view(runtime, true, true, None, false, Vec::new()),
                Size::new(700.0, 440.0),
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(&mut ui, &renderer, focus);
            let mut actions = Vec::new();
            for key in keys {
                for message in test_input::press(&mut ui, &mut renderer, Key::Named(*key), None) {
                    if let Message::Traverse(backwards) = message {
                        test_input::apply(&mut ui, &renderer, view.traverse::<Message>(backwards));
                    } else {
                        actions.push(message);
                    }
                }
            }
            assert_eq!(actions.len(), 1);
            actions.pop().unwrap()
        };
        let pins = || vec!["fixture.example SHA256:fixture".into()];
        let open = |runtime: &mut SchedulerWindow, view: &mut SchedulerView| {
            if folder {
                let pending = runtime.begin_sync_review(view).unwrap();
                let review = view.transfer_review_id().unwrap();
                assert!(matches!(
                    keys(runtime, view, view.focus_transfer_review(), &[Named::Enter]),
                    Message::TransferReviewDecision(id, false) if id == review
                ));
                runtime.update_view(view, Message::TransferReviewDecision(review.clone(), true));
                assert_eq!(view.transfer_review_id(), Some(review.clone()));
                assert_eq!(std::fs::read(&path).unwrap(), original);
                runtime.update_view(
                    view,
                    Message::SyncPreviewed(
                        pending.ticket,
                        Ok(Arc::new(sync::Review {
                            preview: crate::sftp_window::scheduled::Preview {
                                roots: [
                                    "Reviewed local tree".into(),
                                    "Reviewed server tree".into(),
                                ],
                                replacements: Vec::new(),
                                paths: vec![(false, "entry.txt".into())],
                                proof: [8; 32],
                                bytes: 4,
                            },
                            pins: pins(),
                            standing_roots: None,
                        })),
                    ),
                );
                assert_eq!(view.transfer_review_id(), Some(review));
            } else {
                assert!(
                    runtime
                        .review_privileged(view, |_| Ok(pins()))
                        .unwrap()
                        .is_none()
                );
            }
        };

        open(&mut runtime, &mut view);
        let first = view.transfer_review_id().unwrap();
        let initial_focus = view.focus_transfer_review();
        let cancel_with_enter = keys(&runtime, &view, initial_focus, &[Named::Enter]);
        assert!(matches!(
            cancel_with_enter,
            Message::TransferReviewDecision(ref review, false) if review == &first
        ));
        let stale_approval = keys(
            &runtime,
            &view,
            view.focus_transfer_review(),
            &[Named::Tab, Named::Enter],
        );
        assert!(matches!(
            stale_approval,
            Message::TransferReviewDecision(ref review, true) if review == &first
        ));
        let cancel = keys(
            &runtime,
            &view,
            view.focus_transfer_review(),
            &[Named::Escape],
        );
        assert!(matches!(
            cancel,
            Message::TransferReviewDecision(ref review, false) if review == &first
        ));
        runtime.update_view(&mut view, cancel);
        assert!(view.transfer_review_id().is_none());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let reopen = keys(
            &runtime,
            &view,
            view.focus_after_transfer_review(Some(first)),
            &[Named::Enter],
        );
        assert!(matches!(
            (folder, reopen),
            (false, Message::ReviewPrivileged) | (true, Message::ReviewSync)
        ));

        open(&mut runtime, &mut view);
        let current = view.transfer_review_id().unwrap();
        runtime.update_view(&mut view, stale_approval);
        runtime.update_view(&mut view, cancel_with_enter);
        assert_eq!(view.transfer_review_id(), Some(current.clone()));
        let approval = keys(
            &runtime,
            &view,
            view.focus_transfer_review(),
            &[Named::Tab, Named::Space],
        );
        assert!(matches!(
            approval,
            Message::TransferReviewDecision(ref review, true) if review == &current
        ));
        runtime.update_view(&mut view, approval);
        assert!(view.transfer_review_id().is_none());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let reopen = keys(
            &runtime,
            &view,
            view.focus_after_transfer_review(Some(current)),
            &[Named::Enter],
        );
        assert!(matches!(
            (folder, reopen),
            (false, Message::ReviewPrivileged) | (true, Message::ReviewSync)
        ));
        runtime.update_view(&mut view, Message::Save);
        let stored: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(stored["definitions"][0]["enabled"], false);
        assert!(stored["actions"][id.as_str()]["remote"]["approval"].is_string());
    }
}

#[test]
fn snippet_filter_keeps_the_saved_link_and_keyboard_selects_the_matching_snippet() {
    use crate::scheduler_window::form::Source;
    use crate::snippets::{Input, Library};
    use iced::keyboard::{Key, key::Named};

    let profile = crate::scheduler_window::tests::Profile::temporary();
    let mut runtime = SchedulerWindow::open(profile.file()).unwrap();
    let mut library = Library::open(runtime.snippet_path().to_owned()).unwrap();
    let mut add = |name: &str, category: &str| {
        library
            .save(
                None,
                Input {
                    name: name.into(),
                    category: category.into(),
                    language: "bash".into(),
                    content: "printf fixture".into(),
                },
            )
            .unwrap()
    };
    let nonmatch = add("Unrelated", "Archive");
    let original = add("List", "Local");
    let replacement = add("Backup update", "Systems");
    runtime.refresh_snippets();

    let mut view = runtime.new_view();
    view.draft.source = Source::Snippet;
    view.draft.snippet_id = Some(original);
    runtime.update_view(&mut view, Message::Page(Page::Action));

    let scope = &view.layout.scope;
    let filter = action_controls::Control::SnippetSearch.focus(scope);
    let picker = action_controls::Picker::Snippet.focus(scope);
    let bounds = Size::new(700.0, 440.0);
    let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
    let mut ui = UserInterface::build(
        view.view(&runtime, true, true, None, false, Vec::new()),
        bounds,
        Cache::default(),
        &mut renderer,
    );
    test_input::apply(&mut ui, &renderer, iced::widget::operation::focus(filter));
    let query = "sYs back*update bash";
    let edits = query
        .chars()
        .map(|character| {
            let value = character.to_string();
            test_input::press(
                &mut ui,
                &mut renderer,
                Key::Character(value.as_str().into()),
                Some(&value),
            )
        })
        .last()
        .unwrap();
    assert!(matches!(edits.as_slice(), [Message::SnippetSearch(value)] if value == query));
    let cache = ui.into_cache();
    runtime.update_view(&mut view, edits.into_iter().next().unwrap());
    assert_eq!(view.draft.snippet_id, Some(original));
    assert!(!view.dirty);

    let mut ui = UserInterface::build(
        view.view(&runtime, true, true, None, false, Vec::new()),
        bounds,
        cache,
        &mut renderer,
    );
    test_input::apply(&mut ui, &renderer, view.traverse::<Message>(false));
    let press =
        |ui: &mut _, renderer: &mut _, key| test_input::press(ui, renderer, Key::Named(key), None);
    assert!(press(&mut ui, &mut renderer, Named::Space).is_empty());
    assert!(press(&mut ui, &mut renderer, Named::Home).is_empty());
    assert!(press(&mut ui, &mut renderer, Named::Escape).is_empty());
    assert!(press(&mut ui, &mut renderer, Named::Space).is_empty());
    assert!(press(&mut ui, &mut renderer, Named::Home).is_empty());
    let keep = press(&mut ui, &mut renderer, Named::Enter);
    assert!(matches!(keep.as_slice(), [Message::SnippetSelected(choice)] if choice.id == original));
    test_input::apply(&mut ui, &renderer, iced::widget::operation::focus(picker));
    assert!(press(&mut ui, &mut renderer, Named::Space).is_empty());
    assert!(press(&mut ui, &mut renderer, Named::End).is_empty());
    let choose = press(&mut ui, &mut renderer, Named::Enter);
    assert!(
        matches!(choose.as_slice(), [Message::SnippetSelected(choice)] if choice.id == replacement)
    );
    drop(ui);
    runtime.update_view(&mut view, keep.into_iter().next().unwrap());
    assert!(!view.dirty);
    runtime.update_view(&mut view, choose.into_iter().next().unwrap());
    assert!(view.dirty);
    assert_eq!(view.draft.snippet_id, Some(replacement));
    assert_ne!(view.draft.snippet_id, Some(nonmatch));
}

#[test]
fn compact_action_tab_steps_virtual_terminal_dimensions_from_the_keyboard() {
    use crate::scheduler_window::form::Field;
    use iced::keyboard::{Key, key::Named};

    let profile = crate::scheduler_window::tests::Profile::temporary();
    let mut runtime = SchedulerWindow::open(profile.file()).unwrap();
    let mut view = runtime.new_view();
    let action_focus = Control::ActionTab.focus(&view.layout);
    let toggle_focus = action_controls::Control::VirtualTerminal.focus(&view.layout.scope);
    let columns_focus = action_controls::Control::TerminalColumns.focus(&view.layout.scope);
    let render = |view: &SchedulerView, runtime: &SchedulerWindow, focus, key| {
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let mut ui = UserInterface::build(
            view.view(runtime, true, true, None, false, Vec::new()),
            Size::new(700.0, 440.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(&mut ui, &renderer, iced::widget::operation::focus(focus));
        test_input::press(&mut ui, &mut renderer, Key::Named(key), None)
    };

    let navigate = render(&view, &runtime, action_focus, Named::Enter);
    assert!(matches!(navigate.as_slice(), [Message::Page(Page::Action)]));
    runtime.update_view(&mut view, navigate.into_iter().next().unwrap());
    let toggle = render(&view, &runtime, toggle_focus, Named::Space);
    assert!(matches!(
        toggle.as_slice(),
        [Message::VirtualTerminal(true)]
    ));
    runtime.update_view(&mut view, toggle.into_iter().next().unwrap());

    let increment = render(&view, &runtime, columns_focus.clone(), Named::ArrowUp);
    assert!(matches!(
        increment.as_slice(),
        [Message::Edit(Field::TerminalColumns, value)] if value == "121"
    ));
    runtime.update_view(&mut view, increment.into_iter().next().unwrap());
    assert!(matches!(
        render(&view, &runtime, columns_focus.clone(), Named::ArrowDown).as_slice(),
        [Message::Edit(Field::TerminalColumns, value)] if value == "120"
    ));

    runtime.update_view(
        &mut view,
        Message::Edit(Field::TerminalColumns, "400".into()),
    );
    assert!(render(&view, &runtime, columns_focus.clone(), Named::ArrowUp).is_empty());
    assert!(matches!(
        render(&view, &runtime, columns_focus, Named::ArrowDown).as_slice(),
        [Message::Edit(Field::TerminalColumns, value)] if value == "399"
    ));
}

#[test]
fn action_form_exposes_source_editors_and_reveals_workflow_review() {
    use crate::scheduler_window::form::Source;
    use iced::keyboard::{Key, key::Named};
    use iced::widget::text_editor;
    use iced_runtime::accessibility::{
        ActionData, ActionRequest, Dispatch, MENU_OPTION_ROLE, NativeFocus, Snapshot, TreeId,
    };

    fn find(tree: &native::TreeUpdate, label: &str, role: Role) -> (NodeId, native::Node) {
        tree.nodes
            .iter()
            .find(|(_, node)| node.role() == role && node.label() == Some(label))
            .cloned()
            .unwrap_or_else(|| panic!("missing {label} ({role:?})"))
    }

    let profile = crate::scheduler_window::tests::Profile::temporary();
    let mut runtime = SchedulerWindow::open(profile.file()).unwrap();
    runtime.set_journal_output_allowed(true);
    let config = serde_json::from_value(serde_json::json!({"profiles": {
        "profiles": [{"id": 1, "name": "Fixture model", "endpoint": "127.0.0.1:61002", "model": "fixture"}],
        "default": 1, "last_id": 1
    }}))
    .unwrap();
    runtime.set_agent_profiles(Some(&config), false);
    let mut view = runtime.new_view();
    runtime.update_view(&mut view, Message::Page(Page::Action));
    runtime.update_view(
        &mut view,
        Message::EditCommand(text_editor::Action::Edit(text_editor::Edit::Paste(
            Arc::new("printf fixture\n".into()),
        ))),
    );
    let size = Size::new(700.0, 440.0);
    let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
    let snapshot = |ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
                    renderer: &Renderer| {
        let mut operation = Snapshot::default();
        ui.operate(renderer, &mut operation);
        operation.finish("JobScheduler", 1.0)
    };
    let dispatch = |ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
                    renderer: &Renderer,
                    node,
                    action,
                    data| {
        let mut operation = Dispatch::new(ActionRequest {
            target_node: node,
            target_tree: TreeId::ROOT,
            action,
            data,
        });
        ui.operate(renderer, &mut operation);
        operation.finish()
    };
    let focus =
        |ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>, renderer: &Renderer, node| {
            let (matched, target) = dispatch(ui, renderer, node, Action::Focus, None);
            assert!(matched);
            test_input::apply(
                ui,
                renderer,
                iced_runtime::task::effect(iced_runtime::Action::widget(NativeFocus::new(
                    target.unwrap(),
                ))),
            );
        };
    let mut ui = UserInterface::build(
        view.view(&runtime, true, true, None, false, Vec::new()),
        size,
        Cache::default(),
        &mut renderer,
    );
    let initial = snapshot(&mut ui, &renderer);
    let (action_type, command) = find(&initial, "Action type", Role::ComboBox);
    assert_eq!(command.value(), Some("Command"));
    let command_text = find(&initial, "Command", Role::MultilineTextInput).1;
    assert_eq!(command_text.value(), Some("printf fixture\n"));
    let (terminal, toggle) = find(
        &initial,
        "Use virtual terminal and save screen frames",
        Role::CheckBox,
    );
    assert_eq!(toggle.toggled(), Some(native::Toggled::False));
    focus(&mut ui, &renderer, terminal);
    let toggle = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Space), None);
    assert!(matches!(
        toggle.as_slice(),
        [Message::VirtualTerminal(true)]
    ));
    let cache = ui.into_cache();
    runtime.update_view(&mut view, toggle.into_iter().next().unwrap());
    let mut ui = UserInterface::build(
        view.view(&runtime, true, true, None, false, Vec::new()),
        size,
        cache,
        &mut renderer,
    );
    let terminal = snapshot(&mut ui, &renderer);
    let output = {
        let mut job = UserInterface::build(
            view.draft.job_view(&runtime, &view, Vec::new(), true, None),
            size,
            Cache::default(),
            &mut renderer,
        );
        find(
            &snapshot(&mut job, &renderer),
            "Journal output",
            Role::ComboBox,
        )
        .1
    };
    assert!(output.is_disabled());
    assert!(output.value().unwrap().contains("terminal recording"));
    assert!(
        find(&terminal, "Columns", Role::SpinButton)
            .1
            .supports_action(Action::SetValue)
    );
    assert!(
        find(&terminal, "Capture changed screens", Role::CheckBox)
            .1
            .supports_action(Action::Click)
    );
    focus(&mut ui, &renderer, action_type);
    assert!(test_input::press(&mut ui, &mut renderer, Key::Named(Named::Space), None).is_empty());
    let popup = snapshot(&mut ui, &renderer);
    let (old_script, _) = find(&popup, "Script", MENU_OPTION_ROLE);
    assert!(test_input::press(&mut ui, &mut renderer, Key::Named(Named::Escape), None).is_empty());
    assert!(!dispatch(&mut ui, &renderer, old_script, Action::Click, None).0);
    assert!(test_input::press(&mut ui, &mut renderer, Key::Named(Named::Space), None).is_empty());
    assert!(
        test_input::press(&mut ui, &mut renderer, Key::Named(Named::ArrowDown), None).is_empty()
    );
    let edits = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None);
    assert!(matches!(
        edits.as_slice(),
        [Message::CommandSource(Source::Script)]
    ));
    let cache = ui.into_cache();
    runtime.update_view(&mut view, edits.into_iter().next().unwrap());
    let mut ui = UserInterface::build(
        view.view(&runtime, true, true, None, false, Vec::new()),
        size,
        cache,
        &mut renderer,
    );
    let script = snapshot(&mut ui, &renderer);
    assert!(
        find(&script, "Language", Role::ComboBox)
            .1
            .supports_action(Action::Expand)
    );
    assert_eq!(
        find(&script, "Script", Role::MultilineTextInput).1.value(),
        command_text.value()
    );
    assert!(
        find(&script, "Arguments", Role::MultilineTextInput)
            .1
            .supports_action(Action::Focus)
    );
    assert!(
        dispatch(
            &mut ui,
            &renderer,
            action_type,
            Action::SetValue,
            Some(ActionData::Value(
                Source::SwarmDiagnostics.to_string().into_boxed_str()
            ))
        )
        .0
    );
    let mut edits = Vec::new();
    let _ = ui.update(
        &[iced::Event::Window(iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        ))],
        iced::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced::advanced::clipboard::Null,
        &mut edits,
    );
    assert!(matches!(
        edits.as_slice(),
        [Message::CommandSource(Source::SwarmDiagnostics)]
    ));
    let cache = ui.into_cache();
    runtime.update_view(&mut view, edits.into_iter().next().unwrap());
    let mut ui = UserInterface::build(
        view.view(&runtime, true, true, None, false, Vec::new()),
        size,
        cache,
        &mut renderer,
    );
    let swarm = snapshot(&mut ui, &renderer);
    assert_eq!(
        find(&swarm, "AI profile", Role::ComboBox).1.value(),
        Some("Fixture model · fixture")
    );
    assert!(
        find(&swarm, "Workflow", Role::ComboBox)
            .1
            .supports_action(Action::Expand)
    );
    let (question, _) = find(&swarm, "Question", Role::MultilineTextInput);
    let (review, _) = find(&swarm, "Review AI workflow…", Role::Button);
    focus(&mut ui, &renderer, question);
    test_input::apply(&mut ui, &renderer, view.traverse(false));
    let advanced = snapshot(&mut ui, &renderer);
    assert_eq!(advanced.focus, review);
    assert!(
        find(&advanced, "Review AI workflow…", Role::Button)
            .1
            .bounds()
            .is_some_and(|bounds| bounds.height() >= 26.0)
    );
    assert!(matches!(
        test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None).as_slice(),
        [Message::ReviewAgent]
    ));
}

#[test]
fn wrapped_controls_and_long_status_leave_room_for_job_rows() {
    let profile = crate::scheduler_window::tests::Profile::temporary();
    let mut runtime = SchedulerWindow::open(profile.file()).unwrap();
    runtime.status = Some("Long retained status with enough text to wrap repeatedly. ".repeat(24));
    let mut view = runtime.new_view();
    view.dirty = true;
    view.status = Some("A second status message also needs room in the narrow pane.".repeat(12));
    for size in [
        Size::new(180.0, 230.0),
        Size::new(260.0, 360.0),
        Size::new(360.0, 660.0),
    ] {
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let mut ui = UserInterface::build(
            view.jobs_view(&runtime, true, None),
            size,
            Cache::default(),
            &mut renderer,
        );
        let mut geometry = Viewports {
            jobs: view.layout.job_horizontal.clone(),
            actions: view.layout.action_scroll.clone(),
            bounds: [None, None],
        };
        ui.operate(&renderer, &mut geometry);
        let [Some(jobs), Some(actions)] = geometry.bounds else {
            panic!("Both panes must remain scrollable");
        };
        let mut inner = Viewports {
            jobs: view.layout.job_scroll.clone(),
            actions: view.layout.action_scroll.clone(),
            bounds: [None, None],
        };
        ui.operate(&renderer, &mut inner);
        let rows = inner.bounds[0].unwrap();
        assert!(rows.height >= size.height * 0.25, "{size:?}: {rows:?}");
        assert!(rows.width >= MIN_JOB_TABLE_WIDTH && rows.width > jobs.width);
        assert!(
            jobs.width > 0.0 && jobs.width <= size.width,
            "The job table must fit the pane: {jobs:?}"
        );
        assert!(actions.height > 0.0 && actions.height <= size.height * 0.45);
        assert!(jobs.y + jobs.height <= actions.y);
        assert!(actions.y + actions.height <= size.height);
    }
}

#[test]
fn sorting_jobs_moves_table_navigation_without_editing_the_draft_or_graph() {
    use crate::scheduler_window::form::Field;
    use iced::keyboard::{Key, key::Named};
    use kortty_jobs::{JobGraph, SchedulerStore};

    let profile = crate::scheduler_window::tests::Profile::temporary();
    let path = profile.file();
    let action: SshCommand = serde_json::from_value(serde_json::json!({
        "command": "true",
        "host": "layout.example",
        "port": 22,
        "username": "operator",
        "key_file": path.with_file_name("unused-sort-fixture-key"),
    }))
    .unwrap();
    let jobs = [
        ("zebra", "Zebra", false),
        ("beta", "beta", true),
        ("alpha", "Alpha", true),
    ]
    .map(|(id, name, enabled)| {
        Job::new(JobId::new(id).unwrap(), name, action.clone())
            .unwrap()
            .with_enabled(enabled)
    });
    SchedulerStore::open(&path)
        .unwrap()
        .commit_with_actions(&JobGraph::new(jobs.into()).unwrap(), &[], &[])
        .unwrap();
    let original = std::fs::read(&path).unwrap();
    let mut runtime = SchedulerWindow::open(path.clone()).unwrap();
    let mut view = runtime.new_view();
    runtime.update_view(&mut view, Message::Edit(Field::Name, "Draft Zebra".into()));

    let press = |view: &SchedulerView, runtime: &SchedulerWindow, focus, key| {
        let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
        let mut ui = UserInterface::build(
            view.view(runtime, true, false, None, false, Vec::new()),
            Size::new(900.0, 620.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(&mut ui, &renderer, iced::widget::operation::focus(focus));
        test_input::press(&mut ui, &mut renderer, Key::Named(key), None)
    };
    let activate = |view: &SchedulerView, runtime: &SchedulerWindow, column: JobSortColumn| {
        press(
            view,
            runtime,
            column.control().focus(&view.layout),
            Named::Enter,
        )
        .pop()
        .unwrap()
    };
    let check_selection = |view: &SchedulerView, runtime: &SchedulerWindow, key, expected: &str| {
        let messages = press(view, runtime, view.layout.job_table.clone(), key);
        assert!(matches!(messages.as_slice(), [Message::Select(id)] if id.as_str() == expected));
    };
    let sort = activate(&view, &runtime, JobSortColumn::Name);
    runtime.update_view(&mut view, sort);
    check_selection(&view, &runtime, Named::Home, "alpha");
    check_selection(&view, &runtime, Named::End, "zebra");
    check_selection(&runtime.new_view(), &runtime, Named::Home, "zebra");
    let sort = activate(&view, &runtime, JobSortColumn::Enabled);
    runtime.update_view(&mut view, sort);
    runtime.update_view(&mut view, Message::JobSort(JobSortColumn::Name, true));
    check_selection(&view, &runtime, Named::Home, "zebra");
    check_selection(&view, &runtime, Named::ArrowDown, "alpha");
    let sort = activate(&view, &runtime, JobSortColumn::Name);
    runtime.update_view(&mut view, sort);
    check_selection(&view, &runtime, Named::End, "alpha");
    let sort = activate(&view, &runtime, JobSortColumn::Name);
    runtime.update_view(&mut view, sort);
    assert!(view.job_sort.columns.is_empty());
    check_selection(&view, &runtime, Named::End, "alpha");
    let selected = view.draft.id.clone().unwrap();
    assert_eq!(selected.as_str(), "zebra");
    assert_eq!(view.draft.build(selected).unwrap().name(), "Draft Zebra");
    assert!(view.dirty);
    let graph_ids = runtime
        .scheduler
        .graph()
        .jobs()
        .iter()
        .map(|job| job.id().as_str())
        .collect::<Vec<_>>();
    assert_eq!(graph_ids, ["zebra", "beta", "alpha"]);
    assert_eq!(std::fs::read(path).unwrap(), original);
}

#[test]
fn job_arrows_and_keyboard_actions_keep_their_distinct_meaning() {
    use iced::keyboard::{Key, key::Named};
    use iced_runtime::accessibility::{ActionRequest, Dispatch, NativeFocus, Snapshot, TreeId};
    let profile = crate::scheduler_window::tests::Profile::temporary();
    let key = profile.file().with_file_name("unused-layout-fixture-key");
    let jobs: Vec<_> = ["first", "second"]
        .into_iter()
        .map(|name| {
            let action: SshCommand = serde_json::from_value(serde_json::json!({
                "command": "true",
                "host": "layout.example",
                "port": 22,
                "username": "operator",
                "key_file": key,
            }))
            .unwrap();
            kortty_jobs::Job::new(JobId::new(name).unwrap(), name, action)
                .unwrap()
                .with_enabled(false)
        })
        .collect();
    kortty_jobs::SchedulerStore::open(profile.file())
        .unwrap()
        .commit_with_actions(&kortty_jobs::JobGraph::new(jobs).unwrap(), &[], &[])
        .unwrap();
    let runtime = SchedulerWindow::open(profile.file()).unwrap();
    let view = runtime.new_view();
    let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
    let mut ui = UserInterface::build(
        view.view(&runtime, true, false, None, false, Vec::new()),
        Size::new(700.0, 440.0),
        Cache::default(),
        &mut renderer,
    );
    test_input::apply(
        &mut ui,
        &renderer,
        iced::widget::operation::focus(view.layout.job_table.clone()),
    );
    assert!(
        matches!(test_input::press(&mut ui, &mut renderer, Key::Named(Named::ArrowDown), None).as_slice(),
        [Message::Select(id)] if id.as_str() == "second")
    );
    for column in JobSortColumn::ALL {
        test_input::apply(&mut ui, &renderer, view.traverse::<Message>(false));
        assert!(matches!(
            test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None).as_slice(),
            [Message::JobSort(key, false)] if *key == column
        ));
    }
    test_input::apply(&mut ui, &renderer, view.traverse::<Message>(false));
    assert!(matches!(
        test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None).as_slice(),
        [Message::New]
    ));
    test_input::apply(
        &mut ui,
        &renderer,
        iced_runtime::task::effect(iced_runtime::Action::widget(operation::scope(
            view.layout.scope.clone(),
            operation::focusable::focus_next(),
        ))),
    );
    assert!(matches!(
        test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None).as_slice(),
        [Message::Save]
    ));
    assert!(matches!(
        test_input::press(&mut ui, &mut renderer, Key::Named(Named::Tab), None).as_slice(),
        [Message::Traverse(false)]
    ));
    let mut messages = Vec::new();
    let _ = ui.update(
        &[iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
            key: Key::Named(Named::Tab),
            modified_key: Key::Named(Named::Tab),
            physical_key: iced::keyboard::key::Physical::Unidentified(
                iced::keyboard::key::NativeCode::Unidentified,
            ),
            location: iced::keyboard::Location::Standard,
            modifiers: iced::keyboard::Modifiers::CTRL,
            text: None,
            repeat: false,
        })],
        iced::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced::advanced::clipboard::Null,
        &mut messages,
    );
    assert!(
        messages.is_empty(),
        "Ctrl+Tab belongs to window/tab navigation"
    );
    let snapshot = |ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>| {
        let mut probe = Snapshot::default();
        ui.operate(&renderer, &mut probe);
        probe.finish("JobScheduler", 1.0)
    };
    let tree = snapshot(&mut ui);
    let node = |id| {
        &tree
            .nodes
            .iter()
            .find(|(candidate, _)| *candidate == id)
            .unwrap()
            .1
    };
    let tabs = node(PAGE_TABS);
    assert_eq!(tabs.role(), Role::TabList);
    assert_eq!(
        tabs.children(),
        [Control::JobTab, Control::ActionTab, Control::JournalTab].map(|tab| NodeId(tab as u64))
    );
    assert_eq!(
        node(NodeId(Control::JobTab as u64)).is_selected(),
        Some(true)
    );
    let list = node(JOB_LIST);
    assert_eq!(list.role(), Role::ListBox);
    assert_eq!(list.children().len(), 2);
    assert_eq!(node(list.children()[0]).is_selected(), Some(true));
    assert_eq!(node(list.children()[1]).label(), Some("second"));
    let save = NodeId(Control::Save as u64);
    assert_eq!(tree.focus, save);
    assert!(node(save).supports_action(Action::Click));
    assert_eq!(node(save).label(), Some("Save"));
    let run = NodeId(Control::Run as u64);
    assert!(node(run).is_disabled());
    assert!(!node(run).supports_action(Action::Click));
    let request = |ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
                   renderer: &mut Renderer,
                   target_node,
                   action| {
        let mut dispatch = Dispatch::new(ActionRequest {
            target_tree: TreeId::ROOT,
            target_node,
            action,
            data: None,
        });
        ui.operate(renderer, &mut dispatch);
        let (matched, focus) = dispatch.finish();
        if let Some(focus) = focus {
            ui.operate(renderer, &mut NativeFocus::new(focus));
        }
        let mut messages = Vec::new();
        let _ = ui.update(
            &[iced::Event::Window(iced::window::Event::RedrawRequested(
                std::time::Instant::now(),
            ))],
            iced::mouse::Cursor::Unavailable,
            renderer,
            &mut iced::advanced::clipboard::Null,
            &mut messages,
        );
        (matched, messages)
    };
    assert!(matches!(
        request(&mut ui, &mut renderer, run, Action::Click),
        (false, messages) if messages.is_empty()
    ));
    assert!(matches!(
        request(&mut ui, &mut renderer, save, Action::Click),
        (true, messages) if matches!(messages.as_slice(), [Message::Save])
    ));
    assert!(matches!(
        request(&mut ui, &mut renderer, list.children()[1], Action::Click),
        (true, messages) if matches!(messages.as_slice(), [Message::Select(id)] if id.as_str() == "second")
    ));
    assert!(matches!(
        request(&mut ui, &mut renderer, NodeId(Control::JournalTab as u64), Action::Click),
        (true, messages) if matches!(messages.as_slice(), [Message::Page(Page::Journal)])
    ));
}

#[test]
fn short_hosted_journal_keeps_a_whole_run_and_readable_detail() {
    struct ToolbarBounds {
        tools: Id,
        retention: Id,
        search: Id,
        viewport: Option<Rectangle>,
        retention_bounds: Option<Rectangle>,
        search_bounds: Option<Rectangle>,
    }

    impl Operation for ToolbarBounds {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }

        fn scrollable(
            &mut self,
            id: Option<&Id>,
            bounds: Rectangle,
            _: Rectangle,
            _: Vector,
            _: &mut dyn operation::Scrollable,
        ) {
            if id == Some(&self.tools) {
                self.viewport = Some(bounds);
            }
        }

        fn text_input(
            &mut self,
            id: Option<&Id>,
            bounds: Rectangle,
            _: &mut dyn operation::TextInput,
        ) {
            if id == Some(&self.retention) {
                self.retention_bounds = Some(bounds);
            } else if id == Some(&self.search) {
                self.search_bounds = Some(bounds);
            }
        }
    }

    let profile = crate::scheduler_window::tests::Profile::temporary();
    let runtime = SchedulerWindow::open(profile.file()).unwrap();
    let view = runtime.new_view();
    let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
    let mut ui = UserInterface::build(
        view.journal_view(&runtime, None, false),
        Size::new(552.0, 180.0),
        Cache::default(),
        &mut renderer,
    );
    let mut geometry = Viewports {
        jobs: view.layout.journal_rows.clone(),
        actions: view.layout.journal_detail.clone(),
        bounds: [None, None],
    };
    ui.operate(&renderer, &mut geometry);
    let [rows, detail] = geometry.bounds.map(Option::unwrap);
    assert!(rows.height >= 32.0, "row viewport: {rows:?}");
    assert!(detail.height >= 19.0, "detail viewport: {detail:?}");
    let mut horizontal = Viewports {
        jobs: view.layout.journal_horizontal.clone(),
        actions: view.layout.journal_detail.clone(),
        bounds: [None, None],
    };
    ui.operate(&renderer, &mut horizontal);
    let viewport = horizontal.bounds[0].unwrap();
    assert!(viewport.width <= 552.0 && rows.width > viewport.width);

    let mut toolbar = ToolbarBounds {
        tools: view.layout.journal_tools.clone(),
        retention: Control::JournalRetention.focus(&view.layout),
        search: Id::from(format!("{:?}/journal/search", view.layout.scope)),
        viewport: None,
        retention_bounds: None,
        search_bounds: None,
    };
    ui.operate(&renderer, &mut toolbar);
    let viewport = toolbar.viewport.unwrap();
    let retention = toolbar.retention_bounds.unwrap();
    let search = toolbar.search_bounds.unwrap();
    assert_eq!(retention.intersection(&viewport), Some(retention));
    assert_eq!(search.intersection(&viewport), Some(search));
    assert!(search.x >= retention.x + retention.width);
    assert!(search.width >= 64.0, "search field: {search:?}");
}

#[test]
fn compact_journal_keeps_runs_visible_and_browsing_separate_from_marking() {
    use iced::keyboard::{Key, key::Named};
    use iced_runtime::accessibility::{ActionRequest, Dispatch, NativeFocus, Snapshot, TreeId};
    use kortty_jobs::{JobGraph, SchedulerStore};

    fn node(tree: &native::TreeUpdate, id: NodeId) -> &native::Node {
        &tree
            .nodes
            .iter()
            .find(|(candidate, _)| *candidate == id)
            .unwrap()
            .1
    }

    fn journal<'a>(view: &'a SchedulerView, runtime: &'a SchedulerWindow) -> Element<'a, Message> {
        view.journal_view(runtime, None, false)
    }

    let profile = crate::scheduler_window::tests::Profile::temporary();
    let records: Vec<RunRecord> = (1..=24)
        .map(|index| {
            let time = format!("2026-01-01T00:00:{index:02}Z");
            serde_json::from_value(serde_json::json!({
                "id": index,
                "job": "fixture",
                "job_name": format!("Fixture run {index:02}"),
                "trigger": "manual",
                "started_at": time,
                "finished_at": time,
                "outcome": "success",
                "blockers": [],
                "counted_as_run": true
            }))
            .unwrap()
        })
        .collect();
    let graph = JobGraph::<SshCommand>::new(Vec::new()).unwrap();
    SchedulerStore::open(profile.file())
        .unwrap()
        .commit_with_actions(&graph, &records, &[])
        .unwrap();
    let mut runtime = SchedulerWindow::open(profile.file()).unwrap();
    let mut view = runtime.new_view();
    runtime.update_view(&mut view, Message::Page(Page::Journal));
    let compact = Size::new(520.0, 235.0);
    let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
    let snapshot = |ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
                    renderer: &Renderer| {
        let mut probe = Snapshot::default();
        ui.operate(renderer, &mut probe);
        probe.finish("JobScheduler", 1.0)
    };
    let request = |ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
                   renderer: &mut Renderer,
                   target_node,
                   action| {
        let mut dispatch = Dispatch::new(ActionRequest {
            target_tree: TreeId::ROOT,
            target_node,
            action,
            data: None,
        });
        ui.operate(renderer, &mut dispatch);
        let (matched, focus) = dispatch.finish();
        assert!(matched);
        if let Some(focus) = focus {
            ui.operate(renderer, &mut NativeFocus::new(focus));
        }
        let mut messages = Vec::new();
        let _ = ui.update(
            &[iced::Event::Window(iced::window::Event::RedrawRequested(
                std::time::Instant::now(),
            ))],
            iced::mouse::Cursor::Unavailable,
            renderer,
            &mut iced::advanced::clipboard::Null,
            &mut messages,
        );
        messages
    };
    let mut ui = UserInterface::build(
        journal(&view, &runtime),
        compact,
        Cache::default(),
        &mut renderer,
    );
    let initial = snapshot(&mut ui, &renderer);
    let list = node(&initial, JOURNAL_LIST);
    assert_eq!(list.role(), Role::ListBox);
    assert_eq!(list.children().len(), records.len());
    let newest = list.children()[0];
    let oldest = *list.children().last().unwrap();
    assert_eq!(node(&initial, newest).role(), Role::ListBoxOption);
    let bounds = node(&initial, newest).bounds().unwrap();
    assert!(
        bounds.height() >= 31.9,
        "first row at {compact:?}: {bounds:?}"
    );
    assert_eq!(node(&initial, oldest).bounds().unwrap().height(), 0.0);
    assert!(request(&mut ui, &mut renderer, JOURNAL_LIST, Action::Focus).is_empty());
    assert_eq!(snapshot(&mut ui, &renderer).focus, JOURNAL_LIST);
    let home = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Home), None);
    assert!(matches!(home.as_slice(), [Message::BrowseJournalRecord(id)] if *id == records[23].id));
    let cache = ui.into_cache();
    runtime.update_view(&mut view, home.into_iter().next().unwrap());
    assert!(view.marked_records.is_empty());

    let mut ui = UserInterface::build(journal(&view, &runtime), compact, cache, &mut renderer);
    let mark = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Space), None);
    assert!(matches!(mark.as_slice(), [Message::MarkRecord(id, true)] if *id == records[23].id));
    let end = test_input::press(&mut ui, &mut renderer, Key::Named(Named::End), None);
    assert!(matches!(end.as_slice(), [Message::BrowseJournalRecord(id)] if *id == records[0].id));
    let cache = ui.into_cache();
    runtime.update_view(&mut view, mark.into_iter().next().unwrap());
    runtime.update_view(&mut view, end.into_iter().next().unwrap());
    assert_eq!(view.marked_records, BTreeSet::from([records[23].id]));
    let mut ui = UserInterface::build(journal(&view, &runtime), compact, cache, &mut renderer);
    test_input::apply(&mut ui, &renderer, view.reveal_selected_journal());
    let revealed = snapshot(&mut ui, &renderer);
    assert_eq!(revealed.focus, JOURNAL_LIST);
    assert_eq!(node(&revealed, oldest).is_selected(), Some(true));
    let bounds = node(&revealed, oldest).bounds().unwrap();
    assert!(
        bounds.height() >= 31.9,
        "revealed row at {compact:?}: {bounds:?}"
    );
    let previous = request(&mut ui, &mut renderer, list.children()[22], Action::Click);
    assert!(
        matches!(previous.as_slice(), [Message::BrowseJournalRecord(id)] if *id == records[1].id)
    );
    let cache = ui.into_cache();
    runtime.update_view(&mut view, previous.into_iter().next().unwrap());
    runtime.update_view(
        &mut view,
        Message::JournalSort(JournalSortColumn::Started, false),
    );
    runtime.update_view(
        &mut view,
        Message::JournalSort(JournalSortColumn::Started, false),
    );
    let mut ui = UserInterface::build(
        journal(&view, &runtime),
        Size::new(680.0, 440.0),
        cache,
        &mut renderer,
    );
    let expanded = snapshot(&mut ui, &renderer);
    assert_eq!(expanded.focus, JOURNAL_LIST);
    assert_eq!(node(&expanded, JOURNAL_LIST).children()[0], oldest);
    assert_eq!(
        node(&expanded, list.children()[22]).is_selected(),
        Some(true)
    );
    assert_eq!(view.marked_records, BTreeSet::from([records[23].id]));
    assert_eq!(
        node(&expanded, NodeId(newest.0 + 1)).toggled(),
        Some(native::Toggled::True)
    );
}

#[test]
fn journal_filter_and_retention_controls_keep_their_own_keyboard_actions() {
    use iced::keyboard::{Key, key::Named};
    use iced_runtime::accessibility::Snapshot;

    fn control(tree: &native::TreeUpdate, id: u64) -> &native::Node {
        &tree
            .nodes
            .iter()
            .find(|(node, _)| *node == NodeId(id))
            .unwrap()
            .1
    }

    let profile = crate::scheduler_window::tests::Profile::temporary();
    let mut runtime = SchedulerWindow::open(profile.file()).unwrap();
    let mut view = runtime.new_view();
    runtime.update_view(&mut view, Message::Page(Page::Journal));
    let columns = Control::JournalColumns as u64;
    let retention = Control::JournalRetention as u64;
    let apply = Control::ApplyRetention as u64;
    let size = Size::new(560.0, 235.0);
    let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
    let snapshot = |ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
                    renderer: &Renderer| {
        let mut probe = Snapshot::default();
        ui.operate(renderer, &mut probe);
        probe.finish("JobScheduler", 1.0)
    };
    let mut ui = UserInterface::build(
        view.journal_view(&runtime, None, false),
        size,
        Cache::default(),
        &mut renderer,
    );
    let initial = snapshot(&mut ui, &renderer);
    assert_eq!(
        control(&initial, JOURNAL_SEARCH_MODE.0).value(),
        Some("All fields")
    );
    assert!(control(&initial, columns).is_disabled());
    assert!(control(&initial, apply).is_disabled());
    assert_eq!(control(&initial, retention).role(), Role::TextInput);
    assert!(control(&initial, retention).supports_action(Action::SetValue));

    test_input::apply(
        &mut ui,
        &renderer,
        iced::widget::operation::focus(Id::from(format!(
            "{:?}/journal/search-mode",
            view.layout.scope
        ))),
    );
    for _ in 0..3 {
        assert!(
            test_input::press(&mut ui, &mut renderer, Key::Named(Named::Space), None).is_empty()
        );
        let open = snapshot(&mut ui, &renderer);
        let options = control(&open, JOURNAL_SEARCH_MODE_POPUP.0).children();
        assert_eq!(options.len(), 2);
        assert_eq!(
            control(&open, options[1].0).label(),
            Some("Selected columns")
        );
        assert!(control(&open, columns).is_disabled());
        assert!(
            test_input::press(&mut ui, &mut renderer, Key::Named(Named::Escape), None).is_empty()
        );
        assert!(
            !snapshot(&mut ui, &renderer)
                .nodes
                .iter()
                .any(|(node, _)| *node == JOURNAL_SEARCH_MODE_POPUP)
        );
    }

    let cache = ui.into_cache();
    runtime.update_view(
        &mut view,
        Message::JournalSearchMode(JournalSearchMode::SelectedColumns),
    );
    runtime.update_view(&mut view, Message::JournalColumns);
    runtime.update_view(&mut view, Message::EditJournalRetention("9999".into()));
    let mut ui = UserInterface::build(
        view.journal_view(&runtime, None, false),
        size,
        cache,
        &mut renderer,
    );
    let expanded = snapshot(&mut ui, &renderer);
    assert_eq!(control(&expanded, columns).role(), Role::DisclosureTriangle);
    assert_eq!(control(&expanded, columns).is_expanded(), Some(true));
    assert!(control(&expanded, apply).is_disabled());
    assert_eq!(
        control(&expanded, JOURNAL_RETENTION_INVALID.0).live(),
        Some(Live::Polite)
    );
    let job = JOURNAL_SEARCH_COLUMNS + JournalColumn::Job as u64;
    assert_eq!(
        control(&expanded, job).toggled(),
        Some(native::Toggled::True)
    );
    test_input::apply(
        &mut ui,
        &renderer,
        iced::widget::operation::focus(Id::from(format!(
            "{:?}/journal/column/{job}",
            view.layout.scope
        ))),
    );
    let space = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Space), None);
    assert!(matches!(
        space.as_slice(),
        [Message::JournalColumn(JournalColumn::Job, false)]
    ));

    let cache = ui.into_cache();
    runtime.update_view(&mut view, space.into_iter().next().unwrap());
    runtime.update_view(&mut view, Message::EditJournalRetention("14".into()));
    let mut ui = UserInterface::build(
        view.journal_view(&runtime, None, false),
        size,
        cache,
        &mut renderer,
    );
    let draft = snapshot(&mut ui, &renderer);
    assert_eq!(control(&draft, job).toggled(), Some(native::Toggled::False));
    assert_eq!(control(&draft, retention).value(), Some("14"));
    assert!(control(&draft, apply).supports_action(Action::Click));
    assert_eq!(runtime.journal_retention_days, 0);
    test_input::apply(
        &mut ui,
        &renderer,
        iced::widget::operation::focus(Control::ApplyRetention.focus(&view.layout)),
    );
    assert!(matches!(
        test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None).as_slice(),
        [Message::SaveJournalRetention]
    ));
}

#[test]
fn native_journal_openers_discard_requests_for_an_earlier_selection() {
    use iced::keyboard::{Key, key::Named};
    use iced_runtime::accessibility::{ActionRequest, Dispatch, NativeFocus, Snapshot, TreeId};
    use kortty_jobs::{FinishedRunMetadata, JobGraph, RunRecordings, SchedulerStore};

    let profile = crate::scheduler_window::tests::Profile::temporary();
    let root = profile.file().with_file_name("session-journals");
    let records: Vec<RunRecord> = (1..=2)
        .map(|id| {
            let time = format!("2026-01-01T00:00:0{id}Z");
            serde_json::from_value(serde_json::json!({
                "id": id, "job": "fixture", "job_name": "Shared job name",
                "trigger": "manual", "started_at": time, "finished_at": time,
                "outcome": "success", "blockers": [], "counted_as_run": true
            }))
            .unwrap()
        })
        .collect();
    let first = records[0].id;
    let second = records[1].id;
    let receipt = ["00000000-0000-4000-8000-000000000001".to_string()];
    SchedulerStore::open(profile.file())
        .unwrap()
        .commit_finished_runs(
            &JobGraph::<SshCommand>::new(Vec::new()).unwrap(),
            &records,
            FinishedRunMetadata {
                recordings: &[
                    (first, RunRecordings::Single([1; 16])),
                    (second, RunRecordings::Single([2; 16])),
                ],
                session_journals: &[(first, &receipt)],
                ..FinishedRunMetadata::default()
            },
        )
        .unwrap();
    let mut runtime = SchedulerWindow::open(profile.file()).unwrap();
    let mut view = runtime.new_view();
    runtime.update_view(&mut view, Message::Page(Page::Journal));
    runtime.update_view(&mut view, Message::BrowseJournalRecord(first));
    let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
    let size = Size::new(560.0, 245.0);
    let snapshot = |ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
                    renderer: &Renderer| {
        let mut probe = Snapshot::default();
        ui.operate(renderer, &mut probe);
        probe.finish("JobScheduler", 1.0)
    };
    let lookup = |tree: native::TreeUpdate, label: &str| {
        tree.nodes
            .into_iter()
            .find(|(_, node)| node.label() == Some(label))
            .unwrap()
    };
    let mut ui = UserInterface::build(
        view.journal_view(&runtime, Some(&root), true),
        size,
        Cache::default(),
        &mut renderer,
    );
    let label = "Open virtual terminal recording";
    let (old_id, old) = lookup(snapshot(&mut ui, &renderer), label);
    assert!(old.supports_action(Action::Click));
    let (_, bulk) = lookup(snapshot(&mut ui, &renderer), "Open session journals");
    assert!(bulk.supports_action(Action::Click));
    let mut pending = Dispatch::new(ActionRequest {
        target_tree: TreeId::ROOT,
        target_node: old_id,
        action: Action::Click,
        data: None,
    });
    ui.operate(&renderer, &mut pending);
    assert!(pending.finish().0);
    let cache = ui.into_cache();
    runtime.update_view(&mut view, Message::BrowseJournalRecord(second));
    assert!(
        runtime
            .selected_recording_path(&view, first, None)
            .is_none()
    );
    let mut ui = UserInterface::build(
        view.journal_view(&runtime, Some(&root), true),
        size,
        cache,
        &mut renderer,
    );
    let (new_id, new) = lookup(snapshot(&mut ui, &renderer), label);
    assert_ne!(new_id, old_id);
    assert!(new.supports_action(Action::Click));
    let (_, bulk) = lookup(snapshot(&mut ui, &renderer), "Open session journals");
    assert!(bulk.is_disabled());

    let mut messages = Vec::new();
    let _ = ui.update(
        &[iced::Event::Window(iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        ))],
        iced::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut iced::advanced::clipboard::Null,
        &mut messages,
    );
    assert!(messages.is_empty());
    let mut stale = Dispatch::new(ActionRequest {
        target_tree: TreeId::ROOT,
        target_node: old_id,
        action: Action::Click,
        data: None,
    });
    ui.operate(&renderer, &mut stale);
    assert!(!stale.finish().0);

    let mut focus = Dispatch::new(ActionRequest {
        target_tree: TreeId::ROOT,
        target_node: new_id,
        action: Action::Focus,
        data: None,
    });
    ui.operate(&renderer, &mut focus);
    ui.operate(&renderer, &mut NativeFocus::new(focus.finish().1.unwrap()));
    assert!(matches!(
        test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None).as_slice(),
        [Message::OpenRecording(run, None)] if *run == second
    ));
    drop(ui);
    runtime.update_view(&mut view, Message::SelectRecord(first));
    runtime.update_view(&mut view, Message::DeleteRecord);
    assert!(matches!(view.confirm, Some(Confirmation::DeleteRecord(_))));
    assert!(
        runtime
            .selected_recording_path(&view, first, None)
            .is_none()
    );
    assert!(runtime.selected_session_journals(&view, first).is_none());
}

#[test]
fn confirmation_focus_and_input_are_bound_to_the_current_review() {
    use iced::keyboard::{Key, key::Named};
    use iced_runtime::accessibility::{ActionRequest, Dispatch, NativeFocus, Snapshot, TreeId};
    use kortty_jobs::{DependencyMode, Job, JobGraph, SchedulerStore};

    let profile = crate::scheduler_window::tests::Profile::temporary();
    let first = JobId::new("first").unwrap();
    let command: SshCommand = serde_json::from_value(serde_json::json!({
        "host": "layout.example",
        "port": 22,
        "username": "operator",
        "key_file": profile.file().with_file_name("unused-review-key"),
        "command": "true"
    }))
    .unwrap();
    let jobs = [
        Job::new(first.clone(), "First job", command.clone()).unwrap(),
        Job::new(JobId::new("second").unwrap(), "Dependent job", command)
            .unwrap()
            .with_dependencies(DependencyMode::Gate, vec![first], None),
    ];
    SchedulerStore::open(profile.file())
        .unwrap()
        .commit_with_actions(&JobGraph::new(jobs.into()).unwrap(), &[], &[])
        .unwrap();
    let mut runtime = SchedulerWindow::open(profile.file()).unwrap();
    let mut view = runtime.new_view();
    runtime.update_view(&mut view, Message::Delete);
    let id = view.confirmation_id;
    let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
    let snapshot = |ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
                    renderer: &Renderer| {
        let mut probe = Snapshot::default();
        ui.operate(renderer, &mut probe);
        probe.finish("JobScheduler", 1.0)
    };
    let focus = |ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
                 renderer: &Renderer,
                 target_node| {
        let mut dispatch = Dispatch::new(ActionRequest {
            target_tree: TreeId::ROOT,
            target_node,
            action: Action::Focus,
            data: None,
        });
        ui.operate(renderer, &mut dispatch);
        let (matched, target) = dispatch.finish();
        assert!(matched);
        ui.operate(renderer, &mut NativeFocus::new(target.unwrap()));
    };
    let mut ui = UserInterface::build(
        view.view(&runtime, true, false, None, false, Vec::new()),
        Size::new(700.0, 440.0),
        Cache::default(),
        &mut renderer,
    );
    focus(&mut ui, &renderer, NodeId(id + 2));
    let tree = snapshot(&mut ui, &renderer);
    let dialog = tree
        .nodes
        .iter()
        .find(|(node, _)| *node == NodeId(id))
        .unwrap();
    assert_eq!(dialog.1.role(), Role::AlertDialog);
    assert!(dialog.1.is_modal());
    assert_eq!(tree.focus, NodeId(id + 2));
    assert!(
        tree.nodes
            .iter()
            .any(|(node, entry)| dialog.1.children().contains(node)
                && entry.label() == Some("These jobs will drop the dependency (Dependent job)"))
    );
    assert!(
        !tree
            .nodes
            .iter()
            .any(|(id, _)| *id == NodeId(Control::Run as u64))
    );
    assert!(test_input::press(&mut ui, &mut renderer, Key::Named(Named::Tab), None).is_empty());
    assert_eq!(snapshot(&mut ui, &renderer).focus, NodeId(id + 1));
    let approve = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None);
    assert!(
        matches!(approve.as_slice(), [Message::ConfirmationAnswer(current, true)] if *current == id)
    );
    assert!(test_input::press(&mut ui, &mut renderer, Key::Named(Named::Tab), None).is_empty());
    assert_eq!(snapshot(&mut ui, &renderer).focus, NodeId(id + 2));
    let dismiss = test_input::press(&mut ui, &mut renderer, Key::Named(Named::Escape), None);
    assert!(
        matches!(dismiss.as_slice(), [Message::ConfirmationAnswer(current, false)] if *current == id)
    );
    let cache = ui.into_cache();
    runtime.update_view(&mut view, dismiss.into_iter().next().unwrap());
    runtime.update_view(&mut view, Message::Delete);
    assert_ne!(view.confirmation_id, id);
    runtime.update_view(&mut view, approve.into_iter().next().unwrap());
    assert!(matches!(view.confirm, Some(Confirmation::Delete(..))));
    assert_eq!(runtime.scheduler.graph().jobs().len(), 2);

    let before = view.confirmation_focus();
    let id = view.confirmation_id;
    runtime.update_view(&mut view, Message::ConfirmationAnswer(id, false));
    let mut ui = UserInterface::build(
        view.view(&runtime, true, false, None, false, Vec::new()),
        Size::new(700.0, 440.0),
        cache,
        &mut renderer,
    );
    let restored = view
        .focus_after_confirmation_target(&runtime, before)
        .unwrap();
    focus(&mut ui, &renderer, restored);
    assert_eq!(snapshot(&mut ui, &renderer).focus, restored);
    let mut rebuilt = UserInterface::build(
        view.view(&runtime, true, false, None, false, Vec::new()),
        Size::new(700.0, 440.0),
        ui.into_cache(),
        &mut renderer,
    );
    assert_eq!(
        snapshot(&mut rebuilt, &renderer).focus,
        NodeId(Control::Delete as u64)
    );
}
