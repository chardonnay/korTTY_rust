use iced::font::Weight;
use iced::keyboard::{Key, key::Named};
use iced::widget::{button, column, container, pick_list, row, text, text_input, tooltip};
use iced::{Alignment, Border, Element, Length, Size};

use super::super::appearance::{Design, Preferences};
use super::super::chat_appearance::Profile;
use super::super::dialog_design::{self, keyboard_table};
use super::super::ui_font_scale;
use super::{Desktop, Dialog, Message, Setting, frame, highlight_setting};

mod preview;

pub(super) fn view(dialog: &Dialog, display: Option<Size>, ui_scale: f32) -> Element<'_, Desktop> {
    let id = dialog.id;
    let preferences = dialog.draft.preferences.appearance;
    let design = preferences.design();
    let font = dialog_design::ui_font(Weight::Normal);
    let label = |value| text(value).size(13).font(font);
    let select = move |selected| Desktop::Settings(Message::Design(id, selected));
    let step = |setting: Setting, forward, arrow| {
        let action = select(design.step(forward));
        highlight_setting(
            dialog,
            setting,
            container(tooltip(
                dialog.action(
                    setting,
                    button(label(arrow).width(Length::Fill).center())
                        .width(35)
                        .padding([3, 5])
                        .style(frame::secondary)
                        .on_press(action.clone()),
                    Some(action),
                    true,
                ),
                label(setting.label()),
                tooltip::Position::Bottom,
            )),
        )
    };
    let controls = row![
        highlight_setting(
            dialog,
            Setting::AppDesign,
            container(
                row![
                    label("App Design:"),
                    pick_list(Design::ALL, Some(design), select)
                        .keyboard_navigation(dialog.control_id(Setting::AppDesign, true))
                        .width(220.0 * ui_scale)
                        .text_size(13)
                        .font(font)
                        .style(frame::select),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
            ),
        ),
        row![
            step(Setting::PreviousAppDesign, false, frame::PREVIOUS_ARROW),
            step(Setting::NextAppDesign, true, frame::NEXT_ARROW),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .wrap();
    let profile = pick_list(
        Profile::ALL,
        Some(preferences.chat_color_profile.unwrap_or_default()),
        move |profile| Desktop::Settings(Message::ChatColorProfile(id, profile)),
    )
    .keyboard_navigation(dialog.control_id(Setting::ChatColorProfile, true))
    .width(220.0 * ui_scale)
    .text_size(13)
    .font(font)
    .style(frame::select);
    column![
        controls,
        highlight_setting(
            dialog,
            Setting::DesignAnimations,
            container(dialog.toggle_with(
                Setting::DesignAnimations,
                preferences.animations(),
                Some(move |enabled| Desktop::Settings(Message::DesignAnimations(id, enabled))),
                true,
                Some(13),
            )),
        ),
        row![
            highlight_setting(
                dialog,
                Setting::UiFontScale,
                container(
                    row![
                        label("UI font size:"),
                        row![font_scale_stepper(dialog, preferences, display, ui_scale), label("%")]
                            .align_y(Alignment::Center)
                            .spacing(4),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(8)
                ),
            ),
            highlight_setting(
                dialog,
                Setting::UiFontScaleAuto,
                container(dialog.toggle_with(
                    Setting::UiFontScaleAuto,
                    preferences.ui_font_scale_auto.unwrap_or(false),
                    Some(move |enabled| Desktop::Settings(Message::UiFontScaleAuto(id, enabled))),
                    true,
                    Some(13),
                )),
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .wrap(),
        help("Scales menus, dialogs and labels. Terminal, editor and AI chat keep their own font sizes. Automatic scaling uses the primary display's logical size, which accounts for scaling already applied by the operating system."),
        highlight_setting(
            dialog,
            Setting::ChatColorProfile,
            container(
                row![label("Chat color profile:"), profile]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .wrap(),
            ),
        ),
        help("The app design applies to windows and dialogs. Terminal sessions and editor content keep their own colors."),
        preview::view(design),
    ]
    .spacing(14)
    .padding([0, 1])
    .into()
}

fn help(label: &'static str) -> Element<'static, Desktop> {
    container(
        text(label)
            .font(dialog_design::ui_font(Weight::Normal))
            .size(11)
            .style(text::secondary),
    )
    .max_width(460)
    .into()
}

fn font_scale_stepper(
    dialog: &Dialog,
    preferences: Preferences,
    display: Option<Size>,
    ui_scale: f32,
) -> Element<'static, Desktop> {
    let manual = !preferences.ui_font_scale_auto.unwrap_or(false);
    let percent = ui_font_scale::effective(preferences, display);
    let id = dialog.id;
    let up = (manual && percent < ui_font_scale::MAX_PERCENT)
        .then_some(Desktop::Settings(Message::UiFontScaleStep(id, true)));
    let down = (manual && percent > ui_font_scale::MIN_PERCENT)
        .then_some(Desktop::Settings(Message::UiFontScaleStep(id, false)));
    let value = container(
        text(percent.to_string())
            .size(13)
            .font(dialog_design::ui_font(Weight::Normal)),
    )
    .center_y(30)
    .width((90.0 * ui_scale) - 26.0)
    .padding([0, 8])
    .style(move |theme| {
        let status = if manual {
            text_input::Status::Active
        } else {
            text_input::Status::Disabled
        };
        let style = frame::input(theme, status);
        container::Style {
            background: Some(style.background),
            border: Border {
                radius: style.border.radius.right(0),
                ..style.border
            },
            text_color: Some(style.value),
            ..container::Style::default()
        }
    });
    keyboard_table::control_with_id_enabled(
        dialog_design::spinner(value.into(), up.clone(), down.clone()),
        dialog.control_id(Setting::UiFontScale, manual),
        manual,
        move |key, modifiers, _| {
            use keyboard_table::TableKey;
            if !modifiers.is_empty() {
                return TableKey::Ignored;
            }
            match key {
                Key::Named(Named::ArrowLeft | Named::ArrowDown) => TableKey::Handled(down.clone()),
                Key::Named(Named::ArrowRight | Named::ArrowUp) => TableKey::Handled(up.clone()),
                _ => TableKey::Ignored,
            }
        },
    )
}
