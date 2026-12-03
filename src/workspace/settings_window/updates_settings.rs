use iced::widget::{column, container, row, slider, text, tooltip};
use iced::{Alignment, Element, Theme, font};

use crate::application_update::Preferences;

use super::{ClipboardPolicy, Desktop, Dialog, Message, Setting, dialog_design, highlighted};

const SLIDER_WIDTH: f32 = 360.0;

pub(super) fn view<'a>(
    dialog: &'a Dialog,
    policy: &ClipboardPolicy,
    channel: String,
    status: &'a str,
) -> Element<'a, Desktop> {
    let id = dialog.id;
    let settings = &dialog.draft.preferences;
    let preferences = settings.application_updates;
    let allowed = policy.problem.is_none() && policy.updates_allowed;
    let editable = allowed && preferences.enabled;
    let change_interval =
        move |days| Desktop::Settings(Message::ApplicationUpdateInterval(id, days));
    let interval: Element<'_, Desktop> = if editable {
        dialog.slider(
            Setting::ApplicationUpdateInterval,
            Preferences::INTERVAL_DAYS,
            preferences.interval_days,
            SLIDER_WIDTH,
            change_interval,
        )
    } else {
        slider(
            Preferences::INTERVAL_DAYS,
            preferences.interval_days,
            change_interval,
        )
        .width(SLIDER_WIDTH)
        .disabled(true)
        .into()
    };
    let days = preferences.interval_days;
    let cadence = if days == 1 {
        String::from("Every day")
    } else {
        format!("Every {days} days")
    };
    let cadence = text(cadence)
        .size(13)
        .width(84)
        .style(move |theme: &Theme| text::Style {
            color: (!editable).then(|| theme.palette().text.scale_alpha(0.55)),
        });

    container(column![
        text("Update checks").size(14).font(dialog_design::ui_font(font::Weight::Bold)),
        highlighted(
            dialog,
            Setting::ApplicationUpdates,
            tooltip(
                dialog.toggle_with(
                    Setting::ApplicationUpdates,
                    allowed && preferences.enabled,
                    allowed.then_some(move |enabled| Desktop::Settings(Message::ApplicationUpdates(id, enabled))),
                    true,
                    Some(13),
                ),
                text("After saving, kortty checks its release feed in the background.").size(13),
                tooltip::Position::Bottom,
            ),
        ),
        highlighted(
            dialog,
            Setting::ApplicationUpdateInterval,
            row![
                text("Check interval").size(13).width(82),
                interval,
                cadence,
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .wrap(),
        ),
        text("Automatic checks only show a dialog when a newer compatible release is available. You can check manually in Help → About kortty.").size(13),
        (allowed && !preferences.enabled && settings.java_update_opt_in).then(|| {
            text("Your Java backup enabled automatic update checks. Enable the checkbox and save to use them in kortty.").size(13)
        }),
        text(channel).size(13),
        text(status).size(13),
    ].spacing(10))
        .max_width(680)
        .into()
}
