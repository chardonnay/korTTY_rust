//! Reviewed Java model associations against the local model inventory.

use std::{io, path::Path, sync::Arc};

use iced::{
    Element,
    widget::{button, column, text},
};

use crate::ai_manager::java_models::{self, Preference, Preferences, Role};
use crate::local_ai::{managed_models, mlx_models, mlx_runtime};
use crate::workspace::dialog_design::keyboard_table;

use super::{Configuration, Dialog, EmbeddingScope, Message, ModelId, State, managed};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Review {
    role: Role,
    source: Preference,
    target: Arc<managed::ReviewedModel>,
}

impl Review {
    pub(in crate::ai_manager) fn role(&self) -> Role {
        self.role
    }

    fn target_id(&self) -> ModelId {
        match self.target.as_ref() {
            managed::ReviewedModel::Gguf(model) => ModelId::Gguf(model.id.clone()),
            managed::ReviewedModel::Mlx(model) => ModelId::Mlx(model.id.clone()),
        }
    }

    fn target_label(&self) -> String {
        let (kind, id) = match self.target.as_ref() {
            managed::ReviewedModel::Gguf(model) => ("GGUF", &model.id),
            managed::ReviewedModel::Mlx(model) => ("MLX", &model.id),
        };
        format!("{} · {kind} · {id}", self.target.name())
    }

    pub(in crate::ai_manager) fn open(&self, root: &Path) -> io::Result<LocalModel> {
        java_models::require_review_policy()?;
        match self.target.as_ref() {
            managed::ReviewedModel::Gguf(model) => {
                let opened = managed_models::Registry::new(root.to_owned()).open(&model.id)?;
                if opened.model == *model {
                    return Ok(LocalModel::Gguf(opened));
                }
            }
            managed::ReviewedModel::Mlx(model) if mlx_runtime::supported() => {
                let opened = mlx_models::Registry::new(root).open(&model.id)?;
                if opened.model == *model {
                    return Ok(LocalModel::Mlx(opened));
                }
            }
            _ => {}
        }
        Err(io::Error::other(
            "The reviewed model registration changed. Refresh and select it again.",
        ))
    }

    pub(in crate::ai_manager) fn commit_default(
        &self,
        root: &Path,
        change: managed::DefaultChange,
    ) -> io::Result<Option<ModelId>> {
        let model = self.open(root)?;
        change.commit_checked(root, || {
            let current = Configuration::load_from(root)?;
            if current.java_model_preferences.get(self.role) != Some(&self.source) {
                return Err(io::Error::other(
                    "The imported Java model selection changed. Reopen AI Manager and review it again.",
                ));
            }
            model.revalidate()
        })
    }
}

pub(in crate::ai_manager) enum LocalModel {
    Gguf(managed_models::OpenedModel),
    Mlx(mlx_models::Opened),
}

impl LocalModel {
    pub(in crate::ai_manager) fn revalidate(&self) -> io::Result<()> {
        java_models::require_review_policy()?;
        match self {
            Self::Gguf(model) => model.revalidate(),
            Self::Mlx(model) => model.revalidate(),
        }
    }
}

impl Dialog {
    pub(in crate::ai_manager) fn java_model_review(
        &self,
        role: Role,
        preferences: &Preferences,
        state: &State,
    ) -> Option<Review> {
        let source = preferences.get(role)?;
        if self.busy() || !self.can_select_installed() {
            return None;
        }
        let target = {
            let mut gguf = self.managed.selected_models();
            let mut mlx = self.mlx.selected_models();
            match (gguf.next(), mlx.next()) {
                (Some(model), None)
                    if gguf.next().is_none()
                        && source.gguf == Some(model.purpose)
                        && (role == Role::Default
                            || self.embedding_available(&model.id)
                                && state.managed_embedding.as_deref() != Some(&model.id)) =>
                {
                    managed::ReviewedModel::Gguf(model.clone())
                }
                (None, Some(model))
                    if mlx.next().is_none()
                        && role == Role::Default
                        && source.mlx
                        && mlx_runtime::supported() =>
                {
                    managed::ReviewedModel::Mlx(model.clone())
                }
                _ => return None,
            }
        };
        let review = Review {
            role,
            source: source.clone(),
            target: Arc::new(target),
        };
        if role == Role::Default && self.java_default_change(&review, state).is_none() {
            return None;
        }
        Some(review)
    }

    pub(in crate::ai_manager) fn java_default_change(
        &self,
        review: &Review,
        state: &State,
    ) -> Option<managed::DefaultChange> {
        self.managed.default_change(
            Some(review.target_id()),
            state.default_managed_model.as_deref(),
        )
    }

    pub(in crate::ai_manager) fn stage_java_embedding(
        &mut self,
        review: Review,
        state: &mut State,
        saved: &State,
    ) {
        let ModelId::Gguf(id) = review.target_id() else {
            return;
        };
        let _ = self.update_with_vault(
            Message::EmbeddingSource(EmbeddingScope::Default, Some(id.clone())),
            state,
            saved,
            true,
            None,
        );
        if state.managed_embedding.as_deref() == Some(&id) {
            self.java_embedding_review = Some(review);
        }
    }

    pub(in crate::ai_manager) fn java_embedding_review(&self) -> Option<Review> {
        self.java_embedding_review.clone()
    }

    pub(super) fn java_model_preferences_view(
        &self,
        preferences: &Preferences,
        state: &State,
        can_request: bool,
    ) -> Option<Element<'static, Message>> {
        if preferences.is_empty() {
            return None;
        }
        let mut section = column![
            text("Imported Java Model Selections").size(17),
            text("Select one compatible registered model above. Confirm the local model shown for the Java selection.")
                .size(13)
                .wrapping(text::Wrapping::WordOrGlyph),
        ]
        .spacing(8);
        for role in Role::ALL {
            let Some(source) = preferences.get(role) else {
                continue;
            };
            let mut kinds = Vec::new();
            if let Some(purpose) = source.gguf {
                kinds.push(format!("GGUF · {purpose}"));
            }
            if source.mlx {
                kinds.push("MLX · Chat".into());
            }
            let detail = if kinds.is_empty() {
                "No compatible source registration in the backup".into()
            } else {
                kinds.join(" or ")
            };
            section = section.push(
                text(format!("{} · {} · {detail}", role.label(), source.id))
                    .size(13)
                    .wrapping(text::Wrapping::WordOrGlyph),
            );
            if let Some(review) = self.java_model_review(role, preferences, state) {
                let label = format!(
                    "Use {} for the Java {}",
                    review.target_label(),
                    role.label().to_lowercase()
                );
                let action = can_request.then_some(Message::AdoptJavaModel(review));
                section = section.push(keyboard_table::action(
                    button(text(label).wrapping(text::Wrapping::WordOrGlyph))
                        .on_press_maybe(action.clone())
                        .into(),
                    action,
                    true,
                ));
            }
        }
        Some(section.into())
    }
}
