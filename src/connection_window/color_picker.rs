use std::sync::atomic::{AtomicU64, Ordering};

use iced::advanced::widget::operation::{focusable, scope};
use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Id, button, column, container, row, rule, scrollable, space, text, tooltip};
use iced::{Alignment, Color, Element, Length, Task, border};
use iced_runtime::accessibility::{AccessibleNode, NodeId, Role};
use iced_runtime::{Action, task};

use crate::connection_store::{ANSI_NAMES, TabColor};
use crate::terminal_theme::Rgb;
use crate::workspace::dialog_design::{self, accessibility, keyboard_table};
use crate::workspace::native_popup;

const COLUMNS: usize = 12;
const PRESETS: [u32; COLUMNS] = [
    0x00FFFF, 0x008080, 0x0000FF, 0x000080, 0xFF00FF, 0x800080, 0xFF0000, 0x800000, 0xFFFF00,
    0x808000, 0x008000, 0x00FF00,
];
// The JavaFX 21.0.12 ColorPicker grid used by korTTY v2.26.0, in display order.
const COLOR_GRID: [[u32; COLUMNS]; 10] = [
    [
        0xFFFFFF, 0xF2F2F2, 0xE6E6E6, 0xCCCCCC, 0xB3B3B3, 0x999999, 0x808080, 0x666666, 0x4D4D4D,
        0x333333, 0x1A1A1A, 0x000000,
    ],
    [
        0x003333, 0x001A80, 0x1A0068, 0x330033, 0x4D001A, 0x990000, 0x993300, 0x994D00, 0x996600,
        0x999900, 0x666600, 0x003300,
    ],
    [
        0x1A4D4D, 0x1A3399, 0x331A80, 0x4D1A4D, 0x661A33, 0xB31A1A, 0xB34D1A, 0xB3661A, 0xB3801A,
        0xB3B31A, 0x80801A, 0x1A4D1A,
    ],
    [
        0x336666, 0x334DB3, 0x4D3399, 0x663366, 0x80334D, 0xCC3333, 0xCC6633, 0xCC8033, 0xCC9933,
        0xCCCC33, 0x999933, 0x336633,
    ],
    [
        0x4D8080, 0x4D66CC, 0x664DB3, 0x804D80, 0x994D66, 0xE64D4D, 0xE6804D, 0xE6994D, 0xE6B34D,
        0xE6E64D, 0xB3B34D, 0x4D804D,
    ],
    [
        0x669999, 0x6680E6, 0x8066CC, 0x996699, 0xB36680, 0xFF6666, 0xFF9966, 0xFFB366, 0xFFCC66,
        0xFFFF4D, 0xCCCC66, 0x669966,
    ],
    [
        0x80B3B3, 0x8099FF, 0x9980E6, 0xB380B3, 0xCC8099, 0xFF8080, 0xFF9980, 0xFFCC80, 0xFFE666,
        0xFFFF66, 0xE6E680, 0x80B380,
    ],
    [
        0x99CCCC, 0x99B3FF, 0xB399FF, 0xCC99CC, 0xE699B3, 0xFF9999, 0xFFB380, 0xFFCC99, 0xFFE680,
        0xFFFF80, 0xE6E699, 0x99CC99,
    ],
    [
        0xB3E6E6, 0xB3CCFF, 0xCCB3FF, 0xE6B3E6, 0xE6B3CC, 0xFFB3B3, 0xFFB399, 0xFFE6B3, 0xFFE699,
        0xFFFF99, 0xE6E6B3, 0xB3E6B3,
    ],
    [
        0xCCFFFF, 0xCCE6FF, 0xE6CCFF, 0xFFCCFF, 0xFFCCE6, 0xFFCCCC, 0xFFCCB3, 0xFFE6CC, 0xFFFFB3,
        0xFFFFCC, 0xE6E6CC, 0xCCFFCC,
    ],
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Target {
    Foreground,
    Background,
    Tab,
    Watermark,
    EditorCursor,
    SnippetForeground,
    SnippetBackground,
    SnippetCursor,
    Terminal(TerminalColor),
    Theme(ThemeColor),
}

const TARGET_COUNT: usize = 8 + TerminalColor::COUNT + ThemeColor::ALL.len();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ThemeColor {
    Text,
    Background,
    Cursor,
    AgentBackground,
    AgentBorder,
    AgentText,
    AgentMutedText,
    AgentAccent,
    AgentError,
}

impl ThemeColor {
    pub(crate) const ALL: [Self; 9] = [
        Self::Text,
        Self::Background,
        Self::Cursor,
        Self::AgentBackground,
        Self::AgentBorder,
        Self::AgentText,
        Self::AgentMutedText,
        Self::AgentAccent,
        Self::AgentError,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Text => "Text Color",
            Self::Background => "Background",
            Self::Cursor => "Cursor",
            Self::AgentBackground => "Agent background",
            Self::AgentBorder => "Agent border",
            Self::AgentText => "Agent text",
            Self::AgentMutedText => "Agent muted text",
            Self::AgentAccent => "Agent accent",
            Self::AgentError => "Agent error/cancel",
        }
    }

    pub(crate) fn agent_index(self) -> Option<usize> {
        (self as usize).checked_sub(Self::AgentBackground as usize)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct AnsiSlot(u8);

impl AnsiSlot {
    const COUNT: usize = ANSI_NAMES.len();

    pub(crate) fn new(index: u8) -> Option<Self> {
        (usize::from(index) < Self::COUNT).then_some(Self(index))
    }

    pub(crate) fn index(self) -> u8 {
        self.0
    }

    pub(crate) fn label(self) -> &'static str {
        ANSI_NAMES[usize::from(self.0)]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TerminalColor {
    Foreground,
    Background,
    Cursor,
    Selection,
    Ansi(AnsiSlot),
}

impl TerminalColor {
    pub(crate) const COUNT: usize = 4 + AnsiSlot::COUNT;

    pub(crate) fn index(self) -> usize {
        match self {
            Self::Foreground => 0,
            Self::Background => 1,
            Self::Cursor => 2,
            Self::Selection => 3,
            Self::Ansi(slot) => 4 + usize::from(slot.index()),
        }
    }

    pub(crate) fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Foreground),
            1 => Some(Self::Background),
            2 => Some(Self::Cursor),
            3 => Some(Self::Selection),
            _ => AnsiSlot::new(u8::try_from(index - 4).ok()?).map(Self::Ansi),
        }
    }
}

impl Target {
    pub(super) fn index(self) -> usize {
        match self {
            Self::Foreground => 0,
            Self::Background => 1,
            Self::Tab => 2,
            Self::Watermark => 3,
            Self::EditorCursor => 4,
            Self::SnippetForeground => 5,
            Self::SnippetBackground => 6,
            Self::SnippetCursor => 7,
            Self::Terminal(channel) => 8 + channel.index(),
            Self::Theme(channel) => 8 + TerminalColor::COUNT + channel as usize,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Foreground => "Text color",
            Self::Background => "Background color",
            Self::Tab => "Tab color",
            Self::Watermark => "Watermark color",
            Self::EditorCursor | Self::SnippetCursor | Self::Terminal(TerminalColor::Cursor) => {
                "Cursor color"
            }
            Self::SnippetForeground | Self::Terminal(TerminalColor::Foreground) => {
                "Foreground color"
            }
            Self::SnippetBackground | Self::Terminal(TerminalColor::Background) => {
                "Background color"
            }
            Self::Terminal(TerminalColor::Selection) => "Selection color",
            Self::Terminal(TerminalColor::Ansi(slot)) => slot.label(),
            Self::Theme(channel) => channel.label(),
        }
    }

    fn trigger_node(self) -> u64 {
        325 + self.index() as u64
    }

    pub(crate) fn can_inherit(self) -> bool {
        matches!(
            self,
            Self::Foreground
                | Self::Background
                | Self::SnippetForeground
                | Self::SnippetBackground
                | Self::SnippetCursor
        ) || matches!(self, Self::Theme(channel) if channel.agent_index().is_some())
    }

    pub(super) fn allows_opacity(self) -> bool {
        matches!(self, Self::Foreground | Self::Background | Self::Tab)
    }

    fn scrolls(self) -> bool {
        matches!(
            self,
            Self::EditorCursor
                | Self::SnippetForeground
                | Self::SnippetBackground
                | Self::SnippetCursor
                | Self::Terminal(_)
                | Self::Theme(_)
        )
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Edit {
    Open(Target, Option<Rgb>),
    Close,
    Select(Option<Rgb>),
    Custom,
    Focus(bool),
}

struct Draft {
    target: Target,
    current: Option<Rgb>,
    node: NodeId,
}

impl Draft {
    fn new(target: Target, current: Option<Rgb>, saved_count: usize) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1 << 46);
        let count = 3 + PRESETS.len() + COLOR_GRID.len() * COLUMNS + saved_count;
        Self {
            target,
            current,
            node: NodeId(NEXT.fetch_add(count as u64, Ordering::Relaxed)),
        }
    }
}

pub(crate) struct Picker {
    open: Option<Draft>,
    triggers: [Id; TARGET_COUNT],
    panel: Id,
    scroll: Id,
    custom: Id,
    saved: [Vec<Rgb>; TARGET_COUNT],
}

impl Default for Picker {
    fn default() -> Self {
        Self {
            open: None,
            triggers: std::array::from_fn(|_| Id::unique()),
            panel: Id::unique(),
            scroll: Id::unique(),
            custom: Id::unique(),
            saved: std::array::from_fn(|index| {
                if index == Target::Tab.index() {
                    TabColor::PRESETS.map(|(color, _)| color.rgb()).into()
                } else {
                    Vec::new()
                }
            }),
        }
    }
}

impl Picker {
    pub(crate) fn close(&mut self) {
        self.open = None;
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub(crate) fn active_target(&self) -> Option<Target> {
        self.open.as_ref().map(|draft| draft.target)
    }

    pub(crate) fn update(&mut self, edit: Edit) -> Option<(Target, Option<Rgb>)> {
        match edit {
            Edit::Open(target, current) => {
                self.open = Some(Draft::new(
                    target,
                    current,
                    self.saved[target.index()].len(),
                ));
            }
            Edit::Close => self.close(),
            Edit::Select(color) => {
                let draft = self.open.take()?;
                if draft.target.can_inherit() || color.is_some() {
                    return Some((draft.target, color));
                }
            }
            Edit::Custom | Edit::Focus(_) => {}
        }
        None
    }

    pub(crate) fn begin_custom(&mut self) -> Option<(Target, Option<Rgb>)> {
        let draft = self.open.take()?;
        Some((draft.target, draft.current))
    }

    pub(crate) fn save_custom(&mut self, target: Target, color: Rgb) {
        let colors = &mut self.saved[target.index()];
        if !colors.contains(&color) {
            colors.push(color);
        }
    }

    pub(crate) fn focus_trigger<Message>(&self, target: Target) -> Task<Message> {
        task::effect(Action::widget(focusable::focus(
            self.triggers[target.index()].clone(),
        )))
    }

    pub(crate) fn focus<Message: 'static>(&self, edit: &Edit) -> Task<Message> {
        let operation = match edit {
            Edit::Open(target, _) => {
                let focus = task::effect(Action::widget(focusable::focus(self.custom.clone())));
                return self.reveal_palette_focus(*target, focus);
            }
            Edit::Focus(backward) => {
                let Some(draft) = self.open.as_ref() else {
                    return Task::none();
                };
                let advance = if *backward {
                    Action::widget(scope(self.panel.clone(), focusable::focus_previous()))
                } else {
                    Action::widget(scope(self.panel.clone(), focusable::focus_next()))
                };
                return self.reveal_palette_focus(draft.target, task::effect(advance));
            }
            Edit::Close | Edit::Select(_) => self.open.as_ref(),
            _ => None,
        };
        operation.map_or_else(Task::none, |draft| self.focus_trigger(draft.target))
    }

    fn reveal_palette_focus<Message: 'static>(
        &self,
        target: Target,
        focus: Task<Message>,
    ) -> Task<Message> {
        if target.scrolls() {
            focus.chain(dialog_design::scroll::reveal_focused(
                self.panel.clone(),
                self.scroll.clone(),
            ))
        } else {
            focus
        }
    }

    pub(crate) fn view(
        &self,
        target: Target,
        color: Option<Rgb>,
        enabled: bool,
    ) -> Element<'_, Edit> {
        self.view_with_inheritance(target, color, None, enabled)
    }

    pub(crate) fn view_with_inheritance(
        &self,
        target: Target,
        color: Option<Rgb>,
        inherited: Option<Rgb>,
        enabled: bool,
    ) -> Element<'_, Edit> {
        let swatch = color.or(inherited);
        let theme_color = matches!(target, Target::Theme(_));
        let displayed = if theme_color { swatch } else { color };
        let current = match displayed {
            None => "Inherit".to_owned(),
            Some(color) if theme_color && color == Rgb::from_hex(0xFFFFFF) => "White".to_owned(),
            Some(color) => color.to_string(),
        };
        let compact = matches!(target, Target::Terminal(TerminalColor::Ansi(_)));
        let palette = self
            .open
            .as_ref()
            .filter(|draft| enabled && target == draft.target);
        let press = enabled.then_some(if palette.is_some() {
            Edit::Close
        } else {
            Edit::Open(target, swatch)
        });
        let mut node = accessibility::named(Role::ComboBox, target.label());
        node.set_value(&current);
        node.set_expanded(palette.is_some());
        let value = text(current).size(13).width(Length::Fill);
        let value = if theme_color {
            value.font(dialog_design::ui_font(iced::font::Weight::Normal))
        } else {
            value
        };
        let trigger = accessibility::keyboard_press(
            button(
                row![
                    swatch.map(|color| swatch_with_state(color, enabled)),
                    (!compact).then_some(value),
                    text("▾").size(13),
                ]
                .spacing(if compact { 3 } else { 6 })
                .align_y(Alignment::Center),
            )
            .padding(if compact { [5, 4] } else { [5, 8] })
            .width(if compact {
                40
            } else if theme_color {
                142
            } else if target.scrolls() {
                150
            } else {
                122
            })
            .style(move |theme, status| {
                if theme_color {
                    dialog_design::form_button(theme, status)
                } else {
                    dialog_design::secondary_button(theme, status)
                }
            })
            .on_press_maybe(press.clone())
            .into(),
            target.trigger_node(),
            node,
            self.triggers[target.index()].clone(),
            press,
            true,
        );
        let trigger = if compact && palette.is_none() {
            tooltip(
                trigger,
                text(target.label()).size(12),
                tooltip::Position::Bottom,
            )
            .into()
        } else {
            trigger
        };
        let contents = palette.map(|draft| self.palette(draft, color));
        native_popup::popover_with_keyboard(trigger, contents, Edit::Close, |key, modifiers| {
            (*key == Key::Named(Named::Tab) && (modifiers - Modifiers::SHIFT).is_empty())
                .then_some(Edit::Focus(modifiers.shift()))
        })
    }

    fn palette(&self, draft: &Draft, current: Option<Rgb>) -> Element<'_, Edit> {
        let mut next_node = draft.node.0 + 3;
        let mut swatch = |color| {
            let child = choice(color, current == Some(color), next_node, draft.node);
            next_node += 1;
            child
        };
        let presets = row(PRESETS.map(Rgb::from_hex).map(&mut swatch)).spacing(2);
        let colors =
            COLOR_GRID.map(|colors| row(colors.map(Rgb::from_hex).map(&mut swatch)).spacing(2));
        let saved = &self.saved[draft.target.index()];
        let saved = (!saved.is_empty()).then(|| {
            column![
                text("Custom colors").size(12),
                scrollable(
                    column(saved.chunks(COLUMNS).map(|colors| {
                        row(colors.iter().copied().map(&mut swatch))
                            .spacing(2)
                            .into()
                    }))
                    .spacing(2)
                )
                .height(if saved.len() <= COLUMNS { 21 } else { 42 }),
            ]
            .spacing(4)
        });
        let panel = column![
            text("Standard colors").size(12),
            presets,
            rule::horizontal(1),
            column(colors.map(Element::from)).spacing(2),
            saved,
            rule::horizontal(1),
            row![
                action(
                    "Custom Color…",
                    Edit::Custom,
                    draft.node.0 + 1,
                    self.custom.clone(),
                    draft.node
                ),
                draft.target.can_inherit().then(|| action(
                    "Inherit",
                    Edit::Select(None),
                    draft.node.0 + 2,
                    choice_focus(draft.node.0 + 2),
                    draft.node
                )),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(6);
        let (panel, width) = if draft.target.scrolls() {
            (scrollable(panel).id(self.scroll.clone()).into(), 278)
        } else {
            (Element::from(panel), 268)
        };
        let content = container(panel)
            .id(self.panel.clone())
            .width(width)
            .padding(8)
            .style(|theme| {
                dialog_design::sidebar(theme)
                    .border(border::rounded(4).width(1).color(theme.palette().primary))
            })
            .into();
        AccessibleNode::new(
            draft.node,
            accessibility::named(Role::Group, &format!("{} palette", draft.target.label())),
            None,
        )
        .with_parent(NodeId(draft.target.trigger_node()))
        .wrap(content, |_| None)
    }
}

fn choice_focus(id: u64) -> Id {
    Id::from(format!("color-choice-{id}"))
}

fn action(
    label: &'static str,
    edit: Edit,
    id: u64,
    focus: Id,
    parent: NodeId,
) -> Element<'static, Edit> {
    accessible_choice(
        dialog_design::secondary_action(label)
            .on_press(edit.clone())
            .into(),
        accessibility::named(Role::Button, label),
        edit,
        id,
        focus,
        parent,
    )
}

fn choice(color: Rgb, selected: bool, id: u64, parent: NodeId) -> Element<'static, Edit> {
    let edit = Edit::Select(Some(color));
    let button = button(swatch(color))
        .padding(2)
        .style(move |theme, status| {
            let mut style = button::text(theme, status);
            if selected || status == button::Status::Hovered {
                style.border = border::rounded(2).width(1).color(theme.palette().primary);
            }
            style
        })
        .on_press(edit.clone());
    accessible_choice(
        tooltip(button, text(color.to_string()), tooltip::Position::Top).into(),
        accessibility::checked(Role::RadioButton, &color.to_string(), selected),
        edit,
        id,
        choice_focus(id),
        parent,
    )
}

fn accessible_choice(
    content: Element<'static, Edit>,
    node: iced_runtime::accessibility::Node,
    edit: Edit,
    id: u64,
    focus: Id,
    parent: NodeId,
) -> Element<'static, Edit> {
    let content =
        keyboard_table::action_with_id(content, Some(edit.clone()), true, Some(focus.clone()));
    accessibility::press_in(content, id, node, Some(focus), Some(edit), Some(parent))
}

fn swatch<'a>(color: Rgb) -> container::Container<'a, Edit> {
    swatch_with_state(color, true)
}

fn swatch_with_state<'a>(color: Rgb, enabled: bool) -> container::Container<'a, Edit> {
    container(space::horizontal())
        .width(15)
        .height(15)
        .style(move |_| {
            container::Style::default()
                .background(color.color().scale_alpha(if enabled { 1.0 } else { 0.4 }))
                .border(
                    border::rounded(1)
                        .width(1)
                        .color(Color::from_rgb8(100, 100, 100)),
                )
        })
}

#[cfg(test)]
mod tests {
    use iced::{Font, Renderer, Size};
    use iced_runtime::accessibility::{
        Action as NativeAction, ActionRequest, Dispatch, Snapshot, TreeId,
    };
    use iced_runtime::{UserInterface, user_interface::Cache};

    use crate::settings_search::test_input;

    use super::*;

    #[test]
    fn native_palette_owns_its_choices_and_rejects_actions_from_previous_openings() {
        let mut picker = Picker::default();
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        let current = Rgb::from_hex(0x123456);
        let target = Target::Tab;
        let trigger = NodeId(target.trigger_node());
        let size = Size::new(500.0, 500.0);
        let tree = |ui: &mut UserInterface<'_, Edit, iced::Theme, Renderer>,
                    renderer: &Renderer| {
            let mut snapshot = Snapshot::default();
            ui.operate(renderer, &mut snapshot);
            snapshot.finish("Tab color", 1.0).nodes
        };
        let action = |ui: &mut UserInterface<'_, Edit, iced::Theme, Renderer>,
                      renderer: &mut Renderer,
                      target_node,
                      action| {
            let mut dispatch = Dispatch::new(ActionRequest {
                target_node,
                action,
                data: None,
                target_tree: TreeId::ROOT,
            });
            ui.operate(renderer, &mut dispatch);
            let matched = dispatch.finish().0;
            let mut messages = Vec::new();
            ui.update(
                &[iced::Event::Window(iced::window::Event::RedrawRequested(
                    std::time::Instant::now(),
                ))],
                iced::mouse::Cursor::Unavailable,
                renderer,
                &mut iced::advanced::clipboard::Null,
                &mut messages,
            );
            (matched, messages)
        };

        let mut ui = UserInterface::build(
            picker.view(target, Some(current), false),
            size,
            Cache::default(),
            &mut renderer,
        );
        assert!(!action(&mut ui, &mut renderer, trigger, NativeAction::Expand).0);
        let cache = ui.into_cache();
        let mut ui = UserInterface::build(
            picker.view(target, Some(current), true),
            size,
            cache,
            &mut renderer,
        );
        let (matched, messages) = action(&mut ui, &mut renderer, trigger, NativeAction::Expand);
        assert!(
            matched
                && matches!(messages.as_slice(), [Edit::Open(Target::Tab, Some(color))] if *color == current)
        );
        let cache = ui.into_cache();
        picker.update(messages.into_iter().next().unwrap());

        let mut ui = UserInterface::build(
            picker.view(target, Some(current), true),
            size,
            cache,
            &mut renderer,
        );
        let nodes = tree(&mut ui, &renderer);
        let group = nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Tab color palette"))
            .unwrap();
        let cyan = nodes
            .iter()
            .find(|(_, node)| node.label() == Some("#00FFFF"))
            .unwrap()
            .0;
        assert!(group.1.children().contains(&cyan));
        assert!(
            nodes
                .iter()
                .all(|(_, node)| node.label() != Some("Inherit"))
        );
        let (matched, messages) = action(&mut ui, &mut renderer, cyan, NativeAction::Click);
        assert!(
            matched
                && matches!(messages.as_slice(), [Edit::Select(Some(color))] if *color == Rgb::from_hex(0x00FFFF))
        );
        let cache = ui.into_cache();
        let selected = picker
            .update(messages.into_iter().next().unwrap())
            .unwrap()
            .1;
        picker.update(Edit::Open(target, selected));

        let mut ui = UserInterface::build(
            picker.view(target, selected, true),
            size,
            cache,
            &mut renderer,
        );
        assert!(!action(&mut ui, &mut renderer, cyan, NativeAction::Click).0);
        assert!(tree(&mut ui, &renderer).iter().any(|(id, node)| *id != cyan
            && node.label() == Some("#00FFFF")
            && node.toggled() == Some(iced_runtime::accessibility::Toggled::True)));
        let (matched, messages) = action(&mut ui, &mut renderer, trigger, NativeAction::Collapse);
        assert!(matched && matches!(messages.as_slice(), [Edit::Close]));
    }

    #[test]
    fn popup_routes_tab_and_enter_and_consumes_escape() {
        let color = Rgb::from_hex(0x123456);
        let open = Edit::Open(Target::Foreground, Some(color));
        let mut picker = Picker::default();
        assert!(picker.update(open.clone()).is_none());
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        let mut interface = UserInterface::build(
            picker.view(Target::Foreground, Some(color), true),
            Size::new(500.0, 500.0),
            Cache::default(),
            &mut renderer,
        );
        test_input::apply(&mut interface, &renderer, picker.focus(&open));
        let mut key =
            |named| test_input::press(&mut interface, &mut renderer, Key::Named(named), None);
        assert!(matches!(key(Named::Enter).as_slice(), [Edit::Custom]));
        assert!(matches!(key(Named::Tab).as_slice(), [Edit::Focus(false)]));
        test_input::apply(&mut interface, &renderer, picker.focus(&Edit::Focus(false)));
        assert!(matches!(
            test_input::press(
                &mut interface,
                &mut renderer,
                Key::Named(Named::Space),
                None
            )
            .as_slice(),
            [Edit::Select(None)]
        ));
        assert!(matches!(
            test_input::press(
                &mut interface,
                &mut renderer,
                Key::Named(Named::Escape),
                None
            )
            .as_slice(),
            [Edit::Close]
        ));
    }
}
