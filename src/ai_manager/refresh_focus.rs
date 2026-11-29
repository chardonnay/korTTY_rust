//! Local focus-intent invalidation and continuity for service and repair checks.

use iced::widget::Id;

use super::{
    Dialog, Message, Page, local,
    search::{Control, Setting},
};

impl Dialog {
    pub(super) fn invalidate_local_focus_for(&mut self, message: &Message) {
        let intent = match message {
            Message::Local(event) => !matches!(
                event,
                local::Message::Finished(..)
                    | local::Message::ManagedBackendLoaded(..)
                    | local::Message::PolicyEmbeddingsLoaded(..)
                    | local::Message::SourceResults(..)
                    | local::Message::HubSizeResolved(..)
                    | local::Message::RuntimeDownloadProgress(..)
                    | local::Message::HuggingFace(local::huggingface::Action::Progress(..))
            ),
            Message::Page(_)
            | Message::GeneralSection(_)
            | Message::LocalSection(_)
            | Message::Search(_)
            | Message::SearchStep(_)
            | Message::SearchChoose
            | Message::SearchEscape
            | Message::Reveal(_)
            | Message::Find
            | Message::Help
            | Message::Features(_)
            | Message::Save
            | Message::Close
            | Message::CloseAnswer(_)
            | Message::Escape
            | Message::Setup(_)
            | Message::CancelRequest => true,
            _ => false,
        };
        if intent {
            self.refresh_focus.invalidate();
            self.inventory_focus.invalidate();
            self.repair_focus.invalidate();
        }
    }

    pub(super) fn can_restore_refresh_focus(&self) -> bool {
        self.page == Page::LocalModels
            && self.search.is_empty()
            && self.close_token.is_none()
            && self.setup.is_none()
            && self.editable()
            && self.general.features_enabled
            && !self.local.busy()
            && !self.local.backend_repair_open()
            && self.runtime_review_title().is_none()
            && self.model_configuration_kind().is_none()
            && self.model_review_title().is_none()
    }

    pub(super) fn can_restore_repair_focus(&self) -> bool {
        self.page == Page::LocalModels
            && self.search.is_empty()
            && self.close_token.is_none()
            && self.setup.is_none()
            && self.editable()
            && self.general.features_enabled
            && !self.local.busy()
            && self.local.backend_repair_open()
            && self.local.can_reveal_runtime_control(
                Control::CheckRuntimeOnline,
                self.editable(),
                self.general.features_enabled,
            )
    }

    pub(super) fn repair_focus_target(&self) -> Id {
        self.revealed
            .control_id(Setting::Control(Control::CheckRuntimeOnline))
    }

    pub(super) fn refresh_focus_target(&self) -> Id {
        self.revealed
            .control_id(Setting::Control(Control::RefreshModels))
    }
}
