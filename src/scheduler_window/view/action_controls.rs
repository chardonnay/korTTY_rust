use std::borrow::Borrow;
use std::ops::RangeInclusive;

use iced::Element;
use iced::advanced::text::highlighter::PlainText;
use iced::widget::{Id, PickList, button, checkbox, text_editor, text_input};
use iced_runtime::accessibility::{self as native, Action, NodeId, Role};

use super::Message;
use crate::workspace::dialog_design::{
    accessibility, form_checkbox, form_outline, form_select, number_input, secondary_action,
};

#[derive(Clone, Copy)]
pub(in crate::scheduler_window) enum Picker {
    ActionType,
    Language,
    Snippet,
    AiProfile,
    Workflow,
    Parallelism,
    Sudo,
    JournalOutput,
    Knowledge,
    ImportedSudo,
    ArchiveFormat,
    ArchivePassword,
    DependencyMode,
    WindowStart,
    WindowEnd,
    FixedTime,
}

impl Picker {
    fn node(self) -> NodeId {
        NodeId((40 + self as u64) << 32)
    }

    pub(super) fn focus(self, scope: &Id) -> Id {
        widget_id(scope, self.node().0)
    }

    pub(in crate::scheduler_window) fn bind<'a, T, L, V>(
        self,
        scope: &Id,
        label: &'static str,
        picker: PickList<'a, T, L, V, Message>,
    ) -> PickList<'a, T, L, V, Message>
    where
        T: Clone + ToString + PartialEq,
        L: Borrow<[T]> + 'a,
        V: Borrow<T> + 'a,
    {
        let id = self.node();
        picker
            .style(form_select)
            .text_size(13)
            .padding([5, 8])
            .keyboard_navigation(self.focus(scope))
            .accessibility(id, label, NodeId(id.0 + 1), NodeId(id.0 + 2))
    }

    pub(in crate::scheduler_window) fn read_only<'a>(
        self,
        label: &str,
        value: &str,
        content: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let mut node = accessibility::named(Role::ComboBox, label);
        node.set_value(value);
        node.set_disabled();
        native::control(content, self.node(), node, None, |_| None)
    }
}

#[derive(Clone, Copy)]
#[repr(u64)]
pub(in crate::scheduler_window) enum Control {
    Command = 815,
    Script,
    Arguments,
    Question,
    ReviewAi,
    VirtualTerminal,
    TerminalColumns,
    TerminalRows,
    TerminalInterval,
    TerminalFrames,
    TerminalLimit,
    CaptureChanges,
    LimitIsSuccess,
    AdoptImportedFile,
    AdoptImportedFolder,
    AdoptImportedComparison,
    AdoptImportedReplacement,
    AdoptImportedExistingFolder,
    AdoptImportedSudoAction,
    PrivilegedReplacement,
    PrivilegedRecurringReplacement,
    ReviewPrivilegedTransfer,
    CancelTransferReview,
    ApproveTransferReview,
    SnippetSearch,
    ArchiveSources,
    ArchiveExcludes,
    ArchiveVault,
    ArchiveCompression,
    BrowseWorkingDirectory,
    BrowseRemotePath,
    BrowseRemoteDestination,
    SelectOwner,
    SelectGroup,
    PermissionsHelp,
    DependencyAge,
    ScheduleInterval,
}

impl Control {
    pub(in crate::scheduler_window) fn focus(self, scope: &Id) -> Id {
        widget_id(scope, self as u64)
    }

    pub(in crate::scheduler_window) fn editor<'a>(
        self,
        scope: &Id,
        label: &'static str,
        editor: text_editor::TextEditor<'a, PlainText, Message>,
        content: &text_editor::Content,
    ) -> Element<'a, Message> {
        let id = self as u64;
        let focus = widget_id(scope, id);
        let mut node = accessibility::named(Role::MultilineTextInput, label);
        node.set_value(content.text());
        node.add_action(Action::Focus);
        native::control(
            editor
                .id(focus.clone())
                .size(13)
                .style(|theme, status| {
                    let mut style = text_editor::default(theme, status);
                    if matches!(
                        status,
                        text_editor::Status::Active | text_editor::Status::Disabled
                    ) {
                        style.border.color = form_outline(theme);
                    }
                    style
                })
                .into(),
            NodeId(id),
            node,
            Some(focus),
            |_| None,
        )
    }

    pub(in crate::scheduler_window) fn button<'a>(
        self,
        scope: &Id,
        label: &'static str,
        message: Option<Message>,
    ) -> Element<'a, Message> {
        self.button_content(scope, label, secondary_action(label), message)
    }

    pub(in crate::scheduler_window) fn button_content<'a>(
        self,
        scope: &Id,
        label: &'static str,
        content: button::Button<'a, Message>,
        message: Option<Message>,
    ) -> Element<'a, Message> {
        let id = self as u64;
        accessibility::keyboard_press(
            content.on_press_maybe(message.clone()).into(),
            id,
            accessibility::named(Role::Button, label),
            widget_id(scope, id),
            message,
            true,
        )
    }

    pub(in crate::scheduler_window) fn toggle<'a>(
        self,
        scope: &Id,
        label: &'static str,
        value: bool,
        edit: fn(bool) -> Message,
    ) -> Element<'a, Message> {
        self.toggle_maybe(scope, label, value, Some(edit))
    }

    pub(in crate::scheduler_window) fn toggle_maybe<'a>(
        self,
        scope: &Id,
        label: &'static str,
        value: bool,
        edit: Option<fn(bool) -> Message>,
    ) -> Element<'a, Message> {
        let id = self as u64;
        accessibility::keyboard_press(
            checkbox(value)
                .label(label)
                .size(16)
                .text_size(13)
                .style(form_checkbox)
                .on_toggle_maybe(edit)
                .into(),
            id,
            accessibility::checked(Role::CheckBox, label, value),
            widget_id(scope, id),
            edit.map(|edit| edit(!value)),
            false,
        )
    }

    pub(in crate::scheduler_window) fn number<'a>(
        self,
        scope: &Id,
        label: &'static str,
        value: &'a str,
        bounds: RangeInclusive<i64>,
        edit: Option<impl Fn(String) -> Message + Copy + 'a>,
    ) -> Element<'a, Message> {
        self.number_step(scope, label, value, bounds, 1, edit)
    }

    pub(in crate::scheduler_window) fn number_step<'a>(
        self,
        scope: &Id,
        label: &'static str,
        value: &'a str,
        bounds: RangeInclusive<i64>,
        step: i64,
        edit: Option<impl Fn(String) -> Message + Copy + 'a>,
    ) -> Element<'a, Message> {
        let id = self as u64;
        let focus = widget_id(scope, id);
        let input = text_input("", value).id(focus.clone()).on_input_maybe(edit);
        let width = match self {
            Self::ScheduleInterval => 145.0,
            _ => 69.0,
        };
        accessibility::spin(
            number_input(input, value, bounds.clone(), step, edit, width),
            id,
            label,
            focus,
            value,
            accessibility::SpinRange {
                bounds,
                step,
                allow_empty: false,
            },
            edit,
        )
    }
}

fn widget_id(scope: &Id, id: u64) -> Id {
    Id::from(format!("{scope:?}/action/{id}"))
}
