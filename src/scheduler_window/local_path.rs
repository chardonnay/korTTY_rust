use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::{Task, widget::Id, window};

use super::{Field, Message, Page, SchedulerView, SchedulerWindow};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FieldTarget {
    Transfer,
    ArchiveCopy,
}

impl FieldTarget {
    pub(super) fn field(self) -> Field {
        match self {
            Self::Transfer => Field::LocalFile,
            Self::ArchiveCopy => Field::ArchiveDownload,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Mode {
    File,
    Folder,
    Destination,
}

impl Mode {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::File => "Browse files…",
            Self::Folder => "Browse folders…",
            Self::Destination => "Choose destination…",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::File => "Select a local file",
            Self::Folder => "Select a local folder",
            Self::Destination => "Choose a local destination path",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Request {
    pub(super) target: FieldTarget,
    pub(super) mode: Mode,
}

impl Request {
    pub(super) fn focus(self, scope: &Id) -> Id {
        Id::from(format!(
            "{scope:?}/local-path/{:?}/{:?}",
            self.target, self.mode
        ))
    }
}

pub(super) struct Pending {
    ticket: Arc<()>,
    request: Request,
    owner: window::Id,
    source: super::form::Source,
    original: String,
}

impl SchedulerView {
    fn can_pick_local_path(&self) -> bool {
        self.page == Page::Action
            && self.confirm.is_none()
            && self.hosted_close.is_none()
            && !self.browsing_directory()
            && !self.reviewing_ownership()
    }

    pub(super) fn reconcile_local_path_picker(&mut self) {
        if self.local_path_picker.as_ref().is_some_and(|pending| {
            !self.can_pick_local_path()
                || self.draft.source != pending.source
                || self.draft.local_path_for_picker(pending.request)
                    != Some(pending.original.as_str())
        }) {
            self.local_path_picker = None;
        }
    }

    fn start_local_path_picker(
        &mut self,
        owner: window::Id,
        request: Request,
    ) -> Option<(Arc<()>, PathBuf)> {
        if !self.can_pick_local_path() || self.local_path_picker.is_some() {
            return None;
        }
        let current = self.draft.local_path_for_picker(request)?;
        let ticket = Arc::new(());
        self.local_path_picker = Some(Pending {
            ticket: ticket.clone(),
            request,
            owner,
            source: self.draft.source,
            original: current.to_owned(),
        });
        Some((ticket, PathBuf::from(current)))
    }

    fn finish_local_path_picker(
        &mut self,
        owner: Option<window::Id>,
        ticket: &Arc<()>,
        path: Option<&Path>,
    ) -> Option<(Request, Option<String>)> {
        self.reconcile_local_path_picker();
        let pending = self.local_path_picker.as_ref()?;
        if !Arc::ptr_eq(&pending.ticket, ticket) {
            return None;
        }
        let pending = self.local_path_picker.take()?;
        if owner != Some(pending.owner) {
            return None;
        }
        let path = path
            .filter(|path| path.is_absolute())
            .and_then(Path::to_str)
            .filter(|path| *path != pending.original && !path.chars().any(char::is_control))
            .map(str::to_owned);
        Some((pending.request, path))
    }
}

impl SchedulerWindow {
    pub(crate) fn pick_local_path(
        &self,
        view: &mut SchedulerView,
        owner: window::Id,
        request: Request,
    ) -> Task<Message> {
        if self.draining || !self.draft_matches(view) {
            return Task::none();
        }
        let Some((ticket, current)) = view.start_local_path_picker(owner, request) else {
            return Task::none();
        };
        pick(owner, request.mode, current)
            .map(move |path| Message::LocalPathPicked(ticket.clone(), path))
    }

    pub(crate) fn local_path_picked(
        &mut self,
        view: &mut SchedulerView,
        owner: Option<window::Id>,
        ticket: &Arc<()>,
        path: Option<&Path>,
    ) -> Task<Message> {
        let owner = owner.filter(|_| !self.draining && self.draft_matches(view));
        let Some((request, path)) = view.finish_local_path_picker(owner, ticket, path) else {
            return Task::none();
        };
        if let Some(path) = path {
            self.update_view(view, Message::Edit(request.target.field(), path));
        }
        view.focus_local_path_picker(request)
    }
}

fn pick(owner: window::Id, mode: Mode, current: PathBuf) -> Task<Option<PathBuf>> {
    let directory = current
        .ancestors()
        .find(|path| path.is_absolute() && path.is_dir());
    if mode == Mode::Folder {
        return crate::terminal_logging::pick_folder_with_title(
            owner,
            directory.map(Path::to_owned),
            mode.title(),
        );
    }
    let directory = directory.map(Path::to_owned);
    window::run(owner, move |owner| {
        let mut picker = rfd::AsyncFileDialog::new()
            .set_parent(owner)
            .set_title(mode.title());
        if let Some(directory) = directory {
            picker = picker.set_directory(directory);
        }
        if let Some(name) = current.file_name().and_then(|name| name.to_str()) {
            picker = picker.set_file_name(name);
        }
        async move {
            let file = if mode == Mode::Destination {
                picker.save_file().await
            } else {
                picker.pick_file().await
            };
            file.map(|file| file.path().to_owned())
        }
    })
    .then(Task::future)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduler_window::form::Source;

    fn transfer(mode: Mode) -> Request {
        Request {
            target: FieldTarget::Transfer,
            mode,
        }
    }

    #[test]
    fn local_picker_cancels_without_edits_and_rejects_late_results() {
        let owner = window::Id::unique();
        let mut view = SchedulerView::default();
        view.draft.select_source(Source::RemoteUpload);
        assert!(
            view.start_local_path_picker(owner, transfer(Mode::File))
                .is_none()
        );
        view.page = Page::Action;
        assert!(
            view.start_local_path_picker(owner, transfer(Mode::Folder))
                .is_none()
        );
        let (old, _) = view
            .start_local_path_picker(owner, transfer(Mode::File))
            .unwrap();
        assert!(
            view.start_local_path_picker(owner, transfer(Mode::File))
                .is_none()
        );
        assert_eq!(
            view.finish_local_path_picker(Some(owner), &old, None),
            Some((transfer(Mode::File), None))
        );
        assert!(!view.dirty);
        let (ticket, _) = view
            .start_local_path_picker(owner, transfer(Mode::File))
            .unwrap();
        let selected = std::env::temp_dir().join("chosen upload");
        assert!(
            view.finish_local_path_picker(Some(owner), &old, Some(&selected))
                .is_none()
        );
        assert!(
            view.finish_local_path_picker(Some(window::Id::unique()), &ticket, Some(&selected))
                .is_none()
        );

        let (ticket, _) = view
            .start_local_path_picker(owner, transfer(Mode::File))
            .unwrap();
        view.draft.set(Field::LocalFile, "manually edited".into());
        assert!(
            view.finish_local_path_picker(Some(owner), &ticket, Some(&selected))
                .is_none()
        );
        assert_eq!(
            view.draft.local_path_for_picker(transfer(Mode::File)),
            Some("manually edited")
        );
    }

    #[test]
    fn local_picker_applies_only_the_current_field_and_keeps_the_store_unwritten() {
        let root = tempfile::tempdir().unwrap();
        let jobs = root.path().join("jobs.json");
        let mut scheduler = SchedulerWindow::open(jobs.clone()).unwrap();
        let mut view = SchedulerView::default();
        let owner = window::Id::unique();
        let output = root.path().join("later archive.zip");
        let download = transfer(Mode::Destination);
        runtime_action(&mut scheduler, &mut view, Source::RemoteDownload);
        let (old, _) = view.start_local_path_picker(owner, download).unwrap();
        runtime_action(&mut scheduler, &mut view, Source::RemoteArchive);
        let archive = Request {
            target: FieldTarget::ArchiveCopy,
            mode: Mode::Destination,
        };
        let (current, _) = view.start_local_path_picker(owner, archive).unwrap();
        let before = std::fs::read(&jobs).ok();
        let _ = scheduler.local_path_picked(&mut view, Some(owner), &old, Some(&output));
        assert_eq!(view.draft.local_path_for_picker(archive), Some(""));
        let _ = scheduler.local_path_picked(&mut view, Some(owner), &current, Some(&output));
        assert_eq!(view.draft.local_path_for_picker(archive), output.to_str());
        assert!(view.dirty());
        assert_eq!(std::fs::read(&jobs).ok(), before);
        assert!(!output.exists());

        runtime_action(&mut scheduler, &mut view, Source::RemoteDownload);
        assert_eq!(view.draft.local_path_for_picker(download), Some(""));
        let (late, _) = view.start_local_path_picker(owner, download).unwrap();
        scheduler.update_view(&mut view, Message::New);
        runtime_action(&mut scheduler, &mut view, Source::RemoteDownload);
        let _ = scheduler.local_path_picked(&mut view, Some(owner), &late, Some(&output));
        assert_eq!(view.draft.local_path_for_picker(download), Some(""));
    }

    fn runtime_action(scheduler: &mut SchedulerWindow, view: &mut SchedulerView, source: Source) {
        scheduler.update_view(view, Message::Page(Page::Action));
        scheduler.update_view(view, Message::CommandSource(source));
    }
}
