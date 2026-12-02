use iced::advanced::widget::operation::focusable;
use iced::{Font, Renderer};
use iced_runtime::{UserInterface, user_interface::Cache};

use super::*;
use crate::settings_search::test_input;

type Read = fn(&WindowSettings) -> bool;
type Toggle = fn(window::Id, bool) -> Message;

const SWITCHES: &[(Setting, Read, Toggle)] = &[
    (
        Setting::ClipboardWrite,
        |s| s.clipboard_write_enabled,
        Message::ClipboardWrite,
    ),
    (
        Setting::ClipboardRead,
        |s| s.clipboard_read_enabled,
        Message::ClipboardRead,
    ),
    (
        Setting::ConfirmBusyTerminalClose,
        |s| s.confirm_busy_terminal_close,
        Message::ConfirmBusyTerminalClose,
    ),
    (
        Setting::SkipTerminalGroupCloseConfirmation,
        |s| s.skip_terminal_group_close_confirmation.unwrap_or_default(),
        Message::SkipTerminalGroupCloseConfirmation,
    ),
    (
        Setting::TerminalLinkDetection,
        |s| s.terminal_link_detection_enabled,
        Message::TerminalLinkDetection,
    ),
    (
        Setting::TerminalScrollbar,
        |s| s.show_terminal_scrollbar,
        Message::TerminalScrollbar,
    ),
    (
        Setting::ScrollbackCompression,
        |s| s.scrollback_compression_enabled,
        Message::ScrollbackCompression,
    ),
    (
        Setting::SshKeepAlive,
        |s| s.ssh_keepalive_enabled,
        Message::SshKeepAlive,
    ),
    (
        Setting::SshConnectionRetries,
        |s| s.ssh_connection_retries_enabled,
        Message::SshConnectionRetries,
    ),
    (
        Setting::SshAutoReconnect,
        |s| s.ssh_auto_reconnect_enabled,
        Message::SshAutoReconnect,
    ),
    (
        Setting::CommandTimestamps,
        |s| s.command_timestamps_enabled,
        Message::CommandTimestamps,
    ),
    (
        Setting::TerminalCopyOnSelect,
        |s| s.terminal_copy_on_select_enabled,
        Message::TerminalCopyOnSelect,
    ),
    (
        Setting::TerminalDragDrop,
        |s| s.terminal_drag_drop.unwrap_or(true),
        Message::TerminalDragDrop,
    ),
    (
        Setting::AutomaticLocalShellIntegration,
        WindowSettings::automatic_local_shell_integration,
        Message::AutomaticLocalShellIntegration,
    ),
    (
        Setting::CommandMarks,
        |s| s.prompt_navigation_enabled,
        Message::CommandMarks,
    ),
    (
        Setting::CodingAgentDetection,
        |s| s.coding_agent_detection_enabled,
        Message::CodingAgentDetection,
    ),
    (
        Setting::CodingAgentAppBadge,
        |s| s.coding_agent_app_badge_enabled,
        Message::CodingAgentAppBadge,
    ),
    (
        Setting::CodingAgentDockAutomatic,
        |s| s.coding_agent_dock_automatic,
        Message::CodingAgentDockAutomatic,
    ),
    (
        Setting::CodingAgentNotifications,
        |s| s.coding_agent_notifications_enabled,
        Message::CodingAgentNotifications,
    ),
    (
        Setting::ApplicationUpdates,
        |s| s.application_updates.enabled,
        Message::ApplicationUpdates,
    ),
];

fn workspace(setting: Setting) -> (Workspace, window::Id) {
    let mut workspace = Workspace::default();
    let policy = &mut workspace.clipboard.policy;
    policy.problem = None;
    policy.read_allowed = true;
    policy.write_allowed = true;
    policy.desktop_notifications_allowed = true;
    policy.updates_allowed = true;
    let (owner, _) = workspace.open_window(false);
    let _ = workspace.open_settings(owner, Some(setting.section()));
    let id = workspace.settings.for_owner(owner).unwrap();
    (workspace, id)
}

fn search_and_space(workspace: &mut Workspace, id: window::Id, setting: Setting) -> Vec<Desktop> {
    let before =
        serde_json::to_value(&workspace.settings.0.as_ref().unwrap().draft.preferences).unwrap();
    let _ = workspace.update_settings(Message::Search(id, setting.label().into()));
    let reveal = workspace.update_settings(Message::SearchChoose(id));
    assert_eq!(
        workspace.settings.0.as_ref().unwrap().revealed,
        Some(setting)
    );
    assert_eq!(
        serde_json::to_value(&workspace.settings.0.as_ref().unwrap().draft.preferences).unwrap(),
        before,
        "searching for {setting:?} must not change the draft"
    );
    let search = workspace.settings.0.as_ref().unwrap().search_input.clone();
    let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
    let mut ui = UserInterface::build(
        workspace.settings_view(id).unwrap(),
        Size::new(900.0, 600.0),
        Cache::default(),
        &mut renderer,
    );
    ui.operate(&renderer, &mut focusable::focus(search));
    test_input::apply(&mut ui, &renderer, reveal);
    test_input::press(&mut ui, &mut renderer, Key::Named(Named::Space), Some(" "))
}

#[test]
fn search_focuses_each_settings_switch_and_space_changes_only_its_draft() {
    for &(setting, read, toggle) in SWITCHES {
        for checked in [false, true] {
            let (mut workspace, id) = workspace(setting);
            let _ = workspace.update_settings(toggle(id, checked));
            assert_eq!(
                read(&workspace.settings.0.as_ref().unwrap().draft.preferences),
                checked
            );
            let saved = serde_json::to_value(&workspace.window_settings).unwrap();
            let messages = search_and_space(&mut workspace, id, setting);
            assert_eq!(messages.len(), 1, "{setting:?}");
            assert_eq!(
                format!("{:?}", messages[0]),
                format!("{:?}", Desktop::Settings(toggle(id, !checked))),
                "{setting:?}"
            );
            assert_eq!(
                read(&workspace.settings.0.as_ref().unwrap().draft.preferences),
                checked
            );
            let _ = workspace.update(messages.into_iter().next().unwrap());
            assert_eq!(
                read(&workspace.settings.0.as_ref().unwrap().draft.preferences),
                !checked
            );
            assert_eq!(
                serde_json::to_value(&workspace.window_settings).unwrap(),
                saved,
                "{setting:?} must remain unsaved"
            );
        }
    }
}

#[test]
fn managed_switches_keep_search_focus_and_reject_keyboard_edits() {
    for &(setting, read, toggle) in SWITCHES.iter().filter(|(setting, _, _)| {
        matches!(
            setting,
            Setting::ClipboardWrite
                | Setting::ClipboardRead
                | Setting::CodingAgentNotifications
                | Setting::ApplicationUpdates
        )
    }) {
        let (mut workspace, id) = workspace(setting);
        let before = read(&workspace.settings.0.as_ref().unwrap().draft.preferences);
        let policy = &mut workspace.clipboard.policy;
        policy.read_allowed = false;
        policy.write_allowed = false;
        policy.desktop_notifications_allowed = false;
        policy.updates_allowed = false;
        let messages = search_and_space(&mut workspace, id, setting);
        assert!(
            matches!(messages.as_slice(), [Desktop::Settings(Message::Search(target, query))]
            if *target == id && query == " "),
            "{setting:?}: {messages:?}"
        );
        let _ = workspace.update_settings(toggle(id, !before));
        assert_eq!(
            read(&workspace.settings.0.as_ref().unwrap().draft.preferences),
            before
        );
    }
}
