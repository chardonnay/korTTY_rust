//! Routes the AI Manager through the workspace's native window and tool-tab lifecycle.

use std::sync::Arc;
use std::time::Duration;

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::{Element, Size, Subscription, Task, window};

use crate::ai_manager::{self, Configuration, Dialog, ModelConfigurationKind, Scope};
use crate::clipboard_policy::ClipboardPolicy;
use crate::connection_store::Store;
use crate::local_ai::model_catalog;
use crate::workspace::dialog_placement::{Kind as DialogKind, escape::on_escape};

use super::{
    Message as Desktop, Workspace, settings_window::agent_design_settings::ManagerPage,
    tool_tabs::Kind,
};

mod knowledge_sync;
mod lm_studio_auto;
mod policy_auto;
mod runtime_updates;

#[cfg(test)]
mod default_profile_tests;
#[cfg(test)]
mod escape_tests;

#[derive(Clone, Debug)]
pub enum Message {
    Open(window::Id),
    OpenDesign(window::Id),
    Dialog(window::Id, Box<ai_manager::Message>),
    ChildDialog(window::Id, Box<ai_manager::Message>),
    FocusChildDialog(window::Id),
    KnowledgeSync(knowledge_sync::Event),
    LmStudioAuto(lm_studio_auto::Event),
    PolicyAuto(policy_auto::Event),
    RuntimeUpdates(runtime_updates::Event),
    ModelCatalogFinished(model_catalog::online::Completion),
}

#[derive(Default)]
pub(super) struct State {
    config: Arc<Configuration>,
    problem: Option<String>,
    surface: Option<(window::Id, Dialog)>,
    child: Option<window::Id>,
    design: ManagerPage,
    skill_rule_write: Option<u64>,
    knowledge_sync: knowledge_sync::State,
    lm_studio_auto: lm_studio_auto::State,
    policy_auto: policy_auto::State,
    runtime_updates: runtime_updates::State,
    model_catalog_refresh: Option<model_catalog::online::Cancel>,
    model_catalog_checked: bool,
}

impl State {
    pub(super) fn load() -> Self {
        match Configuration::load() {
            Ok(config) => Self {
                config: Arc::new(config),
                ..Self::default()
            },
            Err(error) => Self {
                problem: Some(format!("AI settings could not be loaded ({error}).")),
                ..Self::default()
            },
        }
    }
}

impl Workspace {
    pub(super) fn sync_ai_general_snippet_defaults(&mut self) {
        if let Some((_, dialog)) = &mut self.ai_manager.surface {
            dialog.install_snippet_defaults(super::ai_general_defaults::SnippetValues::from(
                &self.window_settings,
            ));
        }
    }

    pub(super) fn start_ai_model_catalog_refresh(&mut self) -> Task<Desktop> {
        if !self.ai_features_enabled()
            || !self.clipboard.policy.ai_model_downloads_allowed()
            || self.ai_manager.model_catalog_checked
            || self.exiting
        {
            return Task::none();
        }
        let Some(root) = self
            .ai_manager
            .config
            .saved_root()
            .map(std::path::Path::to_owned)
        else {
            return Task::none();
        };
        self.ai_manager.model_catalog_checked = true;
        let trust = match model_catalog::Trust::configured() {
            Ok(Some(trust)) => trust,
            Ok(None) => return Task::none(),
            Err(error) => {
                eprintln!("kortty: {error}");
                return Task::none();
            }
        };
        let authority_root = root.clone();
        let pending = match model_catalog::online::start(root, trust, move || {
            Configuration::require_model_catalog_refresh(&authority_root)
        }) {
            Ok(pending) => pending,
            Err(error) => {
                eprintln!("kortty: {error}");
                return Task::none();
            }
        };
        self.ai_manager.model_catalog_refresh = Some(pending.cancel);
        Task::perform(
            async move {
                pending
                    .reply
                    .recv()
                    .await
                    .unwrap_or(model_catalog::online::Completion {
                        catalog: None,
                        refresh_failed: true,
                    })
            },
            |result| Desktop::AiManager(Message::ModelCatalogFinished(result)),
        )
    }

    fn finish_ai_model_catalog_refresh(
        &mut self,
        result: model_catalog::online::Completion,
    ) -> Task<Desktop> {
        if self.ai_manager.model_catalog_refresh.take().is_none() || self.exiting {
            return Task::none();
        }
        if !self.ai_features_enabled() || !self.clipboard.policy.ai_model_downloads_allowed() {
            return Task::none();
        }
        if result.refresh_failed {
            eprintln!("kortty: The AI catalog refresh failed.");
        }
        if let Some(catalog) = result.catalog {
            self.adopt_ai_model_catalog(catalog);
        }
        Task::none()
    }

    fn adopt_ai_model_catalog(&mut self, catalog: model_catalog::Catalog) {
        if self
            .ai_manager
            .config
            .model_catalog()
            .is_some_and(|current| current.sequence() >= catalog.sequence())
        {
            return;
        }
        let catalog = Arc::new(catalog);
        let previous_vision = self.configured_automatic_journal_vision();
        Arc::make_mut(&mut self.ai_manager.config)
            .install_model_catalog(Some(Arc::clone(&catalog)));
        if let Some((_, dialog)) = &mut self.ai_manager.surface {
            dialog.install_model_catalog(Some(catalog));
        }
        self.invalidate_snippet_apply_requests();
        self.invalidate_terminal_skill_reviews();
        self.apply_ai_manager_settings(previous_vision);
    }

    pub(super) fn cancel_ai_model_catalog_refresh(&mut self) {
        self.ai_manager.model_catalog_refresh = None;
    }

    pub(super) fn show_ai_usage_issue(&mut self) {
        let Some(root) = self.ai_manager.config.saved_root() else {
            return;
        };
        if self.exiting {
            return;
        }
        let owner = self
            .windows
            .iter()
            .find_map(|(&id, window)| window.focused.then_some(id))
            .or_else(|| self.windows.keys().next().copied());
        if let Some(owner) = owner
            && crate::local_ai::take_usage_notice(root)
        {
            self.notice(owner, "AI usage could not be recorded for one or more requests. Review recorded usage in AI Manager.".into());
            self.app_logging
                .record(crate::app_logging::Event::OperationFailed);
        }
    }

    pub(super) fn ai_features_enabled(&self) -> bool {
        self.clipboard.policy.problem.is_none()
            && self.clipboard.policy.ai_allowed
            && self.ai_manager.problem.is_none()
            && self.ai_manager.config.enabled()
    }

    pub(super) fn ai_configuration(&self) -> Option<Arc<Configuration>> {
        self.ai_features_enabled()
            .then(|| Arc::clone(&self.ai_manager.config))
    }

    pub(super) fn connection_memory_configuration(&self) -> (&Configuration, bool) {
        (&self.ai_manager.config, self.ai_manager.problem.is_none())
    }

    pub(super) fn apply_connection_memory_preferences(
        &mut self,
        change: crate::ai_manager::connection_memory::PreferenceChange,
    ) {
        let vision = self.configured_automatic_journal_vision();
        if change.apply(Arc::make_mut(&mut self.ai_manager.config)) {
            if let Some((_, dialog)) = &mut self.ai_manager.surface {
                change.rebase(dialog);
            }
            self.apply_ai_manager_settings(vision);
        }
    }

    pub(super) fn ai_chat_enabled(&self) -> bool {
        self.clipboard.policy.ai_chat_allowed && self.ai_features_enabled()
    }

    pub(super) fn ai_chat_configuration(&self) -> Option<Arc<Configuration>> {
        self.ai_chat_enabled()
            .then(|| Arc::clone(&self.ai_manager.config))
    }

    pub(super) fn chat_terminal_actions(&self) -> crate::ai_manager::ChatTerminalActions {
        self.ai_manager.config.chat_terminal_actions()
    }

    pub(super) fn can_write_skill_rule(&self) -> bool {
        self.ai_manager.skill_rule_write.is_none()
            && self
                .ai_manager
                .surface
                .as_ref()
                .is_none_or(|(_, dialog)| dialog.can_write_skill_rule())
    }

    pub(super) fn reserve_skill_rule_write(&mut self, token: u64) {
        debug_assert!(self.can_write_skill_rule());
        self.ai_manager.skill_rule_write = Some(token);
        if let Some((_, dialog)) = &mut self.ai_manager.surface {
            dialog.set_skill_rule_writing(true);
        }
    }

    pub(super) fn complete_skill_rule_write(
        &mut self,
        token: u64,
        config: Option<Arc<Configuration>>,
    ) {
        if self.ai_manager.skill_rule_write != Some(token) {
            return;
        }
        self.ai_manager.skill_rule_write = None;
        if let Some((_, dialog)) = &mut self.ai_manager.surface {
            dialog.set_skill_rule_writing(false);
            if let Some(config) = &config {
                dialog.install_skill_rule_config(config);
            }
        }
        if let Some(config) = config {
            self.ai_manager.config = config;
            self.invalidate_snippet_apply_requests();
            self.invalidate_terminal_skill_reviews();
            let configuration = self.ai_configuration();
            self.configure_diagram_ai(configuration.is_some(), configuration.as_ref());
        }
    }

    #[cfg(test)]
    pub(in crate::workspace) fn set_test_ai_configuration(&mut self, config: Configuration) {
        self.ai_manager.config = Arc::new(config);
    }

    pub(super) fn manager_journal_profile_name(&self) -> Option<&str> {
        self.ai_manager.config.journal_profile_name()
    }

    pub(super) fn manager_journal_profile_ready(&self) -> bool {
        if self.uses_legacy_journal_profile() {
            return false;
        }
        self.ai_manager
            .config
            .journal_summary_server_default_id()
            .is_some()
            || matches!(self.ai_manager.config.journal_profile(false), Some(Ok(_)))
    }

    pub(super) fn uses_legacy_journal_profile(&self) -> bool {
        let preferences = &self.window_settings.journal_ai;
        (!preferences.endpoint.is_empty() || !preferences.model.is_empty())
            && (!self.ai_manager.config.journal_profile_is_explicit()
                || self.ai_manager.config.journal_profile(false).is_none())
    }

    pub(super) fn configured_journal_ai(&self, vision: bool) -> Option<crate::local_ai::Profile> {
        if !self.ai_features_enabled() {
            return None;
        }
        let preferences = &self.window_settings.journal_ai;
        if !preferences.enabled || (vision && !preferences.vision_enabled) {
            return None;
        }
        if self.uses_legacy_journal_profile() {
            if vision {
                preferences.vision_profile().ok().flatten()
            } else {
                preferences.profile().ok().flatten()
            }
        } else {
            self.ai_manager.config.journal_profile(vision)?.ok()
        }
    }

    pub(super) fn configured_automatic_journal_vision(&self) -> Option<crate::local_ai::Profile> {
        if !self.ai_features_enabled() {
            return None;
        }
        let preferences = &self.window_settings.journal_ai;
        let policy = &self.clipboard.policy;
        if self.uses_legacy_journal_profile() {
            return preferences.automatic_vision_profile(policy).ok().flatten();
        }
        if !preferences.enabled
            || !preferences.vision_enabled
            || !preferences.allows_screenshot_analysis(policy)
            || !policy
                .terminal_logging
                .journal_ai_screenshot_analysis()
                .unwrap_or(preferences.auto_screenshot_analysis)
        {
            return None;
        }
        self.ai_manager.config.journal_profile(true)?.ok()
    }

    pub(super) fn ai_manager_open(&self) -> bool {
        self.ai_manager.surface.is_some()
    }

    pub(super) fn ai_manager_id(&self) -> Option<window::Id> {
        self.ai_manager.surface.as_ref().map(|(id, _)| *id)
    }

    pub(super) fn native_ai_manager_for_owner(&self, owner: window::Id) -> Option<window::Id> {
        let id = self.ai_manager_id()?;
        (self.placed_dialog_owner(id) == Some(owner)).then_some(id)
    }

    pub(super) fn focus_ai_manager(&mut self, id: window::Id) -> Task<Desktop> {
        if self.ai_manager_id() == Some(id)
            && let Some(child) = self.ai_manager.child
        {
            return window::gain_focus(child);
        }
        self.focus_hosted_tool(id)
            .unwrap_or_else(|| window::minimize(id, false).chain(window::gain_focus(id)))
    }

    pub(super) fn ai_manager_title(&self, id: window::Id) -> Option<&'static str> {
        if self.ai_manager.child == Some(id) {
            let dialog = &self.ai_manager.surface.as_ref()?.1;
            return dialog
                .runtime_review_title()
                .or_else(|| dialog.model_configuration_kind().map(|_| "Configure"))
                .or_else(|| dialog.model_review_title())
                .or_else(|| dialog.knowledge_settings_title());
        }
        (self.ai_manager_id() == Some(id)).then_some(ai_manager::TITLE)
    }

    pub(super) fn ai_manager_view(&self, id: window::Id) -> Option<Element<'_, Desktop>> {
        if self.ai_manager.child == Some(id) {
            let dialog = &self.ai_manager.surface.as_ref()?.1;
            let view = dialog
                .runtime_review_view()
                .or_else(|| dialog.model_configuration_view())
                .or_else(|| dialog.model_review_view())
                .or_else(|| {
                    dialog.knowledge_settings_view(
                        self.credential_choices(crate::vault_window::Kind::QdrantApiKey),
                    )
                })?;
            return Some(
                on_escape(view, ai_manager::Message::Escape).map(move |event| {
                    Desktop::AiManager(Message::ChildDialog(id, Box::new(event)))
                }),
            );
        }
        let (_, dialog) = self
            .ai_manager
            .surface
            .as_ref()
            .filter(|(owner, _)| *owner == id)?;
        let view = dialog.view_with_skill_credentials(
            self.credential_choices(crate::vault_window::Kind::HuggingFaceToken),
            &self.credential_choices(crate::vault_window::Kind::SkillProviderCredential),
            self.vault.as_ref(),
            (dialog.agent_design_visible()
                && self.clipboard.policy.problem.is_none()
                && self.clipboard.policy.plugins_allowed)
                .then(|| {
                    self.ai_manager
                        .design
                        .view(&self.window_settings, id)
                        .map(|event| ai_manager::Message::AgentDesign(Box::new(event)))
                }),
        );
        Some(on_escape(view, ai_manager::Message::Escape).map(move |event| wrap(id, event)))
    }

    pub(super) fn ai_manager_subscription(&self) -> Subscription<Desktop> {
        let window = match &self.ai_manager.surface {
            Some((id, dialog)) if dialog.shows_managed_model_status() => {
                super::scheduler_access::desktop_clock(Duration::from_secs(1))
                    .with(*id)
                    .map(|(id, ())| wrap(id, ai_manager::Message::ManagedModelStatusTick))
            }
            _ => Subscription::none(),
        };
        Subscription::batch([
            window,
            self.policy_auto_subscription(),
            self.lm_studio_auto_subscription(),
            self.knowledge_sync_subscription(),
            self.runtime_updates_subscription(),
        ])
    }

    pub(super) fn ai_manager_needs_close(&self, id: window::Id) -> bool {
        self.ai_manager
            .surface
            .as_ref()
            .is_some_and(|(owner, dialog)| *owner == id && (dialog.busy() || dialog.dirty()))
    }

    pub(super) fn cancel_ai_manager_form_on_window_close(
        &mut self,
        id: window::Id,
    ) -> Option<Task<Desktop>> {
        if self.ai_manager_id() != Some(id) || self.hosted_tool_owner(id).is_some() {
            return None;
        }
        let cancel = self.ai_manager_form_cancel_action(id)?;
        Some(self.update_ai_manager(cancel))
    }

    #[cfg(target_os = "macos")]
    pub(super) fn ai_manager_form_tab_close_action(&self, owner: window::Id) -> Option<Message> {
        let id = self.active_ai_manager_tab(owner)?;
        self.ai_manager_form_cancel_action(id)
    }

    fn active_ai_manager_tab(&self, owner: window::Id) -> Option<window::Id> {
        let super::TabEntry::Tool(tool) = self.windows.get(&owner)?.active_entry()? else {
            return None;
        };
        (tool.kind == Kind::AiManager).then_some(tool.instance)
    }

    fn ai_manager_form_cancel_action(&self, id: window::Id) -> Option<Message> {
        let (surface, dialog) = self.ai_manager.surface.as_ref()?;
        if *surface != id {
            return None;
        }
        let action = dialog.child_close_message()?;
        Some(Message::Dialog(id, Box::new(action)))
    }

    pub(super) fn prompt_ai_manager_close(&mut self, id: window::Id, token: Option<u64>) {
        if let Some((owner, dialog)) = &mut self.ai_manager.surface
            && *owner == id
        {
            dialog.prompt_close(token);
        }
    }

    pub(super) fn remove_ai_manager(&mut self, id: window::Id) -> Task<Desktop> {
        if self.ai_manager_id() == Some(id) {
            self.ai_manager.surface = None;
            self.ai_manager.design = ManagerPage::default();
            if let Some(child) = self.ai_manager.child.take() {
                return self.close_placed_dialog(child);
            }
        }
        Task::none()
    }

    pub(super) fn ai_manager_child_modal(
        &self,
        owner: window::Id,
    ) -> Option<(window::Id, Desktop)> {
        let id = self.ai_manager.child?;
        (self.placed_dialog_owner(id) == Some(owner)).then(|| (id, focus_ai_manager_child(id)))
    }

    pub(super) fn close_ai_manager_child(&mut self, id: window::Id) -> Option<Task<Desktop>> {
        if self.ai_manager.child == Some(id)
            && self.ai_manager.surface.as_ref().is_some_and(|(_, dialog)| {
                dialog.model_configuration_kind().is_some() && dialog.busy()
            })
        {
            return Some(Task::none());
        }
        if !self.ai_manager_child_closed(id) {
            return None;
        }
        Some(if let Some(owner) = self.placed_dialog_owner(id) {
            self.close_placed_dialog_and_focus(id, owner)
        } else {
            self.close_placed_dialog(id)
        })
    }

    pub(super) fn ai_manager_child_closed(&mut self, id: window::Id) -> bool {
        if self.ai_manager.child != Some(id) {
            return false;
        }
        self.ai_manager.child = None;
        if let Some((_, dialog)) = &mut self.ai_manager.surface {
            dialog.cancel_knowledge_settings();
            dialog.close_runtime_review();
            dialog.cancel_model_configuration();
            dialog.cancel_model_review();
        }
        true
    }

    fn open_ai_manager_child(&mut self, manager: window::Id) -> Task<Desktop> {
        if self.ai_manager.child.is_some() {
            return Task::none();
        }
        let Some((_, dialog)) = self.ai_manager.surface.as_ref() else {
            return Task::none();
        };
        let Some(height) = child_height(dialog) else {
            return Task::none();
        };
        let (kind, width, min_size) = if dialog.runtime_versions_open() {
            (
                DialogKind::LocalRuntimeVersions,
                598.0,
                Size::new(440.0, 228.0),
            )
        } else if dialog.runtime_review_title().is_some() {
            (
                DialogKind::LocalRuntimeInstall,
                490.0,
                Size::new(420.0, 188.0),
            )
        } else if let Some(kind) = dialog.model_configuration_kind() {
            match kind {
                ModelConfigurationKind::Gguf => (
                    DialogKind::GgufModelConfiguration,
                    dialog.gguf_configuration_width(),
                    Size::new(460.0, 314.0),
                ),
                ModelConfigurationKind::Mlx => (
                    DialogKind::MlxModelConfiguration,
                    622.0,
                    Size::new(446.0, 212.0),
                ),
            }
        } else if dialog.model_review_title().is_some() {
            (DialogKind::LocalModelReview, 514.0, Size::new(430.0, 232.0))
        } else if dialog.knowledge_source_advanced_open() {
            (
                DialogKind::KnowledgeSourceAdvanced,
                526.0,
                Size::new(410.0, 200.0),
            )
        } else if dialog.knowledge_source_sync_open() {
            (
                DialogKind::KnowledgeSourceSync,
                526.0,
                Size::new(405.0, height),
            )
        } else if dialog.knowledge_source_removal_open() {
            (
                DialogKind::KnowledgeSourceRemoval,
                530.0,
                Size::new(420.0, height),
            )
        } else if dialog.knowledge_file_review_open() || dialog.knowledge_source_updates_open() {
            (
                DialogKind::KnowledgeSourceReview,
                800.0,
                Size::new(630.0, 350.0),
            )
        } else {
            (
                DialogKind::KnowledgeStoreSettings,
                668.0,
                Size::new(440.0, 170.0),
            )
        };
        let owner = self.hosted_tool_owner(manager).unwrap_or(manager);
        let (id, opened) = self.open_owned_placed_dialog(
            owner,
            kind,
            window::Settings {
                size: Size::new(width, height),
                min_size: Some(min_size),
                position: window::Position::Centered,
                exit_on_close_request: false,
                ..window::Settings::default()
            },
            Some(focus_ai_manager_child),
        );
        self.ai_manager.child = Some(id);
        opened
    }

    fn update_ai_manager_child(
        &mut self,
        id: window::Id,
        event: ai_manager::Message,
    ) -> Task<Desktop> {
        if self.ai_manager.child != Some(id) {
            return Task::none();
        }
        if matches!(event, ai_manager::Message::Escape) {
            return self.close_ai_manager_child(id).unwrap_or_else(Task::none);
        }
        let Some((manager, dialog)) = &mut self.ai_manager.surface else {
            return Task::none();
        };
        let manager = *manager;
        let previous_height = child_height(dialog);
        let task = dialog
            .update_with_vault(event, self.vault.as_ref())
            .map(move |event| wrap(manager, event));
        match child_height(dialog) {
            Some(height) if previous_height != Some(height) => task.chain(
                window::size(id)
                    .then(move |size| window::resize(id, Size::new(size.width, height))),
            ),
            Some(_) => task,
            None => self
                .close_ai_manager_child(id)
                .unwrap_or_else(Task::none)
                .chain(task),
        }
    }

    pub(super) fn ai_manager_shortcut(
        &mut self,
        id: window::Id,
        key: &Key,
        modifiers: Modifiers,
    ) -> Option<Task<Desktop>> {
        if self.ai_manager.child == Some(id) {
            let dialog = &self.ai_manager.surface.as_ref()?.1;
            return if *key == Key::Named(Named::Tab)
                && (modifiers.is_empty() || modifiers == Modifiers::SHIFT)
            {
                dialog.focus_child_next(modifiers.shift()).map(|task| {
                    task.map(move |event| {
                        Desktop::AiManager(Message::ChildDialog(id, Box::new(event)))
                    })
                })
            } else {
                None
            };
        }
        let target = self.ai_manager_id()?;
        if target != id && self.active_ai_manager_tab(id) != Some(target) {
            return None;
        }
        let command = |letter: &str| {
            modifiers.command()
                && !modifiers.alt()
                && matches!(key, Key::Character(value) if value.eq_ignore_ascii_case(letter))
        };
        let dialog = &self.ai_manager.surface.as_ref()?.1;
        if *key == Key::Named(Named::Tab) && (modifiers.is_empty() || modifiers == Modifiers::SHIFT)
        {
            return dialog
                .focus_next(modifiers.shift())
                .map(|task| task.map(move |event| wrap(target, event)));
        }
        let event = if *key == Key::Named(Named::Escape) {
            ai_manager::Message::Escape
        } else if command("f") {
            ai_manager::Message::Find
        } else if command("s") {
            ai_manager::Message::Save
        } else if command("w") {
            dialog
                .child_close_message()
                .unwrap_or(ai_manager::Message::Close)
        } else {
            return None;
        };
        Some(self.update_ai_manager(Message::Dialog(target, Box::new(event))))
    }

    pub(super) fn ai_manager_modifiers(&mut self, id: window::Id, modifiers: Modifiers) {
        if let Some(target) = self.ai_manager_id()
            && (id == target || self.hosted_tool_owner(target) == Some(id))
            && let Some((_, dialog)) = &mut self.ai_manager.surface
        {
            dialog.set_selection_modifiers(modifiers);
        }
    }

    pub(super) fn update_ai_manager(&mut self, message: Message) -> Task<Desktop> {
        let (id, mut event) = match message {
            Message::Open(owner) => return self.open_ai_manager(owner),
            Message::OpenDesign(owner) => {
                if self.exiting
                    || self.scheduler_draining
                    || !self.windows.contains_key(&owner)
                    || self.clipboard.policy.problem.is_some()
                    || !self.clipboard.policy.plugins_allowed
                {
                    return Task::none();
                }
                let opening = self.open_ai_manager(owner);
                if let Some(id) = self.ai_manager_id() {
                    let select = self.update_ai_manager(Message::Dialog(
                        id,
                        Box::new(ai_manager::Message::Page(ai_manager::Page::AgentDesign)),
                    ));
                    return opening.chain(select);
                }
                return opening;
            }
            Message::Dialog(id, event) => (id, *event),
            Message::ChildDialog(id, event) => {
                return self.update_ai_manager_child(id, *event);
            }
            Message::FocusChildDialog(id) => {
                return if self.ai_manager.child == Some(id) {
                    window::gain_focus(id)
                } else {
                    Task::none()
                };
            }
            Message::KnowledgeSync(event) => return self.update_knowledge_sync(event),
            Message::LmStudioAuto(event) => return self.update_lm_studio_auto(event),
            Message::PolicyAuto(event) => return self.update_policy_auto(event),
            Message::RuntimeUpdates(event) => return self.update_runtime_updates(event),
            Message::ModelCatalogFinished(result) => {
                return self.finish_ai_model_catalog_refresh(result);
            }
        };
        let design_allowed =
            self.clipboard.policy.problem.is_none() && self.clipboard.policy.plugins_allowed;
        let design_visible = self
            .ai_manager
            .surface
            .as_ref()
            .is_some_and(|(surface, dialog)| *surface == id && dialog.agent_design_visible());
        if let ai_manager::Message::AgentDesign(event) = event {
            let shown = self
                .hosted_tool_owner(id)
                .is_none_or(|owner| self.active_ai_manager_tab(owner) == Some(id));
            return if design_allowed && design_visible && shown {
                self.ai_manager
                    .design
                    .update(&mut self.window_settings, id, *event)
            } else {
                Task::none()
            };
        }
        if design_visible
            && matches!(
                event,
                ai_manager::Message::Escape | ai_manager::Message::Close
            )
            && self.ai_manager.design.cancel_prompt()
        {
            return Task::none();
        }
        if matches!(event, ai_manager::Message::RefreshPolicyAutoModels) {
            return Task::batch([
                self.poll_policy_auto_profiles(true),
                self.poll_lm_studio_auto(true),
            ]);
        }
        if let ai_manager::Message::Saved(Ok((saved, _)))
        | ai_manager::Message::ProfileDefaultSaved(Ok(saved)) = &mut event
            && saved.model_catalog() != self.ai_manager.config.model_catalog()
        {
            Arc::make_mut(saved)
                .install_model_catalog(self.ai_manager.config.model_catalog().cloned());
        }
        if let ai_manager::Message::Saved(Ok((saved, _)))
        | ai_manager::Message::ProfileDefaultSaved(Ok(saved)) = &mut event
            && let Ok(projected) = saved
                .as_ref()
                .clone()
                .with_policy_profiles(&ClipboardPolicy::load())
            && (projected.policy_profiles_changed(saved)
                || projected.lm_studio_auto_profiles_changed(saved))
        {
            *saved = Arc::new(projected);
        }
        if let ai_manager::Message::PolicyProfilesRefreshed(projected) = &event
            && (projected.as_ref() != self.ai_manager.config.as_ref()
                || !projected
                    .as_ref()
                    .clone()
                    .with_policy_profiles(&ClipboardPolicy::load())
                    .is_ok_and(|current| !current.policy_profiles_changed(projected)))
        {
            return Task::none();
        }
        let saved = match &event {
            ai_manager::Message::Saved(Ok((saved, _)))
            | ai_manager::Message::ProfileDefaultSaved(Ok(saved))
            | ai_manager::Message::PolicyProfilesRefreshed(saved) => Some(saved),
            _ => None,
        };
        let previous_vision = saved.map(|_| self.configured_automatic_journal_vision());
        let configuration_changed =
            saved.is_some_and(|saved| !Arc::ptr_eq(saved, &self.ai_manager.config));
        let policy_projection_changed =
            saved.is_some_and(|saved| saved.policy_profiles_changed(&self.ai_manager.config));
        let projection_only = matches!(event, ai_manager::Message::PolicyProfilesRefreshed(_))
            && policy_projection_changed
            && saved.is_some_and(|saved| saved.as_ref() == self.ai_manager.config.as_ref());
        let previous_projection = projection_only.then(|| Arc::clone(&self.ai_manager.config));
        let skill_authority_changed = saved.is_some_and(|saved| {
            saved.skills_changed(&self.ai_manager.config)
                || saved.policy_profiles_changed(&self.ai_manager.config)
        });
        let native_owner = self.hosted_tool_owner(id).unwrap_or(id);
        let Some((_, dialog)) = self
            .ai_manager
            .surface
            .as_mut()
            .filter(|(owner, _)| *owner == id)
        else {
            return Task::none();
        };
        dialog.set_agent_design_allowed(design_allowed);
        dialog.set_runtime_downloads_allowed(self.clipboard.policy.ai_runtime_downloads_allowed());
        dialog.set_model_downloads_allowed(self.clipboard.policy.ai_model_downloads_allowed());
        let event = match event {
            ai_manager::Message::Escape => dialog.escape_message(),
            event => event,
        };
        if let Some(picker) = dialog.native_file_picker(&event, native_owner) {
            return picker.map(move |event| wrap(id, event));
        }
        match event {
            ai_manager::Message::OpenCredentialVault => return self.show_vault(native_owner),
            ai_manager::Message::SaveWebCredentials => {
                if dialog.save_web_credentials(self.vault.as_mut()) {
                    self.refresh_vault_authority();
                }
                return Task::none();
            }
            ai_manager::Message::Help
                if dialog.profile_wizard_open() || dialog.guided_setup_open() =>
            {
                return Task::none();
            }
            ai_manager::Message::Help => return self.show_manual_chapter(ai_manager::TITLE),
            ai_manager::Message::Close => {
                if let Some(token) = dialog.close_token() {
                    return self.hosted_tool_close_answer(id, token, false);
                }
                return if self.hosted_tool_owner(id).is_some() {
                    self.request_hosted_tool_close(id)
                } else {
                    self.close_window(id)
                };
            }
            ai_manager::Message::CloseAnswer(approve) => {
                return match dialog.close_token() {
                    Some(token) if !approve || !dialog.busy() => {
                        self.hosted_tool_close_answer(id, token, approve)
                    }
                    _ => Task::none(),
                };
            }
            ai_manager::Message::Saved(Ok((ref saved, _)))
            | ai_manager::Message::ProfileDefaultSaved(Ok(ref saved))
            | ai_manager::Message::PolicyProfilesRefreshed(ref saved) => {
                self.ai_manager.config = Arc::clone(saved);
            }
            _ => {}
        }
        let task = dialog
            .update_with_vault(event, self.vault.as_ref())
            .map(move |event| wrap(id, event));
        let now_design_visible = dialog.agent_design_visible();
        if now_design_visible && !design_visible {
            self.ai_manager.design.entered(&self.window_settings);
        } else if design_visible && !now_design_visible {
            self.ai_manager.design.cancel_prompt();
        }
        let (snippet_defaults, history_defaults) = dialog.take_shared_default_updates();
        let dialog_changed = if let Some(child) = self.ai_manager.child
            && child_height(dialog).is_none()
        {
            self.close_ai_manager_child(child)
                .unwrap_or_else(Task::none)
        } else {
            self.open_ai_manager_child(id)
        };
        let task = dialog_changed.chain(task);
        if let Some(values) = snippet_defaults {
            self.window_settings.snippet_ai_additional_instructions = Some(values.instructions);
            self.window_settings.snippet_alternative_count = Some(values.alternatives);
            self.settings.rebase_snippet_defaults(values);
        }
        if let Some(snapshot) = history_defaults {
            self.refresh_agent_history_defaults(&snapshot);
        }
        if let Some(previous_vision) = previous_vision {
            if configuration_changed && !projection_only {
                self.invalidate_snippet_apply_requests();
            }
            if skill_authority_changed && !projection_only {
                self.invalidate_terminal_skill_reviews();
            }
            if let Some(previous) = previous_projection {
                self.preserve_journal_summary_for_policy_projection(&previous);
                self.preserve_terminal_ai_reviews_for_policy_projection(&previous);
                self.preserve_snippet_analysis_reviews_for_policy_projection(&previous);
                self.apply_ai_manager_projection(previous_vision);
            } else {
                self.apply_ai_manager_settings(previous_vision);
            }
        }
        let catalog = if configuration_changed {
            if !self.ai_features_enabled() {
                self.cancel_ai_model_catalog_refresh();
            }
            self.start_ai_model_catalog_refresh()
        } else {
            Task::none()
        };
        let models = if configuration_changed {
            self.poll_lm_studio_auto(false)
        } else {
            Task::none()
        };
        if policy_projection_changed {
            self.refresh_terminal_ai_profile_choices(&Arc::clone(&self.ai_manager.config));
            return Task::batch([task, catalog, models, self.resume_policy_auto_consumers()]);
        }
        Task::batch([task, catalog, models])
    }

    fn open_ai_manager(&mut self, owner: window::Id) -> Task<Desktop> {
        if self.exiting || self.scheduler_draining || !self.windows.contains_key(&owner) {
            return Task::none();
        }
        if let Some(catalog) = self
            .ai_manager
            .config
            .saved_root()
            .and_then(|root| model_catalog::load_cached(root).ok().flatten())
        {
            self.adopt_ai_model_catalog(catalog);
        }
        if let Some(id) = self.ai_manager_id() {
            return self.focus_ai_manager(id);
        }
        let profile = match crate::profile::root() {
            Ok(root) => root,
            Err(error) => {
                self.notice(
                    owner,
                    format!("Could not locate the AI settings profile ({error})."),
                );
                return Task::none();
            }
        };
        let installed = ClipboardPolicy::load();
        let projected = self
            .ai_manager
            .config
            .as_ref()
            .clone()
            .with_policy_profiles(&installed);
        let projected = match projected {
            Ok(projected) => projected,
            Err(error) => {
                self.notice(
                    owner,
                    format!("Could not load the policy-provided AI profiles ({error})."),
                );
                return Task::none();
            }
        };
        if projected.policy_profiles_changed(&self.ai_manager.config) {
            let previous_vision = self.configured_automatic_journal_vision();
            self.ai_manager.config = Arc::new(projected);
            self.invalidate_snippet_apply_requests();
            self.invalidate_terminal_skill_reviews();
            self.apply_ai_manager_settings(previous_vision);
        }
        let scopes = crate::profile::connections_path()
            .and_then(Store::open)
            .map(|store| memory_scopes(&store))
            .unwrap_or_default();
        let policy_allowed = self.clipboard.policy.problem.is_none()
            && self.clipboard.policy.ai_allowed
            && installed.problem.is_none()
            && installed.ai_allowed;
        let problem = self
            .ai_manager
            .problem
            .as_deref()
            .or_else(|| (!policy_allowed).then_some("AI is disabled by policy."));
        let mut dialog = Dialog::new(
            Arc::clone(&self.ai_manager.config),
            profile,
            scopes,
            problem.is_none(),
            problem,
        )
        .with_memory_policy(&self.clipboard.policy.ai_memory, problem.is_none())
        .with_web_search_policy(
            self.clipboard.policy.ai_web_search_allowed && installed.ai_web_search_allowed,
        );
        dialog.set_runtime_downloads_allowed(self.clipboard.policy.ai_runtime_downloads_allowed());
        dialog.set_model_downloads_allowed(self.clipboard.policy.ai_model_downloads_allowed());
        let open = self.open_ai_manager_surface(owner, dialog);
        Task::batch([
            open,
            self.poll_policy_auto_profiles(false),
            self.poll_lm_studio_auto(false),
        ])
    }

    fn open_ai_manager_surface(&mut self, owner: window::Id, mut dialog: Dialog) -> Task<Desktop> {
        let minimum = Size::new(760.0, 480.0);
        #[cfg(not(all(debug_assertions, feature = "dialog-preview")))]
        let size = Size::new(980.0, 640.0);
        #[cfg(all(debug_assertions, feature = "dialog-preview"))]
        let size =
            if std::env::var("KORTTY_DIALOG_PREVIEW").as_deref() == Ok("agent-design-compact") {
                minimum
            } else {
                Size::new(980.0, 640.0)
            };
        let (id, task) = if self.window_settings.open_tool_windows_as_tabs {
            let id = window::Id::unique();
            (id, self.host_tool(owner, Kind::AiManager, id))
        } else {
            self.open_modeless_placed_dialog(
                owner,
                DialogKind::AiManager,
                window::Settings {
                    size,
                    min_size: Some(minimum),
                    position: window::Position::Centered,
                    exit_on_close_request: false,
                    ..window::Settings::default()
                },
            )
        };
        dialog.set_agent_design_allowed(
            self.clipboard.policy.problem.is_none() && self.clipboard.policy.plugins_allowed,
        );
        dialog.set_skill_rule_writing(self.ai_manager.skill_rule_write.is_some());
        self.ai_manager.knowledge_sync.update_dialog(&mut dialog);
        dialog.set_runtime_update_status(self.ai_manager.runtime_updates.status());
        self.ai_manager.surface = Some((id, dialog));
        task
    }

    fn apply_ai_manager_settings(&mut self, previous_vision: Option<crate::local_ai::Profile>) {
        self.invalidate_snippet_knowledge();
        self.apply_ai_manager_projection(previous_vision);
    }

    fn apply_ai_manager_projection(&mut self, previous_vision: Option<crate::local_ai::Profile>) {
        let enabled = self.ai_features_enabled();
        let configuration = self.ai_configuration();
        self.refresh_snippet_analysis_profile_choices(configuration.as_deref());
        let chat_configuration = configuration
            .as_ref()
            .filter(|_| self.clipboard.policy.ai_chat_allowed);
        self.invalidate_terminal_ai_reviews(chat_configuration);
        self.configure_diagram_ai(enabled, configuration.as_ref());
        self.configure_ascii_ai();
        if self.configured_automatic_journal_vision() != previous_vision {
            self.renew_journal_screenshot_ai_consents();
        }
        self.cancel_obsolete_journal_screenshot_analyses();
        self.cancel_obsolete_journal_note_translations();
        if chat_configuration.is_none() {
            self.cancel_terminal_ai();
        }
        if !enabled {
            self.cancel_snippet_assistance();
            self.cancel_journal_screenshot_analyses();
            self.cancel_journal_export_ai();
        }
    }

    fn configure_diagram_ai(&mut self, enabled: bool, configuration: Option<&Arc<Configuration>>) {
        for diagram in self.diagrams.values_mut() {
            diagram.configure_ai(enabled, configuration.cloned());
        }
    }
}

fn memory_scopes(store: &Store) -> Vec<Scope> {
    store
        .connections()
        .iter()
        .map(|entry| Scope::connection(entry.id, entry.name.clone()))
        .chain(
            store
                .local_profiles()
                .iter()
                .map(|entry| Scope::connection(entry.id, format!("{} (Local shell)", entry.name))),
        )
        .chain(
            store.serial_profiles().iter().map(|entry| {
                Scope::connection(entry.id, format!("{} (Serial)", entry.display_name()))
            }),
        )
        .collect()
}

fn wrap(id: window::Id, event: ai_manager::Message) -> Desktop {
    Desktop::AiManager(Message::Dialog(id, Box::new(event)))
}

fn child_height(dialog: &Dialog) -> Option<f32> {
    dialog
        .runtime_review_height()
        .or_else(|| {
            dialog.model_configuration_kind().map(|kind| match kind {
                ModelConfigurationKind::Gguf => 403.0,
                ModelConfigurationKind::Mlx => 248.0,
            })
        })
        .or_else(|| dialog.model_review_title().map(|_| 256.0))
        .or_else(|| dialog.knowledge_settings_height())
}

fn focus_ai_manager_child(id: window::Id) -> Desktop {
    Desktop::AiManager(Message::FocusChildDialog(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_design_opens_in_the_existing_manager_and_preserves_its_draft() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_ai_manager(Message::Open(owner));
        let id = workspace.ai_manager_id().expect("AI Manager surface");
        let _ = workspace.update_ai_manager(Message::Dialog(
            id,
            Box::new(ai_manager::Message::Timeout("91".into())),
        ));
        assert!(workspace.ai_manager_needs_close(id));
        let _ = workspace.invoke_chrome(owner, super::super::chrome::Action::AgentDesign);
        assert_eq!(workspace.ai_manager_id(), Some(id));
        assert!(
            workspace
                .ai_manager
                .surface
                .as_ref()
                .unwrap()
                .1
                .agent_design_visible()
        );
        assert!(workspace.ai_manager_needs_close(id));
        assert!(workspace.ai_manager_view(id).is_some());
        workspace.clipboard.policy.plugins_allowed = false;
        let _ = workspace.update_ai_manager(Message::Dialog(
            id,
            Box::new(ai_manager::Message::Page(ai_manager::Page::AgentDesign)),
        ));
        assert!(
            !workspace
                .ai_manager
                .surface
                .as_ref()
                .unwrap()
                .1
                .agent_design_visible()
        );
    }

    #[test]
    fn ai_manager_lists_saved_ssh_local_shell_and_serial_memory_scopes() {
        use crate::connection_store::{LocalProfile, SerialProfile};
        use crate::session::SerialConnection;
        use serde_json::json;

        let fixture = crate::snippets::tests::Profile::new();
        let path = fixture.0.join("connections.json");
        let mut store = Store::open(path.clone()).unwrap();
        let ssh = store
            .save(serde_json::from_value(json!({
                "id": 0, "name": "Development", "tag": "", "emulation": "xterm-256color",
                "tunnels": [],
                "login": {"endpoint": {"host": "dev.example", "port": 22, "username": "test"}, "auth": "prompt"},
            })).unwrap())
            .unwrap();
        let save_local = |store: &mut Store, name: &str| {
            store
                .save_local(LocalProfile {
                    id: 0,
                    isolation: Default::default(),
                    name: name.to_owned(),
                    shell: Default::default(),
                    command: None,
                    working_directory: None,
                    shell_integration: false,
                    emulation: "xterm-256color".into(),
                    terminal_effect: None,
                    terminal: Default::default(),
                })
                .unwrap()
        };
        let local = save_local(&mut store, "Development");
        let other = save_local(&mut store, "Maintenance");
        let serial = store
            .save_serial(SerialProfile::new(
                "Console",
                SerialConnection {
                    device: "COM7".into(),
                    ..SerialConnection::default()
                },
                kortty_terminal::TerminalProfile::default(),
            ))
            .unwrap();
        let store = Store::open(path).unwrap();
        assert_eq!(
            memory_scopes(&store),
            [
                Scope::connection(ssh, "Development".into()),
                Scope::connection(local, "Development (Local shell)".into()),
                Scope::connection(other, "Maintenance (Local shell)".into()),
                Scope::connection(serial, "Console (Serial)".into()),
            ],
        );
    }

    #[test]
    fn explicit_legacy_journal_endpoint_precedes_the_manager_default() {
        use serde_json::json;

        let mut fixture = json!({
            "profiles": {
                "profiles": [
                    {"id": 1, "name": "Default", "model": "default"},
                    {"id": 2, "name": "Journal", "model": "journal"},
                    {"id": 3, "name": "Remote", "model": "remote",
                        "connection_mode": "remote-open-ai",
                        "endpoint": "https://example.invalid/v1",
                        "trusted_remote_endpoint": true}
                ],
                "default": 1,
                "last_id": 3
            }
        });
        let mut workspace = Workspace::default();
        let preferences = &mut workspace.window_settings.journal_ai;
        preferences.enabled = true;
        preferences.endpoint = "127.0.0.1:8091".into();
        preferences.model = "legacy".into();
        for (role, expected) in [
            (json!(null), Some("legacy")),
            (json!(99), Some("legacy")),
            (json!(2), Some("journal")),
            (json!(3), None),
            (json!("policy-missing"), None),
        ] {
            fixture["local"] = json!({"roles": [null, null, null, role]});
            workspace.set_test_ai_configuration(serde_json::from_value(fixture.clone()).unwrap());
            let chosen = workspace.configured_journal_ai(false);
            assert_eq!(
                chosen
                    .as_ref()
                    .map(|profile| profile.usage_estimate_profile().0),
                expected
            );
        }

        fixture["local"] = json!({"roles": [null, null, null, null]});
        workspace.set_test_ai_configuration(serde_json::from_value(fixture).unwrap());
        workspace.window_settings.journal_ai.endpoint.clear();
        workspace.window_settings.journal_ai.model.clear();
        let default = workspace.configured_journal_ai(false).unwrap();
        assert_eq!(default.usage_estimate_profile().0, "default");
    }

    #[test]
    fn standalone_ai_manager_keeps_modeless_owner_and_guards_its_close() {
        use iced::futures::{StreamExt, executor::block_on, future::ready};
        use iced_runtime::{Action as RuntimeAction, task, window::Action as WindowAction};

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let (other, _) = workspace.open_window(false);
        let (remaining, _) = workspace.open_window(false);
        let dialog = Dialog::new(
            Arc::clone(&workspace.ai_manager.config),
            std::env::temp_dir().join("kortty-ai-owner-test-unused"),
            Vec::new(),
            true,
            None,
        );
        let _ = workspace.open_ai_manager_surface(owner, dialog);
        let id = workspace.ai_manager_id().unwrap();
        assert_eq!(workspace.native_ai_manager_for_owner(owner), Some(id));
        assert!(workspace.owner_dialog(owner).is_none());
        assert!(workspace.hosted_tool_owner(id).is_none());

        let reopen = workspace.update(Desktop::AiManager(Message::Open(other)));
        let mut actions = task::into_stream(reopen).unwrap();
        assert!(matches!(
            block_on(actions.next()),
            Some(RuntimeAction::Window(WindowAction::Minimize(target, false))) if target == id
        ));
        assert!(matches!(
            block_on(actions.next()),
            Some(RuntimeAction::Window(WindowAction::GainFocus(target))) if target == id
        ));
        assert_eq!(workspace.native_ai_manager_for_owner(owner), Some(id));
        let _ = workspace.update(wrap(id, ai_manager::Message::Features(false)));
        assert!(workspace.ai_manager_needs_close(id));

        let _ = workspace.close_window(other);
        assert!(!workspace.windows.contains_key(&other));
        assert!(workspace.ai_manager_needs_close(id));
        let _ = workspace.close_window(owner);
        assert!(workspace.hosted_close_locks(id));
        let _ = workspace.update(wrap(id, ai_manager::Message::CloseAnswer(false)));
        assert!(workspace.windows.contains_key(&owner));
        assert!(workspace.ai_manager_needs_close(id));
        assert!(!workspace.hosted_close_locks(id));

        let _ = workspace.close_window(owner);
        let close = workspace.update(wrap(id, ai_manager::Message::CloseAnswer(true)));
        let actions = task::into_stream(close).unwrap().filter_map(|action| {
            ready(match action {
                RuntimeAction::Window(WindowAction::Close(target)) => Some(target),
                _ => None,
            })
        });
        assert_eq!(block_on(actions.collect::<Vec<_>>()), [id, owner]);
        assert!(!workspace.ai_manager_open());
        assert!(!workspace.windows.contains_key(&owner));
        assert!(workspace.windows.contains_key(&remaining));
        assert!(workspace.ai_features_enabled());
    }

    #[test]
    fn general_tab_navigation_is_scoped_to_the_active_manager_window_or_tab() {
        use crate::settings_search::test_input;
        use iced::{Font, Renderer};
        use iced_runtime::{UserInterface, user_interface::Cache};

        for hosted in [false, true] {
            let profile = crate::snippets::tests::Profile::new();
            let mut workspace = Workspace::default();
            workspace.window_settings.open_tool_windows_as_tabs = hosted;
            let (owner, _) = workspace.open_window(false);
            let (other, _) = workspace.open_window(false);
            let mut dialog = Dialog::new(
                Arc::clone(&workspace.ai_manager.config),
                profile.0.clone(),
                Vec::new(),
                true,
                None,
            );
            let _ = dialog.update(ai_manager::Message::Search(
                "default code text language".into(),
            ));
            let reveal = dialog.update(ai_manager::Message::SearchChoose);
            let _ = workspace.open_ai_manager_surface(owner, dialog);
            let id = workspace.ai_manager_id().unwrap();
            let key = Key::Named(Named::Tab);
            assert!(
                workspace
                    .ai_manager_shortcut(other, &key, Modifiers::empty())
                    .is_none()
            );
            let focus = workspace
                .ai_manager_shortcut(if hosted { owner } else { id }, &key, Modifiers::empty())
                .unwrap();
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let mut ui = UserInterface::build(
                workspace.ai_manager_view(id).unwrap(),
                Size::new(760.0, 480.0),
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(
                &mut ui,
                &renderer,
                reveal.map(move |message| wrap(id, message)),
            );
            test_input::apply(&mut ui, &renderer, focus);
            let messages =
                test_input::press(&mut ui, &mut renderer, Key::Named(Named::Space), Some(" "));
            assert!(
                matches!(messages.as_slice(), [Desktop::AiManager(Message::Dialog(target, event))] if *target == id && matches!(event.as_ref(), ai_manager::Message::SnippetInstructions(true)))
            );
        }
    }

    #[test]
    fn local_models_tab_navigation_is_scoped_to_the_active_window_or_hosted_tab() {
        use crate::settings_search::test_input;
        use iced::{Font, Renderer};
        use iced_runtime::{UserInterface, user_interface::Cache};
        for hosted in [false, true] {
            let profile = crate::snippets::tests::Profile::new();
            let mut workspace = Workspace::default();
            workspace.window_settings.open_tool_windows_as_tabs = hosted;
            let (owner, _) = workspace.open_window(false);
            let (other, _) = workspace.open_window(false);
            let mut dialog = Dialog::new(
                Arc::clone(&workspace.ai_manager.config),
                profile.0.clone(),
                Vec::new(),
                true,
                None,
            );
            let _ = dialog.update(ai_manager::Message::Search("Recommended model role".into()));
            let reveal = dialog.update(ai_manager::Message::SearchChoose);
            let _ = workspace.open_ai_manager_surface(owner, dialog);
            let id = workspace.ai_manager_id().unwrap();
            let tab = Key::Named(Named::Tab);
            assert!(
                workspace
                    .ai_manager_shortcut(other, &tab, Modifiers::empty())
                    .is_none()
            );
            let focus = workspace
                .ai_manager_shortcut(if hosted { owner } else { id }, &tab, Modifiers::empty())
                .unwrap();
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let mut ui = UserInterface::build(
                workspace.ai_manager_view(id).unwrap(),
                Size::new(800.0, 550.0),
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(&mut ui, &renderer, reveal.map(move |event| wrap(id, event)));
            test_input::apply(&mut ui, &renderer, focus);
            let messages =
                test_input::press(&mut ui, &mut renderer, Key::Named(Named::Space), None);
            assert!(messages.is_empty());
            let messages =
                test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None);
            assert!(
                matches!(messages.as_slice(), [Desktop::AiManager(Message::Dialog(target,event))] if *target==id && matches!(event.as_ref(), ai_manager::Message::Local(_)))
            );
        }
    }

    #[test]
    fn native_ai_child_tab_targets_only_its_review_and_keeps_the_child_message_route() {
        use crate::settings_search::test_input;
        use iced::{Font, Renderer};
        use iced_runtime::{UserInterface, user_interface::Cache};
        for (hosted, knowledge) in [(false, false), (true, false), (false, true), (true, true)] {
            let profile = crate::snippets::tests::Profile::new();
            let mut workspace = Workspace::default();
            workspace.window_settings.open_tool_windows_as_tabs = hosted;
            let (owner, _) = workspace.open_window(false);
            let (other, _) = workspace.open_window(false);
            let mut dialog = Dialog::new(
                Arc::clone(&workspace.ai_manager.config),
                profile.0.clone(),
                Vec::new(),
                true,
                None,
            );
            if knowledge {
                dialog.open_knowledge_form_for_test();
            } else {
                dialog.open_runtime_review_for_test();
            }
            let _ = workspace.open_ai_manager_surface(owner, dialog);
            let manager = workspace.ai_manager_id().unwrap();
            let _ = workspace.open_ai_manager_child(manager);
            let child = workspace.ai_manager.child.unwrap();
            let tab = Key::Named(Named::Tab);
            assert!(
                workspace
                    .ai_manager_shortcut(other, &tab, Modifiers::empty())
                    .is_none()
            );
            assert!(
                workspace
                    .ai_manager_shortcut(
                        if hosted { owner } else { manager },
                        &tab,
                        Modifiers::empty()
                    )
                    .is_none()
            );
            let focus = workspace
                .ai_manager_shortcut(child, &tab, Modifiers::SHIFT)
                .unwrap();
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let mut ui = UserInterface::build(
                workspace.ai_manager_view(child).unwrap(),
                Size::new(490.0, 212.0),
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(&mut ui, &renderer, focus);
            let messages =
                test_input::press(&mut ui, &mut renderer, Key::Named(Named::Space), None);
            assert!(
                matches!(messages.as_slice(),[Desktop::AiManager(Message::ChildDialog(target,event))] if *target==child && matches!(event.as_ref(),ai_manager::Message::Local(_)))
            );
            drop(ui);
            let Desktop::AiManager(event) = messages.into_iter().next().unwrap() else {
                unreachable!()
            };
            let _ = workspace.update_ai_manager(event);
            assert!(workspace.ai_manager.child.is_none());
            assert!(
                workspace
                    .ai_manager
                    .surface
                    .as_ref()
                    .unwrap()
                    .1
                    .runtime_review_title()
                    .is_none()
            );
            assert!(
                workspace
                    .ai_manager
                    .surface
                    .as_ref()
                    .unwrap()
                    .1
                    .knowledge_settings_title()
                    .is_none()
            );
        }
    }

    #[test]
    fn repair_tab_navigation_keeps_the_manager_route_and_can_cancel_its_worker() {
        use crate::settings_search::test_input;
        use iced::{Font, Renderer};
        use iced_runtime::{UserInterface, user_interface::Cache};
        for hosted in [false, true] {
            let profile = crate::snippets::tests::Profile::new();
            let mut workspace = Workspace::default();
            workspace.window_settings.open_tool_windows_as_tabs = hosted;
            let (owner, _) = workspace.open_window(false);
            let (other, _) = workspace.open_window(false);
            let mut dialog = Dialog::new(
                Arc::clone(&workspace.ai_manager.config),
                profile.0.clone(),
                Vec::new(),
                true,
                None,
            );
            let requested = dialog.open_backend_repair_for_test();
            let _ = workspace.open_ai_manager_surface(owner, dialog);
            let manager = workspace.ai_manager_id().unwrap();
            let tab = Key::Named(Named::Tab);
            assert!(
                workspace
                    .ai_manager_shortcut(other, &tab, Modifiers::empty())
                    .is_none()
            );
            let focus = workspace
                .ai_manager_shortcut(if hosted { owner } else { manager }, &tab, Modifiers::SHIFT)
                .unwrap();
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let mut ui = UserInterface::build(
                workspace.ai_manager_view(manager).unwrap(),
                Size::new(760.0, 480.0),
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(&mut ui, &renderer, focus);
            let messages =
                test_input::press(&mut ui, &mut renderer, Key::Named(Named::Space), None);
            assert!(
                matches!(messages.as_slice(),[Desktop::AiManager(Message::Dialog(id,event))] if *id==manager && matches!(event.as_ref(),ai_manager::Message::Local(_)))
            );
            drop(ui);
            let Desktop::AiManager(event) = messages.into_iter().next().unwrap() else {
                unreachable!()
            };
            let _ = workspace.update_ai_manager(event);
            assert!(requested.load(std::sync::atomic::Ordering::Acquire));
            assert!(workspace.ai_manager.surface.is_some());
        }
    }

    #[test]
    fn wizard_tab_cycles_in_its_manager_and_preserves_the_window_or_hosted_message_route() {
        use crate::settings_search::test_input;
        use iced::{Font, Renderer};
        use iced_runtime::{UserInterface, user_interface::Cache};
        for hosted in [false, true] {
            let profile = crate::snippets::tests::Profile::new();
            let mut workspace = Workspace::default();
            workspace.window_settings.open_tool_windows_as_tabs = hosted;
            let (owner, _) = workspace.open_window(false);
            let (other, _) = workspace.open_window(false);
            let mut dialog = Dialog::new(
                Arc::clone(&workspace.ai_manager.config),
                profile.0.clone(),
                Vec::new(),
                true,
                None,
            );
            dialog.open_profile_wizard_for_test();
            let _ = workspace.open_ai_manager_surface(owner, dialog);
            let manager = workspace.ai_manager_id().unwrap();
            let tab = Key::Named(Named::Tab);
            assert!(
                workspace
                    .ai_manager_shortcut(other, &tab, Modifiers::empty())
                    .is_none()
            );
            let target = if hosted { owner } else { manager };
            let next = workspace
                .ai_manager_shortcut(target, &tab, Modifiers::SHIFT)
                .unwrap();
            let cancel = workspace
                .ai_manager_shortcut(target, &tab, Modifiers::SHIFT)
                .unwrap();
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let mut ui = UserInterface::build(
                workspace.ai_manager_view(manager).unwrap(),
                Size::new(800.0, 550.0),
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(&mut ui, &renderer, next);
            test_input::apply(&mut ui, &renderer, cancel);
            let messages =
                test_input::press(&mut ui, &mut renderer, Key::Named(Named::Space), None);
            assert!(
                matches!(messages.as_slice(),[Desktop::AiManager(Message::Dialog(id,event))] if *id==manager && matches!(event.as_ref(), ai_manager::Message::Profiles(_)))
            );
            drop(ui);
            let Desktop::AiManager(event) = messages.into_iter().next().unwrap() else {
                unreachable!()
            };
            let _ = workspace.update_ai_manager(event);
            assert!(workspace.ai_manager.surface.is_some());
            assert!(
                !workspace
                    .ai_manager
                    .surface
                    .as_ref()
                    .unwrap()
                    .1
                    .profile_wizard_open()
            );
        }
    }

    #[test]
    fn ai_manager_wizard_escape_cancels_from_focused_input_in_window_and_tab() {
        use iced::advanced::clipboard;
        use iced::keyboard::{self, Location, key};
        use iced::{Event, Font, Renderer, event, mouse};
        use iced_runtime::{UserInterface, user_interface::Cache};

        let key_press = |key: Key, text: Option<&str>| {
            Event::Keyboard(keyboard::Event::KeyPressed {
                modified_key: key.clone(),
                key,
                physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                location: Location::Standard,
                modifiers: Modifiers::empty(),
                text: text.map(Into::into),
                repeat: false,
            })
        };
        for hosted in [false, true] {
            let mut workspace = Workspace::default();
            workspace.window_settings.open_tool_windows_as_tabs = hosted;
            let (owner, _) = workspace.open_window(false);
            let (other, _) = workspace.open_window(false);
            let mut dialog = Dialog::new(
                Arc::clone(&workspace.ai_manager.config),
                std::env::temp_dir().join("kortty-ai-wizard-test-unused"),
                Vec::new(),
                true,
                None,
            );
            let _ = dialog.update(ai_manager::Message::Timeout("12".into()));
            dialog.open_profile_wizard_for_test();
            let _ = dialog.update(ai_manager::Message::Search("API endpoint".into()));
            let focus = dialog.update(ai_manager::Message::SearchChoose);
            let _ = workspace.open_ai_manager_surface(owner, dialog);
            let id = workspace.ai_manager_id().unwrap();
            let escape = Key::Named(Named::Escape);
            assert!(
                workspace
                    .ai_manager_shortcut(other, &escape, Modifiers::empty())
                    .is_none()
            );
            let messages = {
                let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
                let mut interface = UserInterface::build(
                    workspace.ai_manager_view(id).unwrap(),
                    Size::new(800.0, 550.0),
                    Cache::default(),
                    &mut renderer,
                );
                crate::settings_search::test_input::apply(
                    &mut interface,
                    &renderer,
                    focus.map(move |event| wrap(id, event)),
                );
                let mut messages = Vec::new();
                let (_, statuses) = interface.update(
                    &[
                        key_press(Key::Character("x".into()), Some("x")),
                        key_press(escape, None),
                    ],
                    mouse::Cursor::Unavailable,
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                );
                assert_eq!(statuses, [event::Status::Captured; 2]);
                assert_eq!(messages.len(), 2);
                messages
            };
            assert!(matches!(messages.as_slice(), [
                Desktop::AiManager(Message::Dialog(field, edit)),
                Desktop::AiManager(Message::Dialog(form, cancel)),
            ] if *field == id && *form == id
                && matches!(edit.as_ref(), ai_manager::Message::Profiles(_))
                && matches!(cancel.as_ref(), ai_manager::Message::Escape)));
            for message in messages {
                let _ = workspace.update(message);
            }
            let (_, dialog) = workspace.ai_manager.surface.as_ref().unwrap();
            assert!(!dialog.profile_wizard_open());
            assert!(dialog.dirty());
            assert!(dialog.close_token().is_none());
        }
    }

    #[test]
    fn ai_manager_wizard_native_close_cancels_child_and_owner_close_still_checks_draft() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let mut dialog = Dialog::new(
            Arc::clone(&workspace.ai_manager.config),
            std::env::temp_dir().join("kortty-ai-wizard-test-unused"),
            Vec::new(),
            true,
            None,
        );
        let _ = dialog.update(ai_manager::Message::Timeout("12".into()));
        dialog.open_profile_wizard_for_test();
        let _ = workspace.open_ai_manager_surface(owner, dialog);
        let id = workspace.ai_manager_id().unwrap();
        let _ = workspace.update(Desktop::Window(id, window::Event::CloseRequested));
        let (_, dialog) = workspace.ai_manager.surface.as_mut().unwrap();
        assert!(!dialog.profile_wizard_open());
        assert!(dialog.dirty());
        assert!(dialog.close_token().is_none());

        dialog.open_profile_wizard_for_test();
        let _ = workspace.update(Desktop::Window(owner, window::Event::CloseRequested));
        let (_, dialog) = workspace.ai_manager.surface.as_ref().unwrap();
        assert!(dialog.profile_wizard_open());
        assert!(dialog.close_token().is_some());
        assert!(workspace.windows.contains_key(&owner));
    }

    #[test]
    fn ai_manager_busy_backend_repair_close_requests_cancel_without_parent_modal() {
        for hosted in [false, true] {
            let mut workspace = Workspace::default();
            workspace.window_settings.open_tool_windows_as_tabs = hosted;
            let (owner, _) = workspace.open_window(false);
            let mut dialog = Dialog::new(
                Arc::clone(&workspace.ai_manager.config),
                std::env::temp_dir().join("kortty-ai-repair-close-test-unused"),
                Vec::new(),
                true,
                None,
            );
            let _ = dialog.update(ai_manager::Message::Timeout("12".into()));
            let cancelled = dialog.open_backend_repair_for_test();
            dialog.set_skill_rule_writing(hosted);
            let _ = workspace.open_ai_manager_surface(owner, dialog);
            let id = workspace.ai_manager_id().unwrap();
            assert!(workspace.ai_manager_needs_close(id));
            assert!(!cancelled.load(std::sync::atomic::Ordering::Acquire));
            if hosted {
                let _ = workspace
                    .ai_manager_shortcut(owner, &Key::Character("w".into()), Modifiers::COMMAND)
                    .expect("the focused AI Manager receives its close shortcut");
            } else {
                let _ = workspace.update(Desktop::Window(id, window::Event::CloseRequested));
            }
            let (_, dialog) = workspace.ai_manager.surface.as_ref().unwrap();
            assert!(cancelled.load(std::sync::atomic::Ordering::Acquire));
            assert!(dialog.child_close_message().is_some());
            assert!(dialog.dirty());
            assert!(dialog.close_token().is_none());
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn ai_manager_wizard_native_menu_close_targets_only_the_focused_ai_surface() {
        use super::super::chrome::Action;

        for hosted in [false, true] {
            let mut workspace = Workspace::default();
            workspace.window_settings.open_tool_windows_as_tabs = hosted;
            let (owner, _) = workspace.open_window(false);
            let mut dialog = Dialog::new(
                Arc::clone(&workspace.ai_manager.config),
                std::env::temp_dir().join("kortty-ai-wizard-test-unused"),
                Vec::new(),
                true,
                None,
            );
            let _ = dialog.update(ai_manager::Message::Timeout("12".into()));
            dialog.open_profile_wizard_for_test();
            let _ = workspace.open_ai_manager_surface(owner, dialog);
            let id = workspace.ai_manager_id().unwrap();
            let (surface, close) = if hosted {
                workspace.add_tab(owner, crate::session::SessionId(42));
                let _ = workspace.update(Desktop::Window(owner, window::Event::Focused));
                let _ = workspace.native_menu(Action::CloseTab as u16);
                assert_eq!(workspace.windows[&owner].tabs.len(), 1);
                assert!(
                    workspace
                        .ai_manager
                        .surface
                        .as_ref()
                        .unwrap()
                        .1
                        .profile_wizard_open()
                );
                (owner, Action::CloseTab)
            } else {
                (id, Action::CloseWindow)
            };
            let _ = workspace.update(Desktop::Window(surface, window::Event::Focused));
            let _ = workspace.native_menu(close as u16);
            let (_, dialog) = workspace.ai_manager.surface.as_ref().unwrap();
            assert!(!dialog.profile_wizard_open());
            assert!(dialog.dirty());
            assert!(dialog.close_token().is_none());
        }
    }

    #[test]
    fn ai_manager_tool_tab_moves_and_reuses_one_draft_until_close_is_confirmed() {
        let mut workspace = Workspace::default();
        workspace.window_settings.open_tool_windows_as_tabs = true;
        let (source, _) = workspace.open_window(false);
        let (destination, _) = workspace.open_window(false);
        let id = window::Id::unique();
        workspace.ai_manager.surface = Some((
            id,
            Dialog::new(
                Arc::clone(&workspace.ai_manager.config),
                std::env::temp_dir().join("kortty-memory-test-unused"),
                Vec::new(),
                true,
                None,
            ),
        ));
        let _ = workspace.host_tool(source, Kind::AiManager, id);
        let _ = workspace.update(wrap(id, ai_manager::Message::Features(false)));
        assert!(workspace.ai_manager_needs_close(id));
        assert!(workspace.ai_features_enabled());

        let tab = workspace.hosted_tools_in(source)[0].id;
        let _ = workspace.update(Desktop::Transfer {
            from: source,
            to: Some(destination),
            tab,
        });
        let _ = workspace.update(Desktop::AiManager(Message::Open(source)));
        assert_eq!(
            workspace.hosted_tool_in(destination, Kind::AiManager),
            Some(id)
        );
        assert!(workspace.hosted_tools_in(source).is_empty());

        let _ = workspace.update(wrap(id, ai_manager::Message::Close));
        assert!(workspace.hosted_close_locks(id));
        let _ = workspace.update(wrap(id, ai_manager::Message::CloseAnswer(false)));
        assert!(workspace.ai_manager_needs_close(id));
        assert!(!workspace.hosted_close_locks(id));
        let _ = workspace.update(wrap(id, ai_manager::Message::Close));
        let _ = workspace.update(wrap(id, ai_manager::Message::CloseAnswer(true)));
        assert!(!workspace.ai_manager_open());
        assert!(workspace.hosted_tools_in(destination).is_empty());
        assert!(workspace.ai_features_enabled());
    }
}
