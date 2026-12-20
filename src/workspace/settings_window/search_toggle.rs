use super::*;

impl Dialog {
    pub(super) fn toggle<'a>(
        &self,
        setting: Setting,
        checked: bool,
        on_toggle: impl Fn(bool) -> Desktop + 'a,
    ) -> Element<'a, Desktop> {
        self.toggle_maybe(setting, checked, Some(on_toggle))
    }

    pub(super) fn toggle_maybe<'a>(
        &self,
        setting: Setting,
        checked: bool,
        on_toggle: Option<impl Fn(bool) -> Desktop + 'a>,
    ) -> Element<'a, Desktop> {
        self.toggle_with(setting, checked, on_toggle, true, None)
    }

    pub(super) fn toggle_with<'a>(
        &self,
        setting: Setting,
        checked: bool,
        on_toggle: Option<impl Fn(bool) -> Desktop + 'a>,
        primary: bool,
        text_size: Option<u16>,
    ) -> Element<'a, Desktop> {
        let action = on_toggle.as_ref().map(|toggle| toggle(!checked));
        let id = self
            .input_target(setting, primary && action.is_some())
            .cloned()
            .unwrap_or_else(|| format!("settings-toggle-{setting:?}").into());
        let mut input = checkbox(checked)
            .label(setting.label())
            .style(dialog_design::form_checkbox)
            .on_toggle_maybe(on_toggle);
        if self.journal_options {
            input = input.size(16);
        }
        if let Some(size) = text_size.or(self.journal_options.then_some(13)) {
            input = input.text_size(f32::from(size));
        }
        dialog_design::keyboard_table::action_with_id(input.into(), action, false, Some(id))
    }
}
