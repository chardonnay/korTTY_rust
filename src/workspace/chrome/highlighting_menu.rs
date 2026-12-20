//! The focused pane's session-only highlight selection in the window and system menus.

use iced::widget::{button, column, row, space, text};
use iced::{Alignment, Length, Task, window};

use super::{
    Branch, Choice, ChromeColors, HighlightRules, HighlightToggle, MENU_ROW_PADDING, Message,
    OpenMenu, Workspace, WorkspaceMessage, button_style, divider, menu_row, wrap,
};

impl Workspace {
    pub(super) fn highlighting_menu_choices(&self, owner: window::Id) -> Vec<Choice> {
        let mut choices = Vec::new();
        if self.chrome_enabled(owner, HighlightToggle) {
            choices.push(Choice::Action(HighlightToggle));
            choices.extend(
                self.highlight_menu_sets(Some(owner))
                    .into_iter()
                    .map(|(token, _, _, _)| Choice::HighlightSet(token)),
            );
        }
        if self.chrome_enabled(owner, HighlightRules) {
            choices.push(Choice::Action(HighlightRules));
        }
        choices
    }

    pub(super) fn highlighting_menu_rows(
        &self,
        menu: OpenMenu,
        colors: ChromeColors,
    ) -> iced::widget::Column<'_, WorkspaceMessage> {
        let owner = menu.window;
        let row = |title: &str,
                   choice: Choice,
                   checked: bool,
                   message: Option<Message>,
                   shortcut: Option<String>| {
            let selected = message.is_some() && menu.selected == Some(choice);
            let item = button(
                row![
                    text(if checked { "✓" } else { "" }).size(13).width(15),
                    text(title.to_owned()).size(13),
                    space::horizontal(),
                    shortcut.map(|value| text(value).size(11).color(colors.muted)),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(MENU_ROW_PADDING)
            .style(move |_, status| button_style(status, colors.menu_hover, selected, colors))
            .on_press_maybe(message.map(wrap));
            menu_row(item, selected)
        };
        let enabled = self.chrome_enabled(owner, HighlightToggle);
        let mut rows = column![
            row(
                "Highlighting On",
                Choice::Action(HighlightToggle),
                self.highlight_menu_checked(owner),
                enabled.then_some(Message::Invoke(owner, HighlightToggle)),
                self.window_settings.key_bindings.menu_hint(HighlightToggle),
            ),
            divider(colors.menu_hover)
        ]
        .spacing(2);
        for (token, title, checked, separator) in self.highlight_menu_sets(Some(owner)) {
            if separator {
                rows = rows.push(divider(colors.menu_hover));
            }
            rows = rows.push(row(
                title,
                Choice::HighlightSet(token),
                checked,
                enabled.then_some(Message::ChooseHighlightSet(owner, token)),
                None,
            ));
        }
        rows.push(divider(colors.menu_hover)).push(row(
            "Manage Rule Sets…",
            Choice::Action(HighlightRules),
            false,
            self.chrome_enabled(owner, HighlightRules)
                .then_some(Message::Invoke(owner, HighlightRules)),
            None,
        ))
    }

    pub(super) fn invoke_highlight_menu(
        &mut self,
        owner: window::Id,
        token: u64,
    ) -> Task<WorkspaceMessage> {
        if self
            .chrome
            .menu
            .is_some_and(|menu| menu.window == owner && menu.branch == Some(Branch::Highlighting))
            && self.palette_can_open(owner)
            && self.choose_highlight_menu_set(owner, token)
        {
            self.chrome.dismiss(owner);
        }
        Task::none()
    }

    #[cfg(target_os = "macos")]
    pub(super) fn native_highlight_menu(&mut self, token: u64) -> Task<WorkspaceMessage> {
        if let Some((owner, _)) = self.native_focused_main_owner() {
            self.choose_highlight_menu_set(owner, token);
        }
        Task::none()
    }

    #[cfg(target_os = "macos")]
    pub(super) fn sync_native_highlighting_menu(&self) {
        use kortty_macos::HighlightMenuRow;
        let owner = self.native_focused_main_owner().map(|(owner, _)| owner);
        let enabled = owner.is_some_and(|owner| self.chrome_enabled(owner, HighlightToggle));
        let mut rows = vec![
            HighlightMenuRow::Action {
                title: "Highlighting On",
                action: HighlightToggle as u16,
                enabled,
                checked: owner.is_some_and(|owner| self.highlight_menu_checked(owner)),
            },
            HighlightMenuRow::Separator,
        ];
        for (token, title, checked, separator) in self.highlight_menu_sets(owner) {
            if separator {
                rows.push(HighlightMenuRow::Separator);
            }
            rows.push(HighlightMenuRow::Set {
                title,
                token,
                enabled,
                checked,
            });
        }
        rows.extend([
            HighlightMenuRow::Separator,
            HighlightMenuRow::Action {
                title: "Manage Rule Sets…",
                action: HighlightRules as u16,
                enabled: owner.is_some_and(|owner| self.chrome_enabled(owner, HighlightRules)),
                checked: false,
            },
        ]);
        kortty_macos::sync_highlighting_menu(&rows);
    }
}
