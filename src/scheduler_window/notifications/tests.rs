use crate::job_executor::Completion;
use crate::scheduler_window::{Message, SchedulerWindow, SshCommand};
use crate::snippets::tests::Profile;
use kortty_jobs::{Job, JobGraph, SchedulerStore};

use super::*;

#[test]
fn desktop_notices_follow_the_committed_run_and_saved_job_settings() {
    let profile = Profile::new();
    let path = profile.0.join("jobs.json");
    let job = JobId::new("desktop-notice").unwrap();
    let action: SshCommand = serde_json::from_value(serde_json::json!({
        "host": "private-host.example", "port": 22, "username": "operator",
        "key_file": profile.0.join("private-key"), "command": "exit 17",
    }))
    .unwrap();
    {
        let graph =
            JobGraph::new(vec![Job::new(job.clone(), "Maintenance", action).unwrap()]).unwrap();
        SchedulerStore::open(&path)
            .unwrap()
            .commit_with_actions(&graph, &[], &[])
            .unwrap();
    }
    let mut window = SchedulerWindow::open(path.clone()).unwrap();
    window.set_execution_allowed(true);
    let mut view = window.new_view();
    let first = window
        .update_view(&mut view, Message::Run(false))
        .pop()
        .unwrap();
    let backup = profile.0.join("previous.json");
    std::fs::rename(&path, &backup).unwrap();
    std::fs::create_dir(&path).unwrap();
    window.update_runtime(Message::Finished(Completion {
        id: first.id,
        outcome: RunOutcome::Failed {
            exit_code: Some(17),
        },
        detail: Some("Private output from private-host.example".into()),
        recording: None,
        output: None,
        swarm_report: None,
    }));
    let now = Instant::now();
    assert!(window.take_desktop_notices(now, true).is_empty());

    std::fs::remove_dir(&path).unwrap();
    std::fs::rename(backup, &path).unwrap();
    window.update_runtime(Message::Tick);
    assert!(window.store.journal_record(first.id).is_some());
    let notices = window.take_desktop_notices(now, true);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].title, "Job Maintenance");
    assert_eq!(notices[0].body, "Failed · Exit code 17 · Manual run");
    assert!(window.take_desktop_notices(now, true).is_empty());

    let repeated = window
        .update_view(&mut view, Message::Run(false))
        .pop()
        .unwrap();
    window.update_runtime(Message::Finished(Completion {
        id: repeated.id,
        outcome: RunOutcome::Failed { exit_code: None },
        detail: None,
        recording: None,
        output: None,
        swarm_report: None,
    }));
    assert!(
        window
            .take_desktop_notices(now + Duration::from_secs(59), true)
            .is_empty()
    );

    window.update_view(&mut view, Message::Page(Page::Job));
    let stamp = view.draft.notification_stamp.clone();
    let _ = window.edit_notifications(&mut view, &stamp, Edit::Setting(Field::Recovered, true));
    window.update_view(&mut view, Message::Save);

    let recovered = window
        .update_view(&mut view, Message::Run(false))
        .pop()
        .unwrap();
    window.update_runtime(Message::Finished(Completion {
        id: recovered.id,
        outcome: RunOutcome::Success,
        detail: None,
        recording: None,
        output: None,
        swarm_report: None,
    }));
    let notices = window.take_desktop_notices(now + COOLDOWN, true);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].body, "Recovered · Manual run");

    let denied = window
        .update_view(&mut view, Message::Run(false))
        .pop()
        .unwrap();
    window.update_runtime(Message::Finished(Completion {
        id: denied.id,
        outcome: RunOutcome::Blocked,
        detail: None,
        recording: None,
        output: None,
        swarm_report: None,
    }));
    assert!(
        window
            .take_desktop_notices(now + 2 * COOLDOWN, false)
            .is_empty()
    );
    assert!(
        window
            .take_desktop_notices(now + 2 * COOLDOWN, true)
            .is_empty()
    );

    drop(window);
    let reopened = SchedulerWindow::open(path).unwrap();
    assert_eq!(
        reopened
            .scheduler
            .graph()
            .job(&job)
            .unwrap()
            .action()
            .desktop_notices,
        Settings {
            recovered: true,
            ..Settings::default()
        }
    );
}

#[test]
fn outcome_edits_accumulate_and_ignore_inactive_or_replaced_drafts() {
    let profile = Profile::new();
    let mut scheduler = SchedulerWindow::open(profile.0.join("jobs.json")).unwrap();
    let mut view = scheduler.new_view();
    scheduler.update_view(&mut view, Message::Page(Page::Action));
    let stamp = view.draft.notification_stamp.clone();

    let _ = scheduler.edit_notifications(&mut view, &stamp, Edit::Setting(Field::Success, true));
    assert!(!view.dirty);
    scheduler.update_view(&mut view, Message::Page(Page::Job));
    let _ = scheduler.edit_notifications(&mut view, &stamp, Edit::Setting(Field::Success, true));
    let _ = scheduler.edit_notifications(&mut view, &stamp, Edit::Setting(Field::Blocked, false));
    assert!(view.draft.desktop_notices.success);
    assert!(!view.draft.desktop_notices.blocked);
    let _ = scheduler.edit_notifications(&mut view, &stamp, Edit::Setting(Field::Desktop, false));
    let _ = scheduler.edit_notifications(&mut view, &stamp, Edit::Setting(Field::Failed, false));
    assert!(!view.draft.desktop_notices.failed);
    assert!(view.draft.desktop_notices.warning(false).is_some());
    let _ = scheduler.edit_notifications(&mut view, &stamp, Edit::Setting(Field::Success, false));
    assert_eq!(
        view.draft.desktop_notices.warning(false),
        Some("No trigger is selected, so this job never notifies.")
    );
    scheduler.update_view(&mut view, Message::New);
    scheduler.update_view(&mut view, Message::Page(Page::Job));
    let _ = scheduler.edit_notifications(&mut view, &stamp, Edit::Setting(Field::Success, true));
    assert_eq!(view.draft.desktop_notices, Settings::default());
    assert!(!view.dirty);
}

fn destination(label: &str, digit: &str) -> webhooks::Choice {
    webhooks::Choice {
        id: digit.repeat(32),
        label: label.to_owned(),
        settings: kortty_vault::WebhookSettings::default(),
    }
}

#[test]
fn webhook_edits_keep_their_destination_and_respect_current_vault_options() {
    let profile = Profile::new();
    let mut scheduler = SchedulerWindow::open(profile.0.join("jobs.json")).unwrap();
    let mut view = scheduler.new_view();
    scheduler.update_view(&mut view, Message::Page(Page::Job));
    let stamp = view.draft.notification_stamp.clone();
    let first = destination("First destination", "a");
    let mut second = destination("Second destination", "b");
    let third = destination("Third destination", "c");
    scheduler.set_webhook_choices(vec![first.clone(), second.clone(), third.clone()]);
    for choice in [&first, &second, &third] {
        let _ = scheduler.edit_notifications(&mut view, &stamp, Edit::Add(choice.id.clone()));
    }
    let _ = scheduler.edit_notifications(&mut view, &stamp, Edit::Remove(first.id.clone()));
    let _ = scheduler.edit_notifications(
        &mut view,
        &stamp,
        Edit::Format(first.id.clone(), webhooks::Format::Slack),
    );
    let _ = scheduler.edit_notifications(&mut view, &stamp, Edit::Remove(first.id));
    let targets = &view.draft.webhook_targets;
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].credential, second.id);
    assert_eq!(targets[0].format, webhooks::Format::GenericJson);
    let _ = scheduler.edit_notifications(
        &mut view,
        &stamp,
        Edit::Format(second.id.clone(), webhooks::Format::Teams),
    );
    assert_eq!(
        view.draft.webhook_targets[0].format,
        webhooks::Format::Teams
    );
    second.settings.format = kortty_vault::WebhookFormat::Slack;
    scheduler.set_webhook_choices(vec![second.clone(), third]);
    let _ = scheduler.edit_notifications(
        &mut view,
        &stamp,
        Edit::Format(second.id.clone(), webhooks::Format::Slack),
    );
    assert_eq!(
        view.draft.webhook_targets[0].format,
        webhooks::Format::Teams
    );
    scheduler.set_webhook_choices(vec![]);
    let _ = scheduler.edit_notifications(&mut view, &stamp, Edit::Remove(second.id));
    assert_eq!(view.draft.webhook_targets.len(), 1);
}

#[test]
fn outcome_and_webhook_checkboxes_accept_ordinary_keys() {
    use crate::settings_search::test_input;
    use iced::keyboard::{Key, key::Named};
    use iced::{Font, Renderer, Size};
    use iced_runtime::{UserInterface, user_interface::Cache};

    let profile = Profile::new();
    let mut scheduler = SchedulerWindow::open(profile.0.join("jobs.json")).unwrap();
    scheduler.set_webhook_choices(vec![destination("Fixture destination", "a")]);
    let mut view = scheduler.new_view();
    scheduler.update_view(&mut view, Message::Page(Page::Job));
    scheduler.update_view(
        &mut view,
        Message::ToggleJobSection(super::super::JobSection::Notifications),
    );
    let renderer = &mut Renderer::new(Font::DEFAULT, 13.0.into());
    let mut ui = UserInterface::build(
        view.view(&scheduler, true, true, None, false, Vec::new()),
        Size::new(700.0, 440.0),
        Cache::default(),
        renderer,
    );
    test_input::apply(
        &mut ui,
        renderer,
        view.focus_notification_control(Control::Setting(Field::Success)),
    );
    let toggle = test_input::press(&mut ui, renderer, Key::Named(Named::Space), None);
    assert!(matches!(
        toggle.as_slice(),
        [Message::Notification(
            _,
            Edit::Setting(Field::Success, true)
        )]
    ));
    let id = "a".repeat(32);
    test_input::apply(
        &mut ui,
        renderer,
        view.focus_notification_control(Control::Target(&id)),
    );
    let added = test_input::press(&mut ui, renderer, Key::Named(Named::Space), None);
    assert!(
        matches!(added.as_slice(), [Message::Notification(_, Edit::Add(selected))] if selected == &id)
    );
}
