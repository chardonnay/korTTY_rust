use std::path::Path;
use std::sync::Arc;

use iced::advanced::widget::{Operation, operation};
use iced::{Font, Rectangle, Renderer, Size, Vector};
use iced_runtime::{UserInterface, user_interface::Cache};

use super::*;
use crate::ai_manager::{Configuration, Dialog, Message, local, skills};
use crate::settings_search::test_input;

const SCENARIOS: &[&str] = &[
    "default",
    "external",
    "deleting",
    "model-choices",
    "lm-studio",
    "lm-studio-compatible",
    "openai",
    "openai-exact",
    "minimax",
    "anthropic",
    "anthropic-exact",
    "loopback-anthropic",
    "cli",
    "cli-minimax",
    "managed",
    "mlx",
    "managed-default",
    "legacy-managed-default",
    "cleared-managed-default",
    "wizard",
    "knowledge",
    "knowledge-loading",
    "knowledge-readonly",
    "skill-editor",
    "imported",
    "readonly",
    "readonly-openai",
    "local-role-loading",
    "local-role-unavailable",
    "local-runtime-denied",
    "embedding-unavailable",
    "hub-token-unavailable",
    "local-downloads-denied",
    "local-service-models",
    "hub-results",
    "hub-reviewed",
    "hub-unverified",
    "hub-recommended",
    "hub-paused",
    "hub-mlx",
    "hub-mlx-paused",
    "hub-discard",
    "hub-mlx-discard",
    "hub-locked",
    "hub-filtered",
    "hub-downloads-denied",
    "hub-readonly",
];

fn hold_pending_inventory(dialog: &mut Dialog) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !dialog.local.busy() {
        // The shared runtime worker may be occupied by another parallel test.
        // Inspect a real undispatched request, not an inventory start rejected as busy.
        let _ = dialog.local.open_managed_models();
        if dialog.local.busy() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "could not construct the pending-inventory fixture"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn dialog(root: &Path, scenario: &str) -> Dialog {
    let profile_root = root.join(scenario);
    let directory = crate::private_files::Directory::open(&profile_root, true).unwrap();
    if matches!(scenario, "managed-default" | "cleared-managed-default")
        && !profile_root.join("managed-model-default.json").exists()
    {
        let marker = if scenario == "managed-default" {
            br#"{"version":1,"model_id":"00000000000000000000000000000001"}"#.as_slice()
        } else {
            br#"{"version":1,"model_id":null}"#.as_slice()
        };
        directory
            .publish_copy("managed-model-default.json", marker)
            .unwrap();
    }
    let mut configuration = if matches!(
        scenario,
        "legacy-managed-default" | "cleared-managed-default"
    ) {
        Configuration::decode(
            br#"{"local":{"default_managed_model":"00000000000000000000000000000001"}}"#,
        )
        .unwrap()
    } else {
        Configuration::default()
    };
    if scenario == "readonly-openai" {
        configuration = Configuration::decode(
            br#"{
            "profiles": {
                "profiles": [{"id":1,"name":"Read-only HTTPS fixture",
                    "connection_mode":"remote-open-ai","endpoint":"https://example.invalid/v1",
                    "model":"fixture","trusted_remote_endpoint":true}],
                "last_id":1
            }
        }"#,
        )
        .unwrap();
    }
    if scenario == "imported" {
        configuration.java_journal_semantic_search = Some(true);
        configuration.java_agent_confirm_mutating = Some(false);
        configuration.java_agent_execution_enabled = Some(false);
        configuration.java_agent_shortcut = Some(crate::ai_manager::JavaAgentShortcut {
            name: Some("fixture".into()),
            case_insensitive: Some(false),
        });
    }
    let mut dialog = Dialog::new(
        Arc::new(configuration),
        profile_root,
        Vec::new(),
        !matches!(scenario, "readonly" | "readonly-openai" | "hub-readonly"),
        None,
    );
    match scenario {
        "external"
        | "deleting"
        | "model-choices"
        | "lm-studio"
        | "lm-studio-compatible"
        | "openai"
        | "openai-exact"
        | "minimax"
        | "anthropic"
        | "anthropic-exact"
        | "loopback-anthropic"
        | "cli"
        | "cli-minimax"
        | "managed"
        | "mlx" => {
            let _ = dialog.update(Message::Profiles(profiles::Message::Add));
            let mode = match scenario {
                "cli" | "cli-minimax" => profiles::ConnectionMode::Cli,
                "lm-studio" => profiles::ConnectionMode::LmStudio,
                "lm-studio-compatible" => profiles::ConnectionMode::LmStudioCompatible,
                "openai" => profiles::ConnectionMode::RemoteOpenAi,
                "openai-exact" => profiles::ConnectionMode::RemoteOpenAiExact,
                "minimax" => profiles::ConnectionMode::MiniMaxNative,
                "anthropic" => profiles::ConnectionMode::Anthropic,
                "anthropic-exact" => profiles::ConnectionMode::AnthropicExact,
                "loopback-anthropic" => profiles::ConnectionMode::LoopbackAnthropic,
                "managed" => profiles::ConnectionMode::Managed,
                "mlx" => profiles::ConnectionMode::ManagedMlx,
                _ => profiles::ConnectionMode::External,
            };
            let _ = dialog.update(Message::Profiles(profiles::Message::ConnectionMode(mode)));
            if scenario == "deleting" {
                let _ = dialog.update(Message::Profiles(profiles::Message::Delete));
            } else if scenario == "model-choices" {
                let profile = dialog.profiles.selected().unwrap();
                let (id, endpoint) = (profile.id, profile.endpoint.clone());
                dialog.profiles.set_models(
                    id,
                    &endpoint,
                    vec!["fixture-a".into(), "fixture-z".into()],
                );
            }
            if scenario == "cli-minimax" {
                let _ = dialog.update(Message::Profiles(profiles::Message::Cli(
                    profiles::CliAction::MiniMaxPreset,
                )));
            }
        }
        "readonly-openai" => {
            let _ = dialog.update(Message::Profiles(profiles::Message::Select(1)));
        }
        "local-role-loading" => {
            hold_pending_inventory(&mut dialog);
        }
        "local-role-unavailable" => {
            dialog
                .local_state
                .set_profile(local::Role::Coding, Some(profiles::ProfileRef::Numeric(99)));
        }
        "local-runtime-denied" => dialog.local.set_runtime_downloads_allowed(false),
        "embedding-unavailable" => {
            let _ = dialog.update(Message::Local(local::Message::PolicyEmbeddingsLoaded(
                local::PolicyEmbeddings::unavailable_fixture(),
            )));
        }
        "hub-token-unavailable" => {
            dialog.page = Page::LocalPreferences;
            dialog.local_section = crate::ai_manager::LocalSection::HuggingFace;
            let _ = dialog.update(Message::Local(local::Message::HuggingFace(
                local::huggingface::Action::Token(local::huggingface::Token::Saved(
                    crate::connection_window::CredentialChoice {
                        id: "fixture-unavailable-token".into(),
                        label: "Unavailable fixture".into(),
                        username: String::new(),
                    },
                )),
            )));
        }
        "local-downloads-denied" => dialog.local.set_model_downloads_allowed(false),
        "local-service-models" => local::navigation_tests::install_service_models(&mut dialog),
        "wizard" => dialog.open_profile_wizard_for_test(),
        "knowledge" | "knowledge-loading" | "knowledge-readonly" => {
            if scenario == "knowledge-loading" {
                let _ = dialog.update(Message::Page(Page::Knowledge));
                hold_pending_inventory(&mut dialog);
            } else {
                // Represent an idle page without leaving a discarded inventory request pending.
                dialog.page = Page::Knowledge;
            }
            let _ = dialog.update(Message::Local(local::Message::StoreName("Fixture".into())));
            let _ = dialog.update(Message::Local(local::Message::CreateStore));
            if scenario == "knowledge-readonly" {
                // Construct every child state with the read-only capability from the start.
                return Dialog::new(
                    Arc::new(Configuration {
                        local: dialog.local_state.clone(),
                        ..dialog.saved.as_ref().clone()
                    }),
                    dialog.profile_dir.clone(),
                    Vec::new(),
                    false,
                    None,
                );
            }
        }
        "skill-editor" => {
            let _ = dialog.update(Message::Page(Page::Skills));
            let _ = dialog.update(Message::Skills(skills::Message::Add));
        }
        _ => {}
    }
    if let Some(kind) = scenario.strip_prefix("hub-")
        && kind != "token-unavailable"
    {
        local::huggingface::keyboard_tests::install_fixture(
            &mut dialog,
            if kind == "readonly" { "reviewed" } else { kind },
        );
    }
    dialog
}

fn snapshot(dialog: &Dialog) -> serde_json::Value {
    serde_json::json!({
        "general": dialog.general,
        "profiles": dialog.profiles.catalog(),
        "local": dialog.local_state,
        "skills": dialog.skill_store,
        "snippet_defaults": dialog.shared_defaults.snippets().map(|value| (value.instructions, value.alternatives)),
        "history_limit": dialog.shared_defaults.history_limit,
        "dirty": dialog.dirty(),
    })
}

struct Measure {
    target: Id,
    row: Id,
    row_bounds: Option<Rectangle>,
    control: Option<Rectangle>,
    control_focused: bool,
    control_visible: bool,
    translation: Vector,
    clip: Rectangle,
    next_scroll: Option<(Rectangle, Vector)>,
}

impl Operation for Measure {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let previous = (self.translation, self.clip);
        if let Some((bounds, offset)) = self.next_scroll.take() {
            let viewport = Rectangle {
                x: bounds.x - self.translation.x,
                y: bounds.y - self.translation.y,
                ..bounds
            };
            self.clip = self.clip.intersection(&viewport).unwrap_or_default();
            self.translation += offset;
        }
        operate(self);
        (self.translation, self.clip) = previous;
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.row) {
            self.row_bounds = Some(bounds);
        }
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if id == Some(&self.target) {
            let actual = Rectangle {
                x: bounds.x - self.translation.x,
                y: bounds.y - self.translation.y,
                ..bounds
            };
            self.control = Some(actual);
            self.control_focused = state.is_focused();
            self.control_visible = actual.y >= self.clip.y - 0.5
                && actual.y + actual.height <= self.clip.y + self.clip.height + 0.5
                && actual.x >= self.clip.x - 0.5
                && actual.x + actual.width <= self.clip.x + self.clip.width + 0.5;
        }
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        translation: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        self.next_scroll = Some((bounds, translation));
    }
}

#[test]
fn offered_search_inventory_records_exact_controls_without_editing_the_draft() {
    let temporary = tempfile::tempdir().unwrap();
    let mut report = Vec::new();
    let mut missing_rows = Vec::new();
    for &scenario in SCENARIOS {
        let initial = dialog(temporary.path(), scenario);
        let clear_default = Target::Setting(Setting::Managed(ManagedSetting::ClearDefault));
        if matches!(scenario, "managed-default" | "legacy-managed-default") {
            assert!(initial.search_target_available(clear_default));
        } else if matches!(scenario, "default" | "cleared-managed-default") {
            assert!(!initial.search_target_available(clear_default));
        }
        if scenario == "knowledge" {
            assert!(!initial.local.busy());
            if let Some(path) = std::env::var_os("KORTTY_AI_SEARCH_INVENTORY") {
                let path = std::path::PathBuf::from(path).with_file_name("knowledge-profile.json");
                std::fs::write(
                    path,
                    serde_json::to_vec_pretty(&serde_json::json!({
                        "local": initial.local_state,
                    }))
                    .unwrap(),
                )
                .unwrap();
            }
        }
        if matches!(
            scenario,
            "knowledge-loading" | "knowledge-readonly" | "readonly"
        ) {
            assert!(
                !initial.search_target_available(Target::Setting(Setting::Knowledge(
                    KnowledgeSetting::Name
                )))
            );
        }
        let offered_candidates: Vec<_> = if initial.profile_wizard_open() {
            initial
                .profiles
                .wizard_search_settings(true)
                .map(Target::Setting)
                .collect()
        } else {
            targets(initial.profiles.searchable_profile())
                .chain(imported_models(&initial.saved.java_model_hints))
                .collect()
        };
        let mut candidates = offered_candidates.clone();
        if !initial.profile_wizard_open() {
            for &setting in ProfileSetting::ALL {
                let target = Target::Setting(Setting::Profile(setting));
                if !candidates.contains(&target) {
                    candidates.push(target);
                }
            }
        }
        for target in candidates {
            let Target::Setting(setting) = target else {
                continue;
            };
            let mut dialog = dialog(temporary.path(), scenario);
            let offered =
                offered_candidates.contains(&target) && dialog.search_target_available(target);
            let mut record = serde_json::json!({
                "scenario": scenario,
                "setting": format!("{setting:?}"),
                "label": target.label(&dialog.saved.java_model_hints),
                "page": format!("{:?}",target.page()),
                "offered": offered,
            });
            if offered {
                let before = snapshot(&dialog);
                let label = target.label(&dialog.saved.java_model_hints).into_owned();
                let _ = dialog.update(Message::Search(label));
                assert!(
                    dialog.search_results().any(|candidate| candidate == target),
                    "{scenario}: {setting:?}"
                );
                // Only inspect the synchronous reveal and its widget operations;
                // the inventory must not run provider or runtime discovery tasks.
                let _ = dialog.update(Message::Reveal(target));
                assert_eq!(dialog.page, target.page(), "{scenario}: {setting:?}");
                assert_eq!(
                    dialog.revealed.setting,
                    Some(setting),
                    "{scenario}: {setting:?}"
                );
                assert_eq!(snapshot(&dialog), before, "{scenario}: {setting:?}");
                let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
                let mut ui = UserInterface::build(
                    dialog.view(Vec::new(), Vec::new()),
                    Size::new(800.0, 550.0),
                    Cache::default(),
                    &mut renderer,
                );
                ui.operate(
                    &renderer,
                    &mut operation::focusable::focus(dialog.search_id.clone()),
                );
                test_input::apply(&mut ui, &renderer, dialog.revealed.apply());
                let mut measure = Measure {
                    target: dialog.revealed.input.clone(),
                    row: dialog.revealed.row.clone(),
                    row_bounds: None,
                    control: None,
                    control_focused: false,
                    control_visible: false,
                    translation: Vector::ZERO,
                    clip: Rectangle::with_size(Size::new(800.0, 550.0)),
                    next_scroll: None,
                };
                ui.operate(&renderer, &mut measure);
                record["row_present"] = measure.row_bounds.is_some().into();
                record["control_present"] = measure.control.is_some().into();
                record["control_focused"] = measure.control_focused.into();
                if scenario == "knowledge-readonly" && setting == Setting::Control(Control::Budget)
                {
                    assert!(
                        !measure.control_focused,
                        "read-only memory budget must not become editable"
                    );
                }
                record["control_visible"] = measure.control_visible.into();
                let enabled_preference_action = match setting {
                    Setting::Hub(HubSetting::Access)
                    | Setting::LocalPreference(LocalPreference::HubAccess) => Some(
                        dialog.editable()
                            && dialog.general.features_enabled
                            && !dialog.local.busy(),
                    ),
                    Setting::LocalPreference(LocalPreference::EmbeddingSetup) => Some(
                        dialog
                            .can_open_guided_setup(Some(crate::ai_manager::setup::Role::Embedding)),
                    ),
                    Setting::LocalPreference(LocalPreference::RefreshEmbeddingModels) => Some(true),
                    _ => None,
                };
                if let Some(enabled) = enabled_preference_action {
                    assert_eq!(
                        measure.control_focused, enabled,
                        "preference action focus {setting:?} in {scenario}"
                    );
                    if enabled {
                        assert!(
                            measure.control_visible,
                            "clipped preference action {setting:?} in {scenario}"
                        );
                    }
                }

                if matches!(
                    setting,
                    Setting::Role(_)
                        | Setting::Embedding
                        | Setting::LocalPreference(
                            LocalPreference::RuntimeUpdatePolicy | LocalPreference::RuntimeBackend
                        )
                ) {
                    let enabled = dialog.editable()
                        && !dialog.local.busy()
                        && !(scenario == "local-runtime-denied"
                            && matches!(setting, Setting::LocalPreference(_)));
                    assert_eq!(
                        measure.control_focused, enabled,
                        "local preference focus {setting:?} in {scenario}"
                    );
                    if enabled {
                        assert!(
                            measure.control_visible,
                            "clipped local preference {setting:?} in {scenario}"
                        );
                    }
                }
                if scenario.starts_with("hub-") && scenario != "hub-token-unavailable" {
                    let expected = match setting {
                        Setting::Hub(HubSetting::MlxFiles) => Some(false),
                        Setting::Hub(HubSetting::Repository) => {
                            Some(!matches!(scenario, "hub-readonly" | "hub-filtered"))
                        }
                        Setting::Hub(HubSetting::Artifact) => {
                            Some(!matches!(scenario, "hub-readonly" | "hub-unverified"))
                        }
                        Setting::Hub(HubSetting::Download) => Some(!matches!(
                            scenario,
                            "hub-readonly" | "hub-unverified" | "hub-locked" | "hub-paused"
                        )),
                        Setting::Hub(HubSetting::Purpose) => {
                            Some(!matches!(scenario, "hub-readonly" | "hub-recommended"))
                        }
                        Setting::Hub(_) => Some(
                            scenario != "hub-readonly"
                                && !(scenario == "hub-results"
                                    && setting == Setting::Hub(HubSetting::ReviewRepository))
                                && !(scenario == "hub-locked"
                                    && matches!(
                                        setting,
                                        Setting::Hub(
                                            HubSetting::Search
                                                | HubSetting::ReviewRecommendation
                                                | HubSetting::ReviewRepository
                                                | HubSetting::ReviewMlx
                                                | HubSetting::DownloadMlx
                                        )
                                    )),
                        ),
                        _ => None,
                    };
                    if let Some(expected) = expected {
                        assert_eq!(
                            measure.control_focused, expected,
                            "Hub focus {setting:?} in {scenario}"
                        );
                        if expected {
                            assert!(
                                measure.control_visible,
                                "clipped Hub control {setting:?} in {scenario}"
                            );
                        }
                    }
                }
                if matches!(setting, Setting::ProfileAction(_))
                    || (scenario == "model-choices"
                        && setting == Setting::Profile(ProfileSetting::AvailableModels))
                    || (scenario == "openai"
                        && setting == Setting::Profile(ProfileSetting::CloudProvider))
                {
                    assert!(
                        measure.control_focused,
                        "enabled action target {setting:?} in {scenario}"
                    );
                    assert!(
                        measure.control_visible,
                        "clipped action target {setting:?} in {scenario}"
                    );
                }

                if scenario == "external"
                    && matches!(
                        setting,
                        Setting::Profile(
                            ProfileSetting::Connection
                                | ProfileSetting::Trust
                                | ProfileSetting::ModelMode
                                | ProfileSetting::Reasoning
                                | ProfileSetting::Vision
                                | ProfileSetting::PromptPreset
                                | ProfileSetting::Timeout
                                | ProfileSetting::OutputLimit
                                | ProfileSetting::Tokenizer
                                | ProfileSetting::Web(WebSetting::Provider)
                        )
                    )
                {
                    assert!(
                        measure.control_focused,
                        "editable profile target {setting:?}"
                    );
                    assert!(
                        measure.control_visible,
                        "clipped profile target {setting:?}"
                    );
                }

                if let Some(bounds) = measure.control {
                    record["control_bounds"] =
                        serde_json::json!([bounds.x, bounds.y, bounds.width, bounds.height]);
                }
                if measure.row_bounds.is_none() {
                    missing_rows.push(format!("{scenario}: {setting:?}"));
                }
            }
            report.push(record);
        }
    }
    if let Some(path) = std::env::var_os("KORTTY_AI_SEARCH_INVENTORY") {
        std::fs::write(path, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    }
    assert!(
        missing_rows.is_empty(),
        "Offered targets without rows: {missing_rows:?}"
    );
}
