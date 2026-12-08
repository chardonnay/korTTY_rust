//! The shared design editor hosted by the AI Manager.

use iced::widget::{Id, column, container, scrollable, text};
use iced::{Element, Length, Task, window};

use super::super::agent_design_name::{Action, Prompt};
use super::{Desktop, Edit, Editor, Message, WindowSettings, focus_preview};

pub(in crate::workspace) struct ManagerPage {
    editor: Editor,
    viewport: Id,
    prompt: Option<Prompt>,
    problem: Option<String>,
}

impl Default for ManagerPage {
    fn default() -> Self {
        Self {
            editor: Editor::default(),
            viewport: Id::unique(),
            prompt: None,
            problem: None,
        }
    }
}

impl ManagerPage {
    pub(in crate::workspace) fn cancel_prompt(&mut self) -> bool {
        self.prompt.take().is_some()
    }

    pub(in crate::workspace) fn entered(&mut self, settings: &WindowSettings) {
        self.editor.replay(settings);
    }

    pub(in crate::workspace) fn view<'a>(
        &'a self,
        settings: &'a WindowSettings,
        id: window::Id,
    ) -> Element<'a, Desktop> {
        if let Some(prompt) = &self.prompt {
            return container(prompt.view(&settings.ai_agent_designs))
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
        }
        let editor = scrollable(self.editor.view(settings, id))
            .id(self.viewport.clone())
            .translate_cursor_moves(true)
            .height(Length::Fill);
        let content = column![
            editor,
            self.problem
                .as_deref()
                .map(|message| text(message).size(13).style(text::danger)),
        ]
        .spacing(8)
        .padding(12)
        .height(Length::Fill);
        self.editor.preview_keyboard(content.into(), settings, id)
    }

    pub(in crate::workspace) fn update(
        &mut self,
        settings: &mut WindowSettings,
        id: window::Id,
        event: Desktop,
    ) -> Task<Desktop> {
        let edit = match event {
            Desktop::Settings(Message::Cancel(owner))
                if self
                    .prompt
                    .as_ref()
                    .is_some_and(|prompt| prompt.id == owner) =>
            {
                self.cancel_prompt();
                return Task::none();
            }
            Desktop::Settings(Message::AgentDesignName(owner, action)) => {
                let Some(prompt) = self.prompt.as_mut().filter(|prompt| prompt.id == owner) else {
                    return Task::none();
                };
                match action {
                    Action::Focus => return prompt.focus(),
                    Action::Input(name) => {
                        prompt.set_name(name);
                        return Task::none();
                    }
                    Action::Submit if prompt.valid(&settings.ai_agent_designs) => {
                        let prompt = self.prompt.take().expect("validated combination name");
                        Edit::ApplyName(prompt.operation, prompt.name)
                    }
                    Action::Submit => return Task::none(),
                }
            }
            Desktop::Settings(Message::AgentDesignCatalog(owner, edit))
                if owner == id && self.prompt.is_none() =>
            {
                edit
            }
            _ => return Task::none(),
        };
        match edit {
            Edit::PromptName(operation) => {
                let Some(name) = operation.suggestion(&settings.ai_agent_designs) else {
                    return Task::none();
                };
                let prompt = Prompt::new(window::Id::unique(), operation, name);
                let focus = prompt.focus();
                self.prompt = Some(prompt);
                return focus;
            }
            Edit::FocusPreview(backwards) => {
                return focus_preview(id, self.viewport.clone(), backwards);
            }
            Edit::Demo(action) => {
                self.editor.demo.layout = self
                    .editor
                    .preview_layout(&settings.ai_agent_designs, settings.ai_agent_design);
                self.editor.demo.update(action);
                return Task::none();
            }
            _ => {}
        }
        let mut next = settings.clone();
        if let Some(task) = self
            .editor
            .edit_preferences(&mut next, id, &self.viewport, edit)
        {
            return task;
        }
        if next.ai_agent_design != settings.ai_agent_design
            || next.ai_agent_designs != settings.ai_agent_designs
            || next.ai_agent_panel != settings.ai_agent_panel
            || next.ai_agent_design_auto_hide_seconds != settings.ai_agent_design_auto_hide_seconds
            || next.ai_agent_design_reduced_animations
                != settings.ai_agent_design_reduced_animations
        {
            match crate::profile::window_settings_path().and_then(|path| next.save(&path)) {
                Ok(()) => {
                    *settings = next;
                    self.problem = None;
                }
                Err(error) => {
                    self.editor.replay(settings);
                    self.problem = Some(format!("Could not save agent design settings ({error})."));
                }
            }
        }
        Task::none()
    }
}
