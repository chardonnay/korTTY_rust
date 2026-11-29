use super::*;
use iced::advanced::{widget::Operation, widget::operation};
use iced::{Rectangle, Renderer, Size};
use iced_runtime::{UserInterface, user_interface::Cache};

#[test]
fn find_and_replace_keep_the_document_readable_in_compact_loaded_editors() {
    struct Probe {
        editor_id: widget::Id,
        find_id: widget::Id,
        document: Option<Rectangle>,
        find: Option<Rectangle>,
        replacement: Option<Rectangle>,
        labels: Vec<(String, Rectangle)>,
        scrollables: Vec<(Option<widget::Id>, Rectangle, Rectangle)>,
    }
    impl Operation for Probe {
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
            visit(self);
        }
        fn focusable(
            &mut self,
            id: Option<&widget::Id>,
            bounds: Rectangle,
            _: &mut dyn operation::Focusable,
        ) {
            if id == Some(&self.editor_id) {
                self.document = Some(bounds);
            }
        }
        fn text_input(
            &mut self,
            id: Option<&widget::Id>,
            bounds: Rectangle,
            _: &mut dyn operation::TextInput,
        ) {
            if id == Some(&self.find_id) {
                self.find = Some(bounds);
            } else if id.is_none() {
                self.replacement = Some(bounds);
            }
        }
        fn text(&mut self, _: Option<&widget::Id>, bounds: Rectangle, text: &str) {
            if [
                "Previous",
                "Next",
                "Close",
                "Regex",
                "Case sensitive",
                "Selection only",
                "Replace",
                "Replace All",
            ]
            .contains(&text)
            {
                self.labels.push((text.into(), bounds));
            }
        }
        fn scrollable(
            &mut self,
            id: Option<&widget::Id>,
            viewport: Rectangle,
            content: Rectangle,
            _: iced::Vector,
            _: &mut dyn operation::Scrollable,
        ) {
            self.scrollables.push((id.cloned(), viewport, content));
        }
    }
    for size in [
        Size::new(600.0, 264.0),
        Size::new(600.0, 320.0),
        Size::new(640.0, 344.0),
        Size::new(1050.0, 604.0),
    ] {
        for read_only in [false, true] {
            let mut editor = EditorWindow::new();
            editor.load_text("first needle\nsecond needle\n");
            editor.path = "/private/tmp/kortty.example/light/document.txt".into();
            editor.document = Some(Document {
                source: DocumentSource::Local(editor.path.clone().into()),
                original: editor.content.text().into(),
                local_read_only: read_only,
            });
            editor.status = Some(format!("Opened {}", editor.path));
            let _ = editor.update(Message::ShowFind);
            let _ = editor.update(Message::SetFind("needle".into()));
            let _ = editor.update(Message::SetReplacement("replacement".into()));
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let mut ui = UserInterface::build(
                editor.view(
                    Theme::Dark,
                    Appearance {
                        font: Font::MONOSPACE,
                        size: 14,
                        foreground: Rgb::from_hex(0xffffff),
                        background: Rgb::from_hex(0x000000),
                    },
                    caret::Preferences::default(),
                ),
                size,
                Cache::default(),
                &mut renderer,
            );
            let mut probe = Probe {
                editor_id: editor.editor_id.clone(),
                find_id: editor.find_id.clone(),
                document: None,
                find: None,
                replacement: None,
                labels: Vec::new(),
                scrollables: Vec::new(),
            };
            ui.operate(&renderer, &mut probe);
            let document = probe.document.expect("document remains present");
            assert!(
                document.height >= 64.0,
                "readable draft at {size:?}: {document:?}"
            );
            assert!(document.y + document.height <= size.height);
            let mut visible_controls = vec![probe.find.expect("query remains present")];
            if !read_only {
                visible_controls.push(probe.replacement.expect("replacement remains present"));
                assert!(probe.labels.iter().any(|(label, _)| label == "Replace All"));
            } else {
                assert!(probe.replacement.is_none());
                assert!(!probe.labels.iter().any(|(label, _)| label == "Replace All"));
            }
            assert!(probe.labels.iter().any(|(label, _)| label == "Close"));
            visible_controls.extend(probe.labels.iter().map(|(_, bounds)| *bounds));
            let viewport = if size.height < 420.0 {
                probe
                    .scrollables
                    .iter()
                    .find(|(id, _, _)| id.as_ref() == Some(&editor.find_controls_id))
                    .expect("compact controls have a scrollable viewport")
                    .1
            } else {
                Rectangle::with_size(size)
            };
            for bounds in visible_controls {
                assert!(bounds.width > 0.0 && bounds.height > 0.0);
                assert!(bounds.x >= viewport.x && bounds.y >= viewport.y);
                assert!(bounds.x + bounds.width <= viewport.x + viewport.width);
                assert!(
                    bounds.y + bounds.height <= viewport.y + viewport.height,
                    "Find control must fit at {size:?}: {bounds:?} / {viewport:?}"
                );
            }
        }
    }
}

#[test]
fn reopening_find_reveals_and_focuses_the_query_after_scrolling_to_tools() {
    use iced::futures::{StreamExt, executor::block_on};
    use iced_runtime::Action;

    struct Probe {
        controls: widget::Id,
        find: widget::Id,
        translation: Option<iced::Vector>,
        query_focused: bool,
    }
    impl Operation for Probe {
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
            visit(self);
        }
        fn scrollable(
            &mut self,
            id: Option<&widget::Id>,
            _: Rectangle,
            _: Rectangle,
            translation: iced::Vector,
            _: &mut dyn operation::Scrollable,
        ) {
            if id == Some(&self.controls) {
                self.translation = Some(translation);
            }
        }
        fn focusable(
            &mut self,
            id: Option<&widget::Id>,
            _: Rectangle,
            state: &mut dyn operation::Focusable,
        ) {
            if id == Some(&self.find) {
                self.query_focused = state.is_focused();
            }
        }
    }
    let mut editor = EditorWindow::new();
    editor.find_visible = true;
    let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
    fn view(editor: &EditorWindow) -> Element<'_, Message> {
        editor.view(
            Theme::Dark,
            Appearance {
                font: Font::MONOSPACE,
                size: 14,
                foreground: Rgb::from_hex(0xffffff),
                background: Rgb::from_hex(0x000000),
            },
            caret::Preferences::default(),
        )
    }
    let size = Size::new(600.0, 264.0);
    let mut ui = UserInterface::build(view(&editor), size, Cache::default(), &mut renderer);
    let mut scroll = operation::scrollable::snap_to(
        editor.find_controls_id.clone(),
        operation::scrollable::RelativeOffset::END.into(),
    );
    ui.operate(&renderer, &mut scroll);
    let mut probe = Probe {
        controls: editor.find_controls_id.clone(),
        find: editor.find_id.clone(),
        translation: None,
        query_focused: false,
    };
    ui.operate(&renderer, &mut probe);
    assert!(probe.translation.expect("compact controls scroll").y > 0.0);
    let cache = ui.into_cache();
    let task = editor.update(Message::ShowFind);
    let mut ui = UserInterface::build(view(&editor), size, cache, &mut renderer);
    let mut stream = iced_runtime::task::into_stream(task).unwrap();
    while let Some(action) = block_on(stream.next()) {
        let Action::Widget(mut operation) = action else {
            panic!("Find only reveals and focuses its controls")
        };
        ui.operate(&renderer, operation.as_mut());
    }
    ui.operate(&renderer, &mut probe);
    assert_eq!(probe.translation, Some(iced::Vector::ZERO));
    assert!(probe.query_focused);
}
