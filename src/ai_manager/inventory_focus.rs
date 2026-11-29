//! Deferred search focus for a matching installed-model inventory request.

use super::{
    Dialog, Page,
    search::{ManagedSetting, MlxSetting, Setting},
};

impl Dialog {
    pub(super) fn arm_inventory_focus(&mut self) {
        if let Some(generation) = self.local.inventory_request_generation()
            && let Some(setting) = self.revealed.setting
        {
            self.inventory_focus
                .arm(generation, self.revealed.control_id(setting));
        }
    }
    pub(super) fn can_focus_inventory(&self) -> bool {
        self.page == Page::LocalModels
            && self.search.is_empty()
            && self.editable()
            && !self.local.busy()
            && self.close_token.is_none()
            && self.setup.is_none()
            && !self.local.backend_repair_open()
            && self.runtime_review_title().is_none()
            && self.model_configuration_kind().is_none()
            && self.model_review_title().is_none()
            && matches!(
                self.revealed.setting,
                Some(Setting::Managed(ManagedSetting::Select) | Setting::Mlx(MlxSetting::Select))
            )
    }
}
