use iced::widget::{
    TextInput, button, checkbox, column, container, pick_list, responsive, row, scrollable, space,
    text, text_input,
};
use iced::{Alignment, Element, Length};

use crate::ai_manager::search::{ProfileAction, ProfileSetting, Reveal, Setting};
use crate::clipboard_policy::{AI_PROFILE_CREATION_DISABLED, PolicyAiProfile, PolicyAiProvider};
use crate::workspace::dialog_design;

use super::{
    ConnectionMode, Editor, Field, MAX_PROFILES, Message, ModelMode, Number, Profile, ProfileId,
    Reasoning, Section, TestState, Vision,
};
use super::{cloud, wizard};
use crate::local_ai::{self, mlx_runtime};

fn policy_connection_action(
    definition: &PolicyAiProfile,
    automatic: bool,
) -> (ProfileAction, bool) {
    if !automatic
        && definition.model.is_none()
        && matches!(
            definition.provider,
            PolicyAiProvider::Anthropic
                | PolicyAiProvider::OpenAiCompatible
                | PolicyAiProvider::LmStudio
        )
    {
        (ProfileAction::DiscoverModels, true)
    } else {
        (
            ProfileAction::TestConnection,
            definition.model.is_some() || automatic,
        )
    }
}

impl Editor {
    pub(in crate::ai_manager) fn can_reveal_profile_action(
        &self,
        action: ProfileAction,
        editable: bool,
    ) -> bool {
        let Some(profile) = self.selected() else {
            return false;
        };
        if let Some(definition) = profile.policy_definition() {
            let automatic = local_ai::Profile::supports_policy_auto_model(definition);
            let (shown, enabled) = policy_connection_action(definition, automatic);
            return editable
                && enabled
                && action == shown
                && (action != ProfileAction::TestConnection || !self.testing_profile());
        }
        let imported = profile.restore_review && profile.java_embedded_model.is_some();
        match action {
            ProfileAction::TestConnection | ProfileAction::TestCli => {
                editable
                    && !self.deleting
                    && !imported
                    && !self.testing_profile()
                    && (action == ProfileAction::TestCli) == profile.is_cli()
            }
            ProfileAction::DiscoverModels => false,
            ProfileAction::LoadModels => {
                editable
                    && !profile.is_cli()
                    && !profile.is_managed()
                    && profile.supports_model_discovery()
            }
            ProfileAction::ChooseImportedModel => imported,
            ProfileAction::RefreshManagedModels | ProfileAction::ConfirmImportedModel => {
                profile.is_managed()
                    && self.can_select_managed_model(profile, editable)
                    && (action == ProfileAction::RefreshManagedModels
                        || imported
                            && self.imported_model_review.is_none()
                            && self
                                .managed_catalog(profile)
                                .choices
                                .iter()
                                .any(|choice| choice.id == profile.model))
            }
            ProfileAction::Delete => editable && !self.deleting,
            ProfileAction::ConfirmDelete => editable && self.deleting,
            ProfileAction::CancelDelete => self.deleting,
        }
    }

    pub(in crate::ai_manager) fn reveal_profile_action(&mut self, action: ProfileAction) {
        if let Some(section) = action.section() {
            self.section = section;
        }
    }

    fn can_select_managed_model(&self, profile: &Profile, editable: bool) -> bool {
        editable
            && !self.managed_catalog(profile).loading
            && (!profile.is_mlx() || mlx_runtime::supported())
    }

    pub(in crate::ai_manager) fn view<'a>(
        &'a self,
        editable: bool,
        can_open_wizard: bool,
        creation_allowed: bool,
        catalog_dirty: bool,
        form_lock: Option<&'static str>,
        reveal: &'a Reveal,
    ) -> Element<'a, Message> {
        let profile_actions_allowed = editable && form_lock.is_none();
        if let Some(wizard) = &self.wizard {
            return self.wizard_view(wizard, profile_actions_allowed, form_lock, reveal);
        }
        let profile_actions = row![
            dialog_design::secondary_action("+  Setup wizard").on_press_maybe(
                (can_open_wizard && self.catalog.profiles.len() < MAX_PROFILES)
                    .then_some(Message::Wizard(wizard::Action::Open))
            ),
            dialog_design::secondary_action("+  Add").on_press_maybe(
                (editable && creation_allowed && self.catalog.profiles.len() < MAX_PROFILES)
                    .then_some(Message::Add)
            ),
            dialog_design::secondary_action("Refresh").on_press(Message::Refresh),
            (!creation_allowed && form_lock != Some(AI_PROFILE_CREATION_DISABLED))
                .then(|| text(AI_PROFILE_CREATION_DISABLED).size(13)),
        ]
        .spacing(8)
        .wrap();
        let list = self
            .catalog
            .entries()
            .fold(column![].spacing(4), |list, profile| {
                let name = if profile.name.trim().is_empty() {
                    "Unnamed profile"
                } else {
                    profile.name.as_str()
                };
                let mut label = name.to_owned();
                if profile.policy_definition().is_some() {
                    label.push_str(" · Managed");
                }
                if self.catalog.is_marked_default(profile.id) {
                    label.push_str(" · Default");
                }
                if self
                    .catalog
                    .server_selected_chat_default
                    .is_some_and(|id| ProfileId::from(id) == profile.id)
                {
                    label.push_str(" · Terminal Chat default");
                }
                if profile.restore_review && profile.java_embedded_model.is_some() {
                    label.push_str(" · Needs model review");
                }
                let selected = self.selected == Some(profile.id);
                list.push(
                    button(text(label).size(13).wrapping(text::Wrapping::WordOrGlyph))
                        .width(Length::Fill)
                        .padding([5, 8])
                        .style(move |theme, status| {
                            if dialog_design::is_normal(theme) {
                                let mut style = button::text(theme, status);
                                if selected {
                                    style.background =
                                        dialog_design::table_row(theme, true, false).background;
                                }
                                style
                            } else if selected {
                                button::primary(theme, status)
                            } else {
                                button::secondary(theme, status)
                            }
                        })
                        .on_press(Message::Select(profile.id)),
                )
            });
        let list = scrollable(list).height(Length::Fill).width(175);
        let body: Element<'_, Message> = match self.selected() {
            Some(profile) if let Some(definition) = profile.policy_definition() => self
                .policy_profile_form(
                    profile,
                    definition,
                    profile_actions_allowed,
                    editable,
                    form_lock,
                    reveal,
                )
                .into(),
            Some(profile) => responsive(move |size| {
                self.profile_form(
                    profile,
                    profile_actions_allowed,
                    form_lock,
                    reveal,
                    size.height < 200.0,
                )
                .into()
            })
            .into(),
            None => responsive(move |size| {
                self.empty_profile(
                    editable && catalog_dirty,
                    form_lock,
                    reveal,
                    size.height < 200.0,
                )
                .into()
            })
            .into(),
        };
        let content = row![list, container(body).width(Length::Fill)]
            .spacing(18)
            .height(Length::Fill);
        column![profile_actions, content]
            .padding(6)
            .spacing(10)
            .height(Length::Fill)
            .into()
    }

    fn empty_profile<'a>(
        &'a self,
        can_save: bool,
        form_lock: Option<&'static str>,
        reveal: &Reveal,
        compact: bool,
    ) -> iced::widget::Column<'a, Message> {
        use ProfileSetting::*;
        let name = disabled_value("", Length::Fill);
        let default = checkbox(false)
            .label(ProfileSetting::Default.title())
            .size(16)
            .style(dialog_design::form_checkbox)
            .text_size(13);
        let header = profile_heading(name, Some(default.into()));
        let form = match self.section {
            Section::Connection => column![
                profile_row(
                    Connection.title(),
                    disabled_value("Local OpenAI-compatible API", 235)
                ),
                profile_row(Endpoint.title(), disabled_value("", Length::Fill)),
                profile_row(Credential.title(), disabled_value("", Length::Fill)),
                profile_row(
                    "",
                    checkbox(false)
                        .label("Trust this local endpoint with an API key")
                        .size(16)
                        .style(dialog_design::form_checkbox)
                        .text_size(13)
                ),
            ]
            .spacing(10)
            .into(),
            Section::Model => column![
                profile_row(Model.title(), disabled_value("", 260)),
                profile_row(Reasoning.title(), disabled_value("Model default", 220)),
                profile_row(Vision.title(), disabled_value("Auto (detect)", 220)),
                profile_row(
                    PromptPreset.title(),
                    disabled_value("Auto (model detection)", 220)
                ),
            ]
            .spacing(10)
            .into(),
            Section::Limits => column![
                profile_row(SelectionLimit.title(), disabled_value("1000000", 125)),
                unset_override(Timeout, "Override timeout", "1"),
                unset_override(OutputLimit, "Override limit", "16000"),
            ]
            .spacing(10)
            .into(),
            Section::Budget => self.budget(None, false, reveal),
        };
        let actions = row![
            dialog_design::secondary_action("Test connection").style(dialog_design::form_button),
            space::horizontal(),
            dialog_design::secondary_action("Delete").style(dialog_design::form_button),
            profile_save_button(can_save),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into();
        profile_layout(
            self.editor_header(header, form_lock),
            form,
            actions,
            compact,
            reveal,
        )
    }

    fn budget<'a>(
        &'a self,
        profile: Option<&'a Profile>,
        editable: bool,
        reveal: &Reveal,
    ) -> Element<'a, Message> {
        let tokenizer = if let Some(profile) = profile {
            field(
                reveal,
                ProfileSetting::Tokenizer,
                choice(
                    reveal,
                    ProfileSetting::Tokenizer,
                    local_ai::Tokenizer::ALL,
                    profile.tokenizer,
                    editable,
                    Message::Tokenizer,
                ),
            )
        } else {
            profile_row(
                ProfileSetting::Tokenizer.title(),
                disabled_value("Estimate", 164),
            )
        };
        column![tokenizer, self.usage.view(profile, editable, reveal)]
            .spacing(10)
            .into()
    }

    fn editor_header<'a>(
        &'a self,
        heading: impl Into<Element<'a, Message>>,
        form_lock: Option<&'static str>,
    ) -> iced::widget::Column<'a, Message> {
        let sections = row![
            section("Connection", Section::Connection, self.section),
            section("Model & capabilities", Section::Model, self.section),
            section("Limits & timeouts", Section::Limits, self.section),
            section("Budget & usage", Section::Budget, self.section),
        ]
        .spacing(2)
        .wrap();
        column![
            heading.into(),
            self.test_result_view(),
            form_lock.map(|notice| text(notice).size(13)),
            self.status.as_deref().map(|status| text(status).size(13)),
            container(sections)
                .width(Length::Fill)
                .style(dialog_design::sidebar),
        ]
        .spacing(8)
    }

    pub(super) fn test_result_view(&self) -> Option<Element<'_, Message>> {
        let result = self.test_result()?;
        Some(
            container(scrollable(
                text(result.message.as_str())
                    .size(13)
                    .font(dialog_design::ui_font(iced::font::Weight::Bold))
                    .wrapping(text::Wrapping::WordOrGlyph),
            ))
            .padding([6, 8])
            .width(Length::Fill)
            .max_height(52)
            .style(move |theme: &iced::Theme| {
                let palette = theme.extended_palette();
                let pair = match result.state {
                    TestState::Running | TestState::Cancelled => palette.background.weak,
                    TestState::Passed => palette.success.weak,
                    TestState::Failed => palette.danger.weak,
                };
                container::Style::default()
                    .background(pair.color)
                    .color(pair.text)
            })
            .into(),
        )
    }

    fn policy_profile_form<'a>(
        &'a self,
        profile: &'a Profile,
        definition: &'a PolicyAiProfile,
        actions_allowed: bool,
        can_read_usage: bool,
        form_lock: Option<&'static str>,
        reveal: &Reveal,
    ) -> iced::widget::Column<'a, Message> {
        let provider = match definition.provider {
            PolicyAiProvider::Anthropic => "Anthropic",
            PolicyAiProvider::OpenAiCompatible => "OpenAI-compatible",
            PolicyAiProvider::LmStudio => "LM Studio",
            PolicyAiProvider::EmbeddedLlama => "Embedded llama.cpp",
            PolicyAiProvider::EmbeddedMlx => "Embedded Apple MLX",
        };
        let destination = profile
            .destination()
            .unwrap_or_else(|_| "Unavailable".into());
        let credential = if definition.encrypted_key.is_some() {
            "•••••••• · Provided by your organization"
        } else {
            "None configured"
        };
        let automatic = local_ai::Profile::supports_policy_auto_model(definition);
        let (target, action_enabled) = policy_connection_action(definition, automatic);
        let can_discover = target == ProfileAction::DiscoverModels;
        let discovered = (can_discover && !self.models.is_empty()).then(|| {
            let models = column(
                self.models
                    .iter()
                    .take(5)
                    .map(|model| text(model).wrapping(text::Wrapping::WordOrGlyph).into()),
            )
            .spacing(4);
            policy_field(
                reveal,
                ProfileSetting::AvailableModels,
                "Discovered models",
                column![
                    text(format!("{} available", self.models.len())).size(13),
                    models
                ]
                .spacing(4),
            )
        });
        let id = profile.id;
        let default = self.catalog.is_marked_default(id);
        let is_default = checkbox(default)
            .label(ProfileSetting::Default.title())
            .on_toggle_maybe(
                (actions_allowed && self.can_set_default(id))
                    .then_some(move |_| Message::SetDefault(id)),
            );
        let details = column![
            text("Managed by your organization").size(13),
            policy_field(
                reveal,
                ProfileSetting::Name,
                "Profile name",
                text(&profile.name).wrapping(text::Wrapping::WordOrGlyph)
            ),
            policy_field(
                reveal,
                ProfileSetting::Connection,
                "Provider",
                text(provider)
            ),
            policy_field(
                reveal,
                ProfileSetting::Endpoint,
                "Destination",
                text(destination).wrapping(text::Wrapping::WordOrGlyph)
            ),
            policy_field(
                reveal,
                ProfileSetting::Model,
                "Model",
                text(if !profile.model.is_empty() {
                    profile.model.as_str()
                } else if automatic {
                    "Automatic · LM Studio"
                } else {
                    "None configured"
                })
                .wrapping(text::Wrapping::WordOrGlyph)
            ),
            policy_field(
                reveal,
                ProfileSetting::Credential,
                "API key",
                text(credential).wrapping(text::Wrapping::WordOrGlyph)
            ),
            discovered,
            self.lm_studio_vision_status(profile)
                .map(|status| text(status).size(13)),
            self.lm_studio_capability(profile)
                .and_then(|model| model.reasoning.as_ref())
                .map(|reasoning| {
                    let options = reasoning
                        .allowed
                        .iter()
                        .copied()
                        .map(Reasoning::from_lm_studio)
                        .map(|option| option.to_string())
                        .collect::<Vec<_>>();
                    text(if options.is_empty() {
                        "No model reasoning controls reported.".into()
                    } else {
                        format!("Available reasoning settings · {}", options.join(", "))
                    })
                    .size(13)
                    .wrapping(text::Wrapping::WordOrGlyph)
                }),
            profile
                .policy_auto_problem()
                .map(|problem| text(problem).size(13).wrapping(text::Wrapping::WordOrGlyph)),
            reveal.wrap(
                Setting::Profile(ProfileSetting::Default),
                reveal.keyboard_action(
                    Setting::Profile(ProfileSetting::Default),
                    is_default,
                    (actions_allowed && self.can_set_default(id))
                        .then_some(Message::SetDefault(id)),
                    false
                )
            ),
            self.usage.recorded(profile, can_read_usage, reveal),
            form_lock.map(|notice| text(notice).size(13)),
            self.status.as_deref().map(|status| text(status).size(13)),
        ]
        .spacing(8);
        let (label, message) = if can_discover {
            ("Discover models", Message::Discover)
        } else {
            ("Test connection", Message::Test)
        };
        let action = reveal.button(
            Setting::ProfileAction(target),
            button(label).style(button::secondary),
            (action_enabled && actions_allowed && (can_discover || !self.testing_profile()))
                .then_some(message),
        );
        column![]
            .spacing(10)
            .extend(self.test_result_view())
            .push(
                scrollable(details)
                    .id(reveal.viewport.clone())
                    .height(Length::Fill),
            )
            .push(action)
    }

    fn profile_form<'a>(
        &'a self,
        profile: &'a Profile,
        editable: bool,
        form_lock: Option<&'static str>,
        reveal: &Reveal,
        compact: bool,
    ) -> iced::widget::Column<'a, Message> {
        let server_selected = profile.uses_server_default_model();
        let default = if server_selected {
            self.catalog
                .server_selected_chat_default()
                .is_some_and(|chosen| chosen.id == profile.id)
        } else {
            self.catalog.is_marked_default(profile.id)
        };
        let name = text_input(ProfileSetting::Name.title(), &profile.name)
            .size(13)
            .style(dialog_design::form_input)
            .on_input_maybe(editable.then_some(|value| Message::Edit(Field::Name, value)));
        let mut is_default = checkbox(default)
            .label(if server_selected {
                "Terminal Chat default"
            } else {
                ProfileSetting::Default.title()
            })
            .size(16)
            .style(dialog_design::form_checkbox)
            .text_size(13);
        if editable && self.can_set_default(profile.id) {
            let id = profile.id;
            is_default = is_default.on_toggle(move |_| Message::SetDefault(id));
        }
        let header = profile_heading(
            reveal.wrap(
                Setting::Profile(ProfileSetting::Name),
                reveal.input(Setting::Profile(ProfileSetting::Name), editable, name),
            ),
            (!profile.is_cli()).then(|| {
                reveal.action(
                    Setting::Profile(ProfileSetting::Default),
                    reveal.keyboard_action(
                        Setting::Profile(ProfileSetting::Default),
                        is_default,
                        (editable && self.can_set_default(profile.id))
                            .then_some(Message::SetDefault(profile.id)),
                        false,
                    ),
                )
            }),
        );
        let form = match self.section {
            Section::Connection => self.connection(profile, editable, reveal),
            Section::Model => column![
                self.model(profile, editable, reveal),
                (!profile.is_cli() && !profile.restore_review)
                    .then(|| self.web_search_view(profile, editable, reveal)),
            ]
            .spacing(10)
            .into(),
            Section::Limits => self.limits(profile, editable, reveal),
            Section::Budget if !profile.is_cli() => self.budget(Some(profile), editable, reveal),
            Section::Budget => text("Budget and usage are unavailable for CLI profiles.")
                .size(13)
                .into(),
        };
        let actions = if self.deleting {
            row![
                text("Remove this profile from the draft?").width(Length::Fill),
                reveal.button(
                    Setting::ProfileAction(ProfileAction::CancelDelete),
                    dialog_design::secondary_action("Cancel").style(dialog_design::form_button),
                    Some(Message::CancelDelete),
                ),
                reveal.button(
                    Setting::ProfileAction(ProfileAction::ConfirmDelete),
                    button("Remove profile").style(button::danger),
                    editable.then_some(Message::ConfirmDelete),
                ),
            ]
        } else {
            let (target, label) = if profile.is_cli() {
                (ProfileAction::TestCli, "Run fixed CLI test")
            } else {
                (ProfileAction::TestConnection, "Test connection")
            };
            row![
                reveal.button(
                    Setting::ProfileAction(target),
                    dialog_design::secondary_action(label).style(dialog_design::form_button),
                    self.can_reveal_profile_action(target, editable)
                        .then_some(Message::Test),
                ),
                space::horizontal(),
                reveal.button(
                    Setting::ProfileAction(ProfileAction::Delete),
                    dialog_design::secondary_action("Delete").style(dialog_design::form_button),
                    editable.then_some(Message::Delete),
                ),
                profile_save_button(editable),
            ]
        }
        .spacing(8)
        .align_y(Alignment::Center);
        profile_layout(
            self.editor_header(header, form_lock),
            form,
            actions.into(),
            compact,
            reveal,
        )
    }

    pub(in crate::ai_manager::profiles) fn connection<'a>(
        &'a self,
        profile: &'a Profile,
        editable: bool,
        reveal: &Reveal,
    ) -> Element<'a, Message> {
        if profile.restore_review
            && let Some(source) = &profile.java_embedded_model
        {
            return column![
                field(
                    reveal,
                    ProfileSetting::Connection,
                    text(profile.connection_mode.to_string())
                ),
                self.imported_model_notice(profile, source.as_str()),
                reveal.button(
                    Setting::ProfileAction(ProfileAction::ChooseImportedModel),
                    button("Choose local model…").style(button::secondary),
                    Some(Message::Section(Section::Model)),
                ),
            ]
            .spacing(10)
            .into();
        }
        let mode = if mlx_runtime::supported() || profile.is_mlx() {
            choice(
                reveal,
                ProfileSetting::Connection,
                ConnectionMode::WITH_MLX,
                profile.connection_mode,
                editable,
                Message::ConnectionMode,
            )
        } else {
            choice(
                reveal,
                ProfileSetting::Connection,
                ConnectionMode::ALL,
                profile.connection_mode,
                editable,
                Message::ConnectionMode,
            )
        };
        let mode = field(reveal, ProfileSetting::Connection, mode);
        if profile.is_cli() {
            return column![mode, self.cli_connection(profile, editable, reveal)]
                .spacing(10)
                .into();
        }
        if profile.is_managed() {
            return column![
                mode,
                text(if profile.is_mlx() {
                    "This profile starts the installed Apple MLX runtime on this computer. Import a text model in Local Models."
                } else {
                    "This profile starts the installed llama.cpp runtime on this computer. Select a GGUF model imported in Local Models."
                }).size(13),
            ]
            .spacing(10)
            .into();
        }
        if let Some(protocol) = profile.remote_protocol() {
            let destination = profile.destination().ok();
            let credential_editable = editable && profile.trusted_remote_endpoint;
            let lm_studio = profile.connection_mode.uses_lm_studio_inventory();
            let loopback_messages = profile.connection_mode == ConnectionMode::LoopbackAnthropic;
            let provider_picker = (editable && profile.has_cloud_provider_presets()).then(|| {
                reveal.wrap(
                    Setting::Profile(ProfileSetting::CloudProvider),
                    cloud_provider_picker(profile, reveal),
                )
            });
            let placeholder = match profile.connection_mode {
                ConnectionMode::LmStudio => "https://localhost:1234/api/v1/chat",
                ConnectionMode::LmStudioCompatible => "https://localhost:1234/v1/chat/completions",
                ConnectionMode::LoopbackAnthropic => "https://localhost:1234/v1/messages",
                _ => match protocol {
                    crate::local_ai::RemoteProtocol::OpenAi => "https://api.openai.com/v1",
                    crate::local_ai::RemoteProtocol::OpenAiExact => {
                        "https://gateway.example/v1/chat/completions/"
                    }
                    crate::local_ai::RemoteProtocol::MiniMaxNative => {
                        crate::local_ai::MINIMAX_NATIVE_ENDPOINT
                    }
                    crate::local_ai::RemoteProtocol::Anthropic => "https://api.anthropic.com/v1",
                    crate::local_ai::RemoteProtocol::AnthropicExact => {
                        "https://gateway.example/tenant/v1/messages"
                    }
                },
            };
            return column![
                mode,
                provider_picker,
                text_field(reveal, ProfileSetting::Endpoint, editable, text_input(placeholder, &profile.endpoint)
                    .on_input_maybe(editable.then_some(|value| Message::Edit(Field::Endpoint, value)))),
                destination.as_ref().map(|url| text(format!("Request destination · {url}")).size(13)),
                text_field(reveal, ProfileSetting::Credential, credential_editable, text_input(if lm_studio || loopback_messages { "Environment variable name (optional)" } else { "API key environment variable name" }, &profile.credential_env)
                    .on_input_maybe(credential_editable.then_some(|value| Message::Edit(Field::Credential, value)))),
                field(reveal, ProfileSetting::Trust, reveal.keyboard_action(Setting::Profile(ProfileSetting::Trust), checkbox(profile.trusted_remote_endpoint)
                    .label("Trust this HTTPS destination to receive reviewed AI requests")
                    .text_size(13)
                    .on_toggle_maybe((editable && destination.is_some()).then_some(Message::TrustRemote)),
                    (editable && destination.is_some()).then_some(Message::TrustRemote(!profile.trusted_remote_endpoint)), false)),
                text(if lm_studio || loopback_messages {
                    "Certificate verification uses the system trust store. The profile stores only the credential variable name."
                } else {
                    "Requests send reviewed content outside this computer. Certificate verification uses the system trust store. The profile stores the credential variable name only."
                }).size(13),
            ].spacing(10).into();
        }
        let loopback_messages = profile.connection_mode == ConnectionMode::LoopbackAnthropic;
        let lm_studio_lan = profile.connection_mode == ConnectionMode::LmStudioCompatible
            && profile
                .lm_studio_endpoint()
                .is_ok_and(|endpoint| endpoint.is_lan());
        let mut trusted = checkbox(profile.trusted_local_endpoint)
            .label(if profile.restore_review || loopback_messages {
                "Review and trust this local AI endpoint"
            } else if lm_studio_lan {
                "Trust this LAN endpoint with an API key"
            } else {
                "Trust this local endpoint with an API key"
            })
            .text_size(13);
        if editable && profile.local_endpoint_is_valid() {
            trusted = trusted.on_toggle(Message::TrustLocal);
        }
        let credential_editable = editable && profile.trusted_local_endpoint;
        column![
            mode,
            text_field(reveal, ProfileSetting::Endpoint, editable, text_input(if loopback_messages {
                local_ai::ANTHROPIC_LOOPBACK_ENDPOINT
            } else if profile.connection_mode.uses_lm_studio_inventory() {
                "localhost:1234"
            } else {
                "127.0.0.1:11434"
            }, &profile.endpoint)
                .on_input_maybe(editable.then_some(|value| Message::Edit(Field::Endpoint, value)))),
            (loopback_messages || lm_studio_lan).then(|| profile.destination().ok())
                .flatten().map(|url| text(format!("Request destination · {url}")).size(13)),
            profile.restore_review.then(|| text("Check that the restored endpoint runs on this computer before enabling the profile.").size(13)),
            text_field(reveal, ProfileSetting::Credential, credential_editable, text_input("Environment variable name (optional)", &profile.credential_env)
                .on_input_maybe(credential_editable.then_some(|value| Message::Edit(Field::Credential, value)))),
            field(reveal, ProfileSetting::Trust, reveal.keyboard_action(Setting::Profile(ProfileSetting::Trust), trusted, (editable && profile.local_endpoint_is_valid()).then_some(Message::TrustLocal(!profile.trusted_local_endpoint)), false)),
            text(if lm_studio_lan {
                "HTTP sends requests and any configured API key to this private LAN address in clear text."
            } else {
                "Store only the name of the environment variable here. A loopback address can also point to a tunnel or proxy. Enable trust only if this endpoint runs on this computer."
            }).size(13),
            (profile.connection_mode == ConnectionMode::LmStudio).then(|| text("Uses /api/v1/chat with server-side conversation storage disabled. Reviewed conversation history is included as an ordered transcript.").size(13)),
            (profile.connection_mode == ConnectionMode::LmStudioCompatible).then(|| text("Sends chat requests to /v1/chat/completions. Model discovery uses /api/v1/models.").size(13)),
        ]
        .spacing(10)
        .into()
    }

    pub(in crate::ai_manager::profiles) fn model<'a>(
        &'a self,
        profile: &'a Profile,
        editable: bool,
        reveal: &Reveal,
    ) -> Element<'a, Message> {
        let content = if profile.is_cli() {
            text("Configure the optional model identifier and arguments in Connection. CLI profiles accept text prompts and read the answer from stdout.").size(13).into()
        } else if profile.is_managed() {
            self.managed_model(profile, editable, reveal)
        } else {
            self.external_model(profile, editable, reveal)
        };
        let preset = profile.prompt_preset.unwrap_or_default();
        column![
            content,
            field(
                reveal,
                ProfileSetting::PromptPreset,
                choice(
                    reveal,
                    ProfileSetting::PromptPreset,
                    local_ai::PromptPreset::ALL,
                    preset,
                    editable,
                    Message::PromptPreset,
                ),
            ),
            (preset == local_ai::PromptPreset::Auto).then(|| text(format!(
                "Auto uses {} for this model identifier.",
                profile.effective_prompt_preset_in(
                    self.model_catalog.as_deref(),
                    self.managed_model_name(profile)
                )
            ))
            .size(13)),
        ]
        .spacing(10)
        .into()
    }

    fn external_model<'a>(
        &'a self,
        profile: &'a Profile,
        editable: bool,
        reveal: &Reveal,
    ) -> Element<'a, Message> {
        let modes = ModelMode::ALL
            .into_iter()
            .filter(|&mode| profile.can_choose_model_mode(mode))
            .collect::<Vec<_>>();
        let mode_supported = modes.contains(&profile.model_mode);
        let mode_setting = Setting::Profile(ProfileSetting::ModelMode);
        let selection: Element<'_, Message> = if editable && (modes.len() > 1 || !mode_supported) {
            super::picker::escape_dismissible(
                pick_list(
                    modes,
                    mode_supported.then_some(profile.model_mode),
                    Message::ModelMode,
                )
                .text_size(13)
                .style(dialog_design::form_select)
                .placeholder("Choose a supported mode")
                .keyboard_navigation(reveal.control_id(mode_setting)),
            )
        } else {
            text(profile.model_mode.to_string()).size(13).into()
        };
        let choices = cloud::model_choices(profile, &self.models);
        let can_choose_model = editable && !choices.is_empty() && profile.shows_model_identifier();
        let available = Setting::Profile(ProfileSetting::AvailableModels);
        let discovered = super::picker::escape_dismissible(
            pick_list(choices, None::<String>, |model| {
                Message::Edit(Field::Model, model)
            })
            .placeholder("Choose a model")
            .text_size(13)
            .style(dialog_design::form_select)
            .keyboard_navigation(reveal.control_id(available)),
        );
        let automatic_lm_studio = profile.ordinary_lm_studio_auto();
        let model_input = text_input(
            if automatic_lm_studio {
                "Optional preferred model identifier"
            } else {
                "Model identifier"
            },
            &profile.model,
        )
        .on_input_maybe(editable.then_some(|value| Message::Edit(Field::Model, value)));
        let mut model = column![field(reveal, ProfileSetting::ModelMode, selection)].spacing(10);
        if profile.shows_model_identifier() {
            model = model.push(text_field(
                reveal,
                ProfileSetting::Model,
                editable,
                model_input,
            ));
        }
        if !mode_supported {
            model = model.push(
                text("The saved model selection mode requires a different endpoint. Choose a supported mode or review the endpoint.")
                    .size(13)
                    .style(text::danger),
            );
        } else if automatic_lm_studio {
            let status = match self.lm_studio_auto_preview(profile) {
                Some(Ok(model)) => format!("Loaded model: {model}"),
                Some(Err(problem)) => problem.to_owned(),
                None => match profile.lm_studio_auto_projection() {
                    Some(Ok(model)) => format!("Loaded model: {}", model.model()),
                    Some(Err(problem)) => problem.clone(),
                    None => "Load models or test the connection to check the loaded model.".into(),
                },
            };
            model = model.push(text(status).size(13));
        } else if profile.model_mode == ModelMode::Auto {
            let model_text = if profile.model.is_empty() {
                "Load models to resolve the first available model".into()
            } else {
                format!("Resolved model: {}", profile.model)
            };
            model = model.push(text(model_text).size(13));
        }
        if profile.uses_server_default_model() {
            model = model.push(text("The server selects a model for each reviewed request. Choose Manual to enter a particular model identifier.").size(13));
        }
        let vision_status = self.lm_studio_vision_status(profile);
        model
            .push(profile.supports_model_discovery().then(|| {
                let message = editable.then_some(Message::Discover);
                let button = dialog_design::secondary_action("Load models")
                    .style(dialog_design::form_button);
                let load = if !can_choose_model && reveal.setting == Some(available) {
                    reveal.keyboard_action(
                        available,
                        button.on_press_maybe(message.clone()),
                        message,
                        true,
                    )
                } else {
                    reveal.button(
                        Setting::ProfileAction(ProfileAction::LoadModels),
                        button,
                        message,
                    )
                };
                field(
                    reveal,
                    ProfileSetting::AvailableModels,
                    row![can_choose_model.then_some(discovered), load]
                        .spacing(6)
                        .wrap(),
                )
            }))
            .push(
                (!profile.uses_server_default_model())
                    .then(|| self.reasoning(profile, editable, reveal)),
            )
            .push(field(
                reveal,
                ProfileSetting::Vision,
                column![
                    choice(
                        reveal,
                        ProfileSetting::Vision,
                        Vision::ALL,
                        profile.vision,
                        editable,
                        Message::Vision
                    ),
                    vision_status.map(|status| text(status).size(13)),
                ]
                .spacing(4),
            ))
            .into()
    }

    fn managed_model<'a>(
        &'a self,
        profile: &'a Profile,
        editable: bool,
        reveal: &Reveal,
    ) -> Element<'a, Message> {
        let models = self.managed_catalog(profile);
        let selected = models
            .choices
            .iter()
            .find(|choice| choice.id == profile.model);
        let backend_supported = !profile.is_mlx() || mlx_runtime::supported();
        let imported = profile
            .java_embedded_model
            .as_ref()
            .filter(|_| profile.restore_review);
        let can_select = self.can_select_managed_model(profile, editable);
        let model: Element<'_, Message> = if can_select {
            super::picker::escape_dismissible(
                pick_list(models.choices.as_slice(), selected, |choice| {
                    Message::ManagedModel(choice.id)
                })
                .placeholder("Choose a managed model")
                .keyboard_navigation(
                    reveal.control_id(Setting::Profile(ProfileSetting::ManagedModel)),
                ),
            )
        } else {
            text(selected.map_or_else(|| profile.model.clone(), ToString::to_string)).into()
        };
        let status = if !backend_supported {
            "Use korTTY on an Apple Silicon Mac to select a model for this MLX profile."
        } else if models.loading {
            "Loading managed models…"
        } else if let Some(problem) = &models.problem {
            problem.as_str()
        } else if selected.is_none() && super::valid_policy_model_id(&profile.model) {
            "The saved policy-managed model is unavailable. Refresh after the installed policy or source is updated."
        } else if selected.is_none() && !profile.model.is_empty() {
            "The saved managed model is unavailable. Select another managed model."
        } else if models.policy_model_unavailable {
            "One or more policy-managed models are unavailable. Refresh after the installed policy or source is updated."
        } else if models.policy_only {
            "Your organization allows only policy-managed models for embedded AI profiles."
        } else if profile.is_mlx() {
            "Import a data-only MLX safetensors directory in Local Models."
        } else {
            "Import GGUF files in Local Models. A registered projector enables vision."
        };
        column![
            imported.map(|source| self.imported_model_notice(profile, source.as_str())),
            field(
                reveal,
                ProfileSetting::ManagedModel,
                row![
                    model,
                    reveal.button(
                        Setting::ProfileAction(ProfileAction::RefreshManagedModels),
                        dialog_design::secondary_action("Refresh models")
                            .style(dialog_design::form_button),
                        can_select.then_some(Message::RefreshManagedModels),
                    ),
                ]
                .spacing(6)
                .wrap(),
            ),
            text(status).size(13),
            imported.filter(|_| backend_supported).map(|_| {
                reveal.button(
                    Setting::ProfileAction(ProfileAction::ConfirmImportedModel),
                    button("Confirm model and review profile"),
                    selected
                        .filter(|_| can_select && self.imported_model_review.is_none())
                        .map(|choice| Message::ConfirmImportedModel(profile.id, choice.id.clone())),
                )
            }),
            selected.filter(|choice| choice.vision).map(|_| field(
                reveal,
                ProfileSetting::Vision,
                if editable {
                    super::picker::escape_dismissible(
                        pick_list(
                            [Vision::Disabled, Vision::Enabled],
                            Some(profile.vision),
                            Message::Vision,
                        )
                        .keyboard_navigation(
                            reveal.control_id(Setting::Profile(ProfileSetting::Vision)),
                        ),
                    )
                } else {
                    text(profile.vision.to_string()).into()
                },
            )),
            self.reasoning(
                profile,
                editable && (!profile.is_mlx() || !profile.restore_review),
                reveal
            ),
        ]
        .spacing(10)
        .into()
    }

    fn imported_model_notice<'a>(
        &self,
        profile: &Profile,
        source: &'a str,
    ) -> Element<'a, Message> {
        column![
            text("Java embedded model ID").size(13),
            text(source).font(iced::Font::MONOSPACE).wrapping(text::Wrapping::WordOrGlyph),
            text(if profile.is_mlx() && !mlx_runtime::supported() {
                "Review this profile on an Apple Silicon Mac with a compatible MLX model installed."
            } else if profile.is_mlx() {
                "Select an installed MLX model for text generation, confirm the mapping, then save the profile."
            } else {
                "Select an installed GGUF model for text generation, confirm the mapping, then save the profile."
            }).size(13),
            profile
                .java_embedded_model
                .as_ref()
                .and_then(|model| model.mlx_reasoning())
                .map(|effort| text(format!("Java reasoning setting · {effort}")).size(13)),
        ].spacing(4).into()
    }

    fn limits<'a>(
        &'a self,
        profile: &'a Profile,
        editable: bool,
        reveal: &Reveal,
    ) -> Element<'a, Message> {
        let override_row = |setting, number, value: Option<u32>, default| {
            let mut toggle = checkbox(value.is_some())
                .label("Override")
                .size(16)
                .text_size(13)
                .style(dialog_design::form_checkbox);
            if editable {
                toggle = toggle.on_toggle(move |enabled| Message::Override(number, enabled));
            }
            let toggle_id = if value.is_none() {
                reveal.control_id(Setting::Profile(setting))
            } else {
                iced::widget::Id::from(format!("ai-profile-override-{setting:?}"))
            };
            let toggle = dialog_design::keyboard_table::action_with_id(
                toggle.into(),
                editable.then_some(Message::Override(number, value.is_none())),
                false,
                Some(toggle_id),
            );
            let input_editable = editable && value.is_some();
            let input = self.number(
                profile.id,
                number,
                value.unwrap_or(default),
                input_editable,
                reveal,
            );
            field(
                reveal,
                setting,
                row![toggle, input].spacing(8).align_y(Alignment::Center),
            )
        };
        column![
            field(reveal, ProfileSetting::SelectionLimit, self.number(profile.id, Number::Selection, profile.selection_limit, editable, reveal)),
            override_row(ProfileSetting::Timeout, Number::Timeout, profile.timeout_minutes, 1),
            (!profile.is_cli()).then(|| override_row(ProfileSetting::OutputLimit, Number::OutputTokens, profile.max_output_tokens, 16_000)),
            (profile.remote_protocol().is_some() && profile.policy_definition().is_none()).then(||
                reveal.wrap(Setting::Profile(ProfileSetting::ReviewedAgentHttps), reveal.keyboard_action(Setting::Profile(ProfileSetting::ReviewedAgentHttps), checkbox(profile.permits_reviewed_agent_https())
                    .label(if profile.uses_server_default_model() {
                        "Allow reviewed Terminal Agent Ask and Run requests over HTTPS"
                    } else {
                        "Allow reviewed Agent, Swarm, and Scheduler requests over HTTPS"
                    })
                    .on_toggle_maybe((editable && profile.trusted_remote_endpoint).then_some(Message::ReviewedAgentHttps)), (editable && profile.trusted_remote_endpoint).then_some(Message::ReviewedAgentHttps(!profile.permits_reviewed_agent_https())), false))
            ),
            profile.supports_reviewed_planning_https().then(||
                reveal.wrap(Setting::Profile(ProfileSetting::ReviewedPlanningHttps), reveal.keyboard_action(Setting::Profile(ProfileSetting::ReviewedPlanningHttps), checkbox(profile.permits_reviewed_planning_https())
                    .label("Allow reviewed AI Planning requests over HTTPS")
                    .on_toggle_maybe((editable && profile.trusted_remote_endpoint).then_some(Message::ReviewedPlanningHttps)), (editable && profile.trusted_remote_endpoint).then_some(Message::ReviewedPlanningHttps(!profile.permits_reviewed_planning_https())), false))
            ),
            text(if profile.is_cli() {
                "CLI requests inherit the timeout set in General and have a 30-minute maximum. The fixed CLI test uses 30 seconds."
            } else {
                "Profiles inherit the timeout set in General. An override of zero uses the transport’s default timeout."
            }).size(13),
        ]
        .spacing(10)
        .into()
    }

    fn number(
        &self,
        id: ProfileId,
        number: Number,
        value: u32,
        editable: bool,
        reveal: &Reveal,
    ) -> Element<'_, Message> {
        let (setting, bounds) = match number {
            Number::Selection => (
                ProfileSetting::SelectionLimit,
                1..=i64::from(super::MAX_SELECTION_CHARS),
            ),
            Number::Timeout => (
                ProfileSetting::Timeout,
                0..=i64::from(super::MAX_TIMEOUT_MINUTES),
            ),
            Number::OutputTokens => (ProfileSetting::OutputLimit, 256..=1_048_576),
        };
        let fallback = value.to_string();
        let value = self
            .invalid
            .get(&(id, number))
            .map_or(fallback.as_str(), String::as_str);
        let input = reveal.input(
            Setting::Profile(setting),
            editable,
            text_input("Enter a number", value)
                .on_input_maybe(editable.then_some(move |value| Message::Number(number, value))),
        );
        dialog_design::number_input(
            input,
            value,
            bounds,
            1,
            editable.then_some(move |value| Message::Number(number, value)),
            101.0,
        )
    }

    fn reasoning(
        &self,
        profile: &Profile,
        editable: bool,
        reveal: &Reveal,
    ) -> Element<'static, Message> {
        if profile.is_mlx() {
            let controls = self.mlx_reasoning_controls(profile);
            let options = Reasoning::from_mlx_controls(controls);
            let supported = controls.supports(profile.reasoning.api_value());
            let current = if editable && (options.len() > 1 || !supported) {
                super::picker::escape_dismissible(
                    pick_list(
                        options,
                        supported.then_some(profile.reasoning),
                        Message::Reasoning,
                    )
                    .placeholder("Choose an available reasoning setting")
                    .keyboard_navigation(
                        reveal.control_id(Setting::Profile(ProfileSetting::Reasoning)),
                    ),
                )
            } else {
                text(profile.reasoning.to_string()).into()
            };
            let source_effort = profile
                .java_embedded_model
                .as_ref()
                .and_then(|model| model.mlx_reasoning());
            return field(
                reveal,
                ProfileSetting::Reasoning,
                column![
                    current,
                    (!supported).then(|| text(local_ai::mlx_models::UNSUPPORTED_REASONING).size(13)),
                    source_effort.filter(|_| !profile.restore_review).map(|effort| {
                        let notice = if controls.supports(effort.api_value()) {
                            text(format!("Java setting · {effort}. Select it here to adopt it."))
                        } else {
                            text(format!("Java setting · {effort}. The selected model does not support it."))
                        };
                        notice.size(13)
                    }),
                    (controls != local_ai::mlx_models::ReasoningControls::DefaultOnly)
                        .then(|| text("Explicit settings require a compatible signed MLX runtime.").size(13)),
                ]
                .spacing(4),
            );
        }
        if let Some(options) = self.lm_studio_reasoning_options(profile) {
            let wire_choice = match profile.reasoning {
                Reasoning::Minimal => Reasoning::Low,
                Reasoning::ExtraHigh => Reasoning::High,
                current => current,
            };
            let supported = options.contains(&wire_choice);
            let selected = supported.then_some(wire_choice);
            let current = if editable {
                super::picker::escape_dismissible(
                    pick_list(options, selected, Message::Reasoning)
                        .placeholder("Choose an available reasoning setting")
                        .keyboard_navigation(
                            reveal.control_id(Setting::Profile(ProfileSetting::Reasoning)),
                        ),
                )
            } else {
                text(profile.reasoning.to_string()).into()
            };
            let default = self
                .lm_studio_capability(profile)
                .and_then(|capabilities| capabilities.reasoning.as_ref())
                .and_then(|reasoning| reasoning.default)
                .map(Reasoning::from_lm_studio);
            return field(
                reveal,
                ProfileSetting::Reasoning,
                column![
                    current,
                    (!supported).then(|| text(format!(
                        "Saved setting is unavailable for this model ({})",
                        profile.reasoning
                    ))
                    .size(13)),
                    default.map(|value| text(format!("Model default · {value}")).size(13)),
                ]
                .spacing(4),
            );
        }
        field(
            reveal,
            ProfileSetting::Reasoning,
            if profile.reasoning == Reasoning::On
                && profile.lm_studio_discovery_key().is_some()
                && editable
            {
                let mut options = Reasoning::ALL.to_vec();
                options.push(Reasoning::On);
                super::picker::escape_dismissible(
                    pick_list(options, Some(profile.reasoning), Message::Reasoning)
                        .keyboard_navigation(
                            reveal.control_id(Setting::Profile(ProfileSetting::Reasoning)),
                        ),
                )
            } else {
                choice(
                    reveal,
                    ProfileSetting::Reasoning,
                    Reasoning::ALL,
                    profile.reasoning,
                    editable,
                    Message::Reasoning,
                )
            },
        )
    }

    fn lm_studio_vision_status(&self, profile: &Profile) -> Option<&'static str> {
        if !profile.is_lm_studio() {
            return None;
        }
        Some(
            match self
                .lm_studio_capability(profile)
                .and_then(|model| model.vision)
            {
                Some(true) => "LM Studio reports image support for this model.",
                Some(false) => "LM Studio reports a text-only model.",
                None => "Image support is unknown for this model.",
            },
        )
    }
}

fn profile_save_button(editable: bool) -> Element<'static, Message> {
    let message = editable.then_some(Message::Save);
    dialog_design::keyboard_table::action_with_id(
        dialog_design::secondary_action("Save")
            .style(dialog_design::form_button)
            .on_press_maybe(message.clone())
            .into(),
        message,
        true,
        Some(iced::widget::Id::new("ai-profile-save")),
    )
}

fn profile_heading<'a>(
    name: impl Into<Element<'a, Message>>,
    default: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![
        text("Profile name:").size(13).width(76),
        name.into(),
        default
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .into()
}

fn profile_layout<'a>(
    header: iced::widget::Column<'a, Message>,
    form: Element<'a, Message>,
    actions: Element<'a, Message>,
    compact: bool,
    reveal: &Reveal,
) -> iced::widget::Column<'a, Message> {
    let form = container(form).padding(8);
    let (editor, content): (_, Element<'a, Message>) = if compact {
        (column![].spacing(8), header.push(form).into())
    } else {
        (header, form.into())
    };
    editor
        .push(
            scrollable(content)
                .id(reveal.viewport.clone())
                .height(Length::Fill),
        )
        .push(actions)
}

fn profile_row<'a>(
    label: &'static str,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![text(label).size(13).width(116), control.into()]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

fn disabled_value(value: &str, width: impl Into<Length>) -> TextInput<'_, Message> {
    text_input("", value)
        .size(13)
        .width(width)
        .style(dialog_design::form_input)
}

fn unset_override<'a>(
    setting: ProfileSetting,
    label: &'static str,
    value: &'a str,
) -> Element<'a, Message> {
    profile_row(
        setting.title(),
        row![
            checkbox(false).label(label).text_size(13),
            disabled_value(value, 90)
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
}

fn section(
    label: &'static str,
    target: Section,
    active: Section,
) -> iced::widget::Button<'static, Message> {
    button(text(label).size(13))
        .padding([7, 12])
        .style(move |theme, status| {
            crate::workspace::dialog_design::tab(theme, status, active == target)
        })
        .on_press(Message::Section(target))
}

pub(super) fn field<'a>(
    reveal: &Reveal,
    setting: ProfileSetting,
    input: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let label = if setting == ProfileSetting::Trust {
        ""
    } else {
        setting.title()
    };
    reveal.wrap(Setting::Profile(setting), profile_row(label, input))
}

fn policy_field<'a>(
    reveal: &Reveal,
    setting: ProfileSetting,
    label: &'static str,
    value: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    reveal.wrap(
        Setting::Profile(setting),
        row![text(label).width(112).size(13), value.into()].spacing(8),
    )
}

fn text_field<'a>(
    reveal: &Reveal,
    setting: ProfileSetting,
    editable: bool,
    input: TextInput<'a, Message>,
) -> Element<'a, Message> {
    field(
        reveal,
        setting,
        reveal.input(
            Setting::Profile(setting),
            editable,
            input.size(13).style(dialog_design::form_input),
        ),
    )
}

pub(super) fn cloud_provider_picker(
    profile: &Profile,
    reveal: &Reveal,
) -> Element<'static, Message> {
    let selected = cloud::Provider::ALL
        .into_iter()
        .find(|provider| provider.matches_endpoint(profile));
    row![
        text("Cloud provider").size(13),
        super::picker::escape_dismissible(
            pick_list(cloud::Provider::ALL, selected, Message::CloudProvider)
                .placeholder("Choose a provider preset")
                .keyboard_navigation(
                    reveal.control_id(Setting::Profile(ProfileSetting::CloudProvider))
                )
        ),
    ]
    .spacing(8)
    .into()
}

pub(super) fn choice<T: ToString + PartialEq + Clone + 'static, const N: usize>(
    reveal: &Reveal,
    setting: ProfileSetting,
    options: [T; N],
    current: T,
    editable: bool,
    select: impl Fn(T) -> Message + 'static,
) -> Element<'static, Message> {
    if editable {
        super::picker::escape_dismissible(
            pick_list(options, Some(current), select)
                .text_size(13)
                .style(dialog_design::form_select)
                .keyboard_navigation(reveal.control_id(Setting::Profile(setting))),
        )
    } else {
        text(current.to_string()).into()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use iced::advanced::{Layout, Shell, clipboard, layout, widget::Tree};
    use iced::{Event, Font, Renderer, Size, mouse};

    use super::{super::Catalog, *};

    #[test]
    fn empty_profile_can_save_a_pending_removal_but_cannot_test_or_delete() {
        let editor = Editor::new(Catalog::default());
        let reveal = Reveal::default();
        let renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        for can_save in [false, true] {
            let mut view: Element<'_, Message> =
                editor.empty_profile(can_save, None, &reveal, false).into();
            let mut tree = Tree::new(view.as_widget());
            let node = view.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, Size::new(740.0, 420.0)),
            );
            let layout = Layout::new(&node);
            let actions = layout.children().last().unwrap();
            for (index, control) in actions.children().enumerate() {
                if index == 1 {
                    continue;
                }
                let mut messages = Vec::new();
                let cursor = mouse::Cursor::Available(control.bounds().center());
                for event in [
                    mouse::Event::ButtonPressed(mouse::Button::Left),
                    mouse::Event::ButtonReleased(mouse::Button::Left),
                ] {
                    view.as_widget_mut().update(
                        &mut tree,
                        &Event::Mouse(event),
                        layout,
                        cursor,
                        &renderer,
                        &mut clipboard::Null,
                        &mut Shell::new(&mut messages),
                        &layout.bounds(),
                    );
                }
                if can_save && index == 3 {
                    assert!(matches!(messages.as_slice(), [Message::Save]));
                } else {
                    assert!(messages.is_empty());
                }
            }
        }
        assert!(editor.selected().is_none());
    }

    #[test]
    fn managed_ai_profile_form_exposes_only_permitted_local_actions() {
        let definition = Arc::new(PolicyAiProfile {
            id: "policy-fixture".into(),
            name: "Managed fixture".into(),
            provider: PolicyAiProvider::OpenAiCompatible,
            endpoint: Some("https://example.invalid/v1".into()),
            model: Some("example-model".into()),
            encrypted_key: Some("fixture-ciphertext".into()),
        });
        let managed_id = 2;
        let editor = Editor {
            catalog: Catalog {
                profiles: vec![Profile {
                    id: 1,
                    ..Profile::default()
                }],
                default: Some(1),
                last_id: 1,
                policy_profiles: vec![Profile {
                    id: managed_id,
                    name: definition.name.clone(),
                    policy: Some(Arc::clone(&definition)),
                    ..Profile::default()
                }],
                ..Catalog::default()
            },
            selected: Some(managed_id),
            ..Editor::default()
        };
        let reveal = Reveal::default();
        let renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        let mut automatic = (*definition).clone();
        automatic.model = None;
        let mut loaded = automatic.clone();
        loaded.endpoint = Some("http://127.0.0.1:1234/v1".into());
        for (definition, allowed, can_read_usage, height) in [
            (definition.as_ref(), true, true, 320.0),
            (definition.as_ref(), false, true, 500.0),
            (definition.as_ref(), false, false, 500.0),
            (&automatic, true, true, 320.0),
            (&automatic, false, true, 320.0),
            (&loaded, true, true, 320.0),
            (&loaded, false, true, 320.0),
        ] {
            let mut view: Element<'_, Message> = editor
                .policy_profile_form(
                    editor.selected().unwrap(),
                    definition,
                    allowed,
                    can_read_usage,
                    None,
                    &reveal,
                )
                .into();
            let mut tree = Tree::new(view.as_widget());
            let node = view.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, Size::new(460.0, height)),
            );
            let layout = Layout::new(&node);
            let mut children = layout.children();
            let details = children.next().unwrap().children().next().unwrap();
            let detail_rows: Vec<_> = details.children().collect();
            let [.., default, recorded_usage] = detail_rows.as_slice() else {
                panic!("expected separate default and usage controls");
            };
            let default = default.children().next().unwrap();
            let recorded_usage = recorded_usage.children().next().unwrap();
            let test = children.next().unwrap();
            assert!(children.next().is_none());
            let action_count = if height == 320.0 { 2 } else { 3 };
            for (index, target) in [default, test, recorded_usage]
                .into_iter()
                .take(action_count)
                .enumerate()
            {
                let cursor = mouse::Cursor::Available(target.bounds().center());
                let mut messages = Vec::new();
                for event in [
                    mouse::Event::ButtonPressed(mouse::Button::Left),
                    mouse::Event::ButtonReleased(mouse::Button::Left),
                ] {
                    view.as_widget_mut().update(
                        &mut tree,
                        &Event::Mouse(event),
                        layout,
                        cursor,
                        &renderer,
                        &mut clipboard::Null,
                        &mut Shell::new(&mut messages),
                        &layout.bounds(),
                    );
                }
                assert!(match (allowed, index) {
                    (_, 2) if can_read_usage => matches!(messages.as_slice(), [Message::LoadUsage]),
                    (_, 2) => messages.is_empty(),
                    (true, 0) =>
                        matches!(messages.as_slice(), [Message::SetDefault(id)] if *id == managed_id),
                    (true, 1)
                        if definition.model.is_none()
                            && !local_ai::Profile::supports_policy_auto_model(definition) =>
                    {
                        matches!(messages.as_slice(), [Message::Discover])
                    }
                    (true, 1) => matches!(messages.as_slice(), [Message::Test]),
                    (false, _) => messages.is_empty(),
                    _ => false,
                });
            }
        }
    }
}
