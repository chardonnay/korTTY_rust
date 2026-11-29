use super::super::dialog_design::keyboard_table::{self, TableKey};
use super::*;

impl Dialog {
    pub(super) fn control_id(&self, setting: Setting, primary: bool) -> widget::Id {
        self.input_target(setting, primary)
            .cloned()
            .unwrap_or_else(|| format!("settings-control-{setting:?}").into())
    }

    pub(super) fn action<'a>(
        &self,
        setting: Setting,
        content: impl Into<Element<'a, Desktop>>,
        action: Option<Desktop>,
        accept_enter: bool,
    ) -> Element<'a, Desktop> {
        let id = self.control_id(setting, action.is_some());
        keyboard_table::action_with_id(content.into(), action, accept_enter, Some(id))
    }

    pub(super) fn slider<'a, T>(
        &self,
        setting: Setting,
        range: RangeInclusive<T>,
        value: T,
        width: impl Into<Length>,
        on_change: impl Fn(T) -> Desktop + Copy + 'a,
    ) -> Element<'a, Desktop>
    where
        T: Copy + Into<u32> + TryFrom<u32> + 'a,
    {
        let min = (*range.start()).into();
        let max = (*range.end()).into();
        let current = value.into().clamp(min, max);
        // The u32 slider keeps integral settings exact; conversion back is bounded
        // by endpoints that came from the original setting's integer type.
        let change = move |number| on_change(T::try_from(number).unwrap_or(value));
        keyboard_table::control_with_id(
            slider(min..=max, current, change).width(width).into(),
            self.control_id(setting, true),
            move |key, modifiers, _| {
                if !modifiers.is_empty() {
                    return TableKey::Ignored;
                }
                let next = match key {
                    Key::Named(Named::ArrowLeft | Named::ArrowDown) => {
                        current.saturating_sub(1).max(min)
                    }
                    Key::Named(Named::ArrowRight | Named::ArrowUp) => {
                        current.saturating_add(1).min(max)
                    }
                    Key::Named(Named::Home) => min,
                    Key::Named(Named::End) => max,
                    _ => return TableKey::Ignored,
                };
                TableKey::Handled(Some(change(next)))
            },
        )
    }
}
