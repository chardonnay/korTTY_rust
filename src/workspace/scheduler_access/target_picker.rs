use crate::scheduler_window::{self, DirectoryField, target_picker::Event, working_directory};
use crate::workspace::{Message, Workspace, dialog_placement::Kind};
use iced::{Element, Size, Task, keyboard::Modifiers, window};

pub(in crate::workspace) struct Window {
    pub(in crate::workspace) owner: window::Id,
    pub(in crate::workspace) parent: window::Id,
    pub(in crate::workspace) closing: bool,
    picker: Picker,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Picker {
    Targets,
    Directory(DirectoryField),
}

impl Workspace {
    pub(in crate::workspace) fn scheduler_picker_title(
        &self,
        id: window::Id,
    ) -> Option<&'static str> {
        Some(match self.scheduler_picker_windows.get(&id)?.picker {
            Picker::Targets => "JobScheduler targets",
            Picker::Directory(_) => "Select Remote Directory",
        })
    }

    pub(in crate::workspace) fn scheduler_picker_view(
        &self,
        id: window::Id,
    ) -> Option<Element<'_, Message>> {
        let child = self.scheduler_picker_windows.get(&id)?;
        if matches!(child.picker, Picker::Directory(_)) {
            let view = self
                .scheduler_views
                .get(&child.owner)
                .and_then(|view| view.directory_browser_view());
            return Some(view.map_or_else(
                || iced::widget::space::vertical().into(),
                |view| {
                    view.map(move |event| {
                        Message::Scheduler(id, scheduler_window::Message::DirectoryBrowser(event))
                    })
                },
            ));
        }
        let view = self
            .scheduler
            .as_ref()
            .zip(self.scheduler_views.get(&child.owner))
            .and_then(|(scheduler, view)| scheduler.target_picker_view(view));
        let view = view.unwrap_or_else(|| {
            iced::widget::column![
                iced::widget::text("The Scheduler draft changed. Close this selection and reopen it from the current job."),
                iced::widget::button("Close").on_press(Event::Close),
            ].spacing(12).padding(16).into()
        });
        Some(view.map(move |event| Message::SchedulerTargets(id, event)))
    }

    pub(super) fn reconcile_scheduler_targets(
        &mut self,
        owner: window::Id,
        open: bool,
    ) -> Task<Message> {
        let present = self
            .scheduler_views
            .get(&owner)
            .is_some_and(|view| view.target_picker().is_some());
        let existing = self
            .scheduler_picker_windows
            .iter()
            .find_map(|(&id, child)| {
                (child.owner == owner && child.picker == Picker::Targets)
                    .then_some((id, child.closing))
            });
        if let Some((id, closing)) = existing {
            if !present && !closing {
                return self.close_scheduler_picker(id);
            }
            return if open && !closing {
                window::gain_focus(id)
            } else {
                Task::none()
            };
        }
        if !open || !present {
            return Task::none();
        }
        let Some((_, opened)) = self.open_scheduler_picker(owner, Picker::Targets) else {
            return Task::none();
        };
        let focus = self.scheduler_views[&owner]
            .target_picker()
            .unwrap()
            .focus_search();
        opened.chain(focus)
    }

    pub(super) fn show_scheduler_directory(
        &mut self,
        owner: window::Id,
        field: DirectoryField,
    ) -> Task<Message> {
        self.open_scheduler_picker(owner, Picker::Directory(field))
            .map_or_else(Task::none, |(_, opened)| opened)
    }

    fn scheduler_picker_parent(&self, owner: window::Id) -> Option<window::Id> {
        if self.is_scheduler_window(owner) {
            Some(owner)
        } else {
            self.hosted_tool_owner(owner)
        }
    }

    fn open_scheduler_picker(
        &mut self,
        owner: window::Id,
        picker: Picker,
    ) -> Option<(window::Id, Task<Message>)> {
        let parent = self.scheduler_picker_parent(owner)?;
        let (kind, height) = match picker {
            Picker::Targets => (Kind::JobSchedulerTargets, 560.0),
            Picker::Directory(_) => (Kind::JobSchedulerDirectory, 580.0),
        };
        let (id, opened) = self.open_owned_placed_dialog(
            parent,
            kind,
            window::Settings {
                size: Size::new(720.0, height),
                min_size: Some(Size::new(500.0, 340.0)),
                exit_on_close_request: false,
                ..Default::default()
            },
            None,
        );
        self.scheduler_picker_windows.insert(
            id,
            Window {
                owner,
                parent,
                closing: false,
                picker,
            },
        );
        Some((id, opened))
    }

    pub(in crate::workspace) fn scheduler_target_modifiers(
        &mut self,
        id: window::Id,
        modifiers: Modifiers,
    ) {
        if let Some(child) = self.scheduler_picker_windows.get(&id)
            && let Some(picker) = self
                .scheduler_views
                .get_mut(&child.owner)
                .and_then(|view| view.target_picker_mut())
        {
            picker.modifiers = modifiers;
        }
    }

    pub(in crate::workspace) fn update_scheduler_targets(
        &mut self,
        id: window::Id,
        event: Event,
    ) -> Task<Message> {
        let Some(child) = self
            .scheduler_picker_windows
            .get(&id)
            .filter(|child| !child.closing)
        else {
            return Task::none();
        };
        let owner = child.owner;
        let parent = self.scheduler_picker_parent(owner);
        if parent != Some(child.parent) || !self.scheduler_views.contains_key(&owner) {
            return self.close_scheduler_picker(id);
        }
        match event {
            Event::Focus => return iced_runtime::window::gain_focus_from(id, child.parent),
            Event::Close => return self.close_scheduler_picker(id),
            _ if child.picker != Picker::Targets => return Task::none(),
            Event::Traverse(backwards) => {
                return self
                    .scheduler_views
                    .get(&owner)
                    .and_then(|view| view.target_picker())
                    .map_or_else(Task::none, |picker| picker.traverse(backwards));
            }
            _ => {}
        }
        self.update_scheduler(owner, scheduler_window::Message::TargetPicker(event))
    }

    pub(in crate::workspace) fn update_scheduler_directory(
        &mut self,
        id: window::Id,
        event: working_directory::Message,
    ) -> Task<Message> {
        let Some(child) = self
            .scheduler_picker_windows
            .get(&id)
            .filter(|child| !child.closing && matches!(child.picker, Picker::Directory(_)))
        else {
            return Task::none();
        };
        let owner = child.owner;
        if self.scheduler_picker_parent(owner) != Some(child.parent)
            || matches!(event, working_directory::Message::Cancel)
        {
            return self.close_scheduler_picker(id);
        }
        let task = self.update_scheduler(owner, scheduler_window::Message::DirectoryBrowser(event));
        if self
            .scheduler_views
            .get(&owner)
            .is_some_and(|view| view.browsing_directory())
        {
            task
        } else {
            task.chain(self.close_scheduler_picker(id))
        }
    }

    pub(in crate::workspace) fn close_scheduler_picker(&mut self, id: window::Id) -> Task<Message> {
        let Some(child) = self
            .scheduler_picker_windows
            .get_mut(&id)
            .filter(|child| !child.closing)
        else {
            return Task::none();
        };
        child.closing = true;
        let (owner, parent, picker) = (child.owner, child.parent, child.picker);
        if let Some(view) = self.scheduler_views.get_mut(&owner) {
            match picker {
                Picker::Targets => view.cancel_target_picker(),
                Picker::Directory(_) => view.cancel_directory_browser(),
            }
        }
        self.close_placed_dialog_and_focus(id, parent)
    }

    pub(super) fn close_scheduler_picker_owner(&mut self, owner: window::Id) -> Task<Message> {
        let children: Vec<_> = self
            .scheduler_picker_windows
            .iter()
            .filter_map(|(&id, child)| (child.owner == owner).then_some(id))
            .collect();
        Task::batch(
            children
                .into_iter()
                .map(|id| self.close_scheduler_picker(id)),
        )
    }

    pub(in crate::workspace) fn scheduler_picker_closed(
        &mut self,
        id: window::Id,
    ) -> Task<Message> {
        let Some(child) = self.scheduler_picker_windows.remove(&id) else {
            return Task::none();
        };
        let owner_visible = if child.owner == child.parent {
            self.is_scheduler_window(child.parent)
        } else {
            self.active_hosted_tab(child.parent)
                .is_some_and(|tab| tab.instance == child.owner)
        };
        let restore = owner_visible
            && !self.exiting
            && !self.main_placement_closing.contains(&child.parent)
            && self.owner_dialog(child.parent).is_none();
        let Some(view) = self.scheduler_views.get_mut(&child.owner) else {
            return Task::none();
        };
        match child.picker {
            Picker::Targets => {
                view.cancel_target_picker();
                self.scheduler
                    .as_ref()
                    .filter(|_| restore)
                    .map_or_else(Task::none, |runtime| {
                        view.focus_target_picker_opener(runtime)
                    })
            }
            Picker::Directory(field) => {
                view.cancel_directory_browser();
                if restore {
                    view.focus_directory_picker_opener(field)
                } else {
                    Task::none()
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection_store::Store as ConnectionStore;
    use crate::scheduler_window::SchedulerWindow;
    use crate::settings_search::test_input;
    use iced::keyboard::{Key, key::Named};
    use iced::{Font, Renderer};
    use iced_runtime::{UserInterface, user_interface::Cache};

    #[test]
    fn scheduler_directory_picker_owns_focus_and_only_changes_the_draft_on_select() {
        use working_directory::{Message as Directory, tests::stage_directory_listing};

        for hosted in [false, true] {
            let scratch = crate::snippets::tests::Profile::new();
            let jobs = scratch.0.join("jobs.json");
            let mut workspace = Workspace {
                scheduler: Some(SchedulerWindow::open(jobs.clone()).unwrap()),
                ..Default::default()
            };
            workspace.window_settings.open_tool_windows_as_tabs = hosted;
            let (main, _) = workspace.open_window(false);
            let _ = workspace.show_scheduler(main);
            let owner = if hosted {
                workspace
                    .hosted_tool_in(main, crate::workspace::tool_tabs::Kind::Scheduler)
                    .unwrap()
            } else {
                *workspace.scheduler_owners.keys().next().unwrap()
            };
            let parent = if hosted { main } else { owner };
            let field = DirectoryField::WorkingDirectory;

            for select in [false, true] {
                stage_directory_listing(
                    workspace.scheduler_views.get_mut(&owner).unwrap(),
                    field,
                    "/verified directory",
                );
                let _ = workspace.show_scheduler_directory(owner, field);
                let (&child, state) = workspace.scheduler_picker_windows.iter().next().unwrap();
                assert_eq!(state.parent, parent);
                assert_eq!(workspace.owner_dialog(parent).unwrap().0, child);
                let event = if select {
                    Message::Scheduler(
                        child,
                        scheduler_window::Message::DirectoryBrowser(Directory::Choose),
                    )
                } else {
                    let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
                    let mut ui = UserInterface::build(
                        workspace.scheduler_picker_view(child).unwrap(),
                        Size::new(500.0, 340.0),
                        Cache::default(),
                        &mut renderer,
                    );
                    let events =
                        test_input::press(&mut ui, &mut renderer, Key::Named(Named::Escape), None);
                    assert!(
                        matches!(events.as_slice(), [Message::Scheduler(id, scheduler_window::Message::DirectoryBrowser(Directory::Cancel))] if *id == child)
                    );
                    events.into_iter().next().unwrap()
                };
                let _ = workspace.update(event);
                assert!(workspace.scheduler_picker_windows[&child].closing);
                assert!(!workspace.scheduler_views[&owner].browsing_directory());
                assert_eq!(workspace.scheduler_views[&owner].dirty(), select);
                let _ = workspace.update(Message::Window(child, window::Event::Closed));
                assert!(workspace.scheduler_picker_windows.is_empty());
                assert!(workspace.owner_dialog(parent).is_none());
                assert!(!jobs.exists());
            }
        }
    }

    #[test]
    fn owned_picker_reentry_close_and_parent_removal_preserve_the_job_draft() {
        for hosted in [false, true] {
            let scratch = crate::snippets::tests::Profile::new();
            let scheduler = SchedulerWindow::open(scratch.0.join("jobs.json")).unwrap();
            let mut workspace = Workspace {
                scheduler: Some(scheduler),
                ..Default::default()
            };
            workspace.window_settings.open_tool_windows_as_tabs = hosted;
            let (parent, _) = workspace.open_window(false);
            let _ = workspace.show_scheduler(parent);
            let owner = if hosted {
                workspace
                    .hosted_tool_in(parent, crate::workspace::tool_tabs::Kind::Scheduler)
                    .unwrap()
            } else {
                *workspace.scheduler_owners.keys().next().unwrap()
            };
            let mut store = ConnectionStore::open(scratch.0.join("connections.json")).unwrap();
            store.create_group(None, "Fixture targets").unwrap();
            workspace
                .scheduler
                .as_mut()
                .unwrap()
                .set_connections(Some(&store));
            let _ = workspace.scheduler.as_mut().unwrap().update_view(
                workspace.scheduler_views.get_mut(&owner).unwrap(),
                scheduler_window::Message::TargetPicker(Event::Open),
            );
            let _ = workspace.reconcile_scheduler_targets(owner, true);
            let (&child, state) = workspace.scheduler_picker_windows.iter().next().unwrap();
            assert_eq!(state.owner, owner);
            assert_eq!(state.parent, if hosted { parent } else { owner });
            assert!(workspace.scheduler_picker_view(child).is_some());
            assert_eq!(workspace.owner_dialog(state.parent).unwrap().0, child);
            let _ = workspace.reconcile_scheduler_targets(owner, true);
            assert_eq!(workspace.scheduler_picker_windows.len(), 1);
            let _ = workspace.update_scheduler_targets(child, Event::Close);
            assert!(workspace.scheduler_views[&owner].target_picker().is_none());
            assert!(workspace.scheduler_picker_windows[&child].closing);
            assert_eq!(
                workspace
                    .update_scheduler(owner, scheduler_window::Message::TargetPicker(Event::Open))
                    .units(),
                0
            );
            let restored = workspace.update(Message::Window(child, window::Event::Closed));
            assert!(workspace.scheduler_picker_windows.is_empty());
            assert!(!scratch.0.join("jobs.json").exists());
            {
                let mut renderer = Renderer::new(Font::DEFAULT, 13.0.into());
                let mut ui = UserInterface::build(
                    workspace.scheduler_view(owner).unwrap(),
                    Size::new(700.0, 440.0),
                    Cache::default(),
                    &mut renderer,
                );
                test_input::apply(&mut ui, &renderer, restored);
                assert!(matches!(
                    test_input::press(&mut ui, &mut renderer, Key::Named(Named::Enter), None)
                        .as_slice(),
                    [Message::Scheduler(id, scheduler_window::Message::TargetPicker(Event::Open))]
                        if *id == owner
                ));
            }
            let _ = workspace.scheduler.as_mut().unwrap().update_view(
                workspace.scheduler_views.get_mut(&owner).unwrap(),
                scheduler_window::Message::TargetPicker(Event::Open),
            );
            let _ = workspace.reconcile_scheduler_targets(owner, true);
            let child = *workspace.scheduler_picker_windows.keys().next().unwrap();
            let _ = if hosted {
                workspace.remove_hosted_scheduler(owner)
            } else {
                workspace.close_native_scheduler_after_preflight(owner)
            };
            assert!(workspace.scheduler_picker_windows[&child].closing);
            assert_eq!(workspace.scheduler_picker_closed(child).units(), 0);
        }
    }
}
