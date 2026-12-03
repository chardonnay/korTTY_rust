use std::ops::RangeInclusive;

use iced::widget::{checkbox, column, row, rule, text, text_input, tooltip};
use iced::{Alignment, Element, Length, font, widget};

use super::super::terminal_notifications::{Edit, Preferences};
use super::{
    ClipboardPolicy, Desktop, Dialog, MAX_TERMINAL_SILENCE_SECONDS, MIN_TERMINAL_SILENCE_SECONDS,
    Message, Setting, WindowSettings, dialog_design, highlighted,
};

pub(super) const SILENCE_SECONDS: RangeInclusive<u16> =
    MIN_TERMINAL_SILENCE_SECONDS..=MAX_TERMINAL_SILENCE_SECONDS;

pub(super) fn notifications_allowed(policy: &ClipboardPolicy) -> bool {
    policy.problem.is_none() && policy.desktop_notifications_allowed
}

pub(super) fn command_seconds_editable(
    settings: &WindowSettings,
    policy: &ClipboardPolicy,
) -> bool {
    notifications_allowed(policy) && settings.prompt_navigation_enabled
}

pub(super) fn set_duration(
    seconds: &mut u16,
    invalid: &mut Option<String>,
    range: RangeInclusive<u16>,
    mut value: String,
) {
    if let Some(number) = value
        .trim()
        .parse()
        .ok()
        .filter(|number| range.contains(number))
    {
        *seconds = number;
        *invalid = None;
    } else {
        value.truncate(value.floor_char_boundary(8));
        *invalid = Some(value);
    }
}

pub(super) fn view<'a>(dialog: &'a Dialog, policy: &ClipboardPolicy) -> Element<'a, Desktop> {
    let id = dialog.id;
    let settings = &dialog.draft.preferences;
    let preferences = &settings.terminal_notifications;
    let allowed = notifications_allowed(policy);
    let command_editable = command_seconds_editable(settings, policy);
    let send = move |edit| Desktop::Settings(Message::TerminalNotifications(id, edit));
    let heading = |label| {
        text(label)
            .size(14)
            .font(dialog_design::ui_font(font::Weight::Bold))
    };
    let toggle = |label, checked, editable: bool, widget_id, edit: fn(bool) -> Edit| {
        dialog_design::keyboard_table::action_with_id(
            checkbox(checked)
                .label(label)
                .text_size(13)
                .style(dialog_design::form_checkbox)
                .on_toggle_maybe(editable.then_some(move |value| send(edit(value))))
                .into(),
            editable.then_some(send(edit(!checked))),
            false,
            Some(widget_id),
        )
    };
    let command = preferences.command_seconds.to_string();
    let silence = settings.terminal_silence_seconds.to_string();

    column![
        text("Choose which events send desktop notifications. Changes apply to open sessions after saving.").size(13),
        heading("Coding agents"),
        highlighted(
            dialog,
            Setting::CodingAgentNotifications,
            dialog.toggle_with(
                Setting::CodingAgentNotifications,
                allowed && settings.coding_agent_notifications_enabled,
                allowed.then_some(move |value| Desktop::Settings(Message::CodingAgentNotifications(id, value))),
                true,
                Some(13),
            ),
        ),
        rule::horizontal(1),
        heading("Notifications"),
        (!allowed).then(|| text("Desktop notifications are disabled by managed policy.").size(13)),
        highlighted(
            dialog,
            Setting::TerminalNotifications,
            toggle(
                "Notify when an unseen terminal rings its bell",
                allowed && preferences.bell,
                allowed,
                dialog.control_id(Setting::TerminalNotifications, allowed),
                Edit::Bell,
            ),
        ),
        toggle(
            "Notify when a long command finishes in an unseen terminal",
            allowed && preferences.command_finished,
            command_editable,
            widget::Id::new("terminal-notifications-command_finished"),
            Edit::Commands,
        ),
        duration_row(
            dialog,
            Setting::CommandNotificationSeconds,
            &command,
            dialog.command_notification_seconds_input.as_deref(),
            Preferences::COMMAND_SECONDS,
            "seconds",
            command_editable.then_some(move |value| Desktop::Settings(Message::CommandNotificationSeconds(id, value))),
        ),
        (allowed && !settings.prompt_navigation_enabled).then(|| {
            text("Enable shell integration marks in Terminal settings to configure command completion notifications.")
                .size(13)
        }),
        toggle(
            "Show desktop notifications from terminal programs (OSC 9 / 777)",
            allowed && preferences.programs,
            allowed,
            widget::Id::new("terminal-notifications-programs"),
            Edit::Programs,
        ),
        toggle(
            "Notify about AI run results and approval requests",
            allowed && preferences.ai_runs,
            allowed,
            widget::Id::new("terminal-notifications-ai_runs"),
            Edit::AiRuns,
        ),
        duration_row(
            dialog,
            Setting::SilenceThreshold,
            &silence,
            dialog.silence_seconds_input.as_deref(),
            SILENCE_SECONDS,
            "seconds without output",
            Some(move |value| Desktop::Settings(Message::SilenceSeconds(id, value))),
        ),
        text("Start monitoring a tab from its context menu. A detected coding agent suppresses its pane’s bell and program notifications while coding agent notifications are enabled.").size(13),
    ].spacing(10).into()
}

fn duration_row<'a>(
    dialog: &Dialog,
    setting: Setting,
    saved: &str,
    invalid: Option<&str>,
    range: RangeInclusive<u16>,
    unit: &'static str,
    on_change: Option<impl Fn(String) -> Desktop + Copy + 'a>,
) -> Element<'a, Desktop> {
    let input = dialog.reveal_input(
        setting,
        on_change.is_some(),
        text_input("", invalid.filter(|_| on_change.is_some()).unwrap_or(saved))
            .on_input_maybe(on_change),
    );
    let hint = format!(
        "Enter a duration between {} and {} seconds.",
        range.start(),
        range.end()
    );
    let steps = i64::from(*range.start())..=i64::from(*range.end());
    highlighted(
        dialog,
        setting,
        column![
            row![
                text(setting.label()).size(13).width(174),
                tooltip(
                    dialog_design::number_input(input, saved, steps, 1, on_change, 72.0),
                    text(hint.clone()).size(13),
                    tooltip::Position::Bottom,
                ),
                text(unit).size(13),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .wrap(),
            (invalid.is_some() && on_change.is_some())
                .then(|| text(hint).size(13).style(text::danger)),
        ]
        .spacing(5)
        .width(Length::Fill),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{Workspace, settings_window::Section};

    #[test]
    fn command_runtime_validation_reveals_the_input_and_saves_exact_seconds() -> std::io::Result<()>
    {
        let profile = crate::snippets::tests::Profile::new();
        let path = profile.0.join("window-settings.json");
        let mut workspace = Workspace::default();
        workspace.clipboard.policy = ClipboardPolicy::default();
        workspace.window_settings = WindowSettings::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Messaging));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::CommandNotificationSeconds(id, "47".into()));
        let _ = workspace.update_settings(Message::CommandNotificationSeconds(id, "3601".into()));
        let _ = workspace.update_settings(Message::Section(id, Section::Updates));
        let _ = workspace.save_settings_to(id, |_| panic!("Invalid duration must block Save"));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.section, Section::Messaging);
        assert_eq!(dialog.revealed, Some(Setting::CommandNotificationSeconds));
        assert_eq!(
            dialog
                .draft
                .preferences
                .terminal_notifications
                .command_seconds,
            47
        );
        assert_eq!(
            workspace
                .window_settings
                .terminal_notifications
                .command_seconds,
            30
        );

        let _ = workspace.update_settings(Message::CommandNotificationSeconds(id, "61".into()));
        let _ = workspace.save_settings_to(id, |settings| settings.save(&path));
        let saved = WindowSettings::read(&path)?;
        assert_eq!(saved.terminal_notifications.command_seconds, 61);
        assert!(saved.terminal_notifications.command_finished);
        assert!(workspace.settings.title(id).is_none());
        Ok(())
    }

    #[test]
    fn disabled_command_runtime_ignores_stale_input_and_does_not_block_save() {
        let mut workspace = Workspace::default();
        workspace.clipboard.policy = ClipboardPolicy::default();
        workspace.window_settings = WindowSettings::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Messaging));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::CommandNotificationSeconds(id, "0".into()));
        workspace.clipboard.policy.desktop_notifications_allowed = false;
        let _ = workspace.update_settings(Message::CommandNotificationSeconds(id, "61".into()));
        let _ = workspace.save_settings_to(id, |settings| {
            assert_eq!(settings.terminal_notifications.command_seconds, 30);
            Ok(())
        });
        assert!(workspace.settings.title(id).is_none());
    }
}
