//! Native Markdown for prose between specialized chat blocks.

use iced::widget::{rich_text, text};
use iced::{Element, Font, font};
use pulldown_cmark::{CowStr, Event, Options, Parser, Tag, TagEnd};

use super::Message;

#[derive(Clone, Copy, Default, PartialEq)]
struct Style {
    heading: u8,
    bold: bool,
    italic: bool,
    code: bool,
    strike: bool,
}

impl Style {
    fn span(self, value: String, size: f32) -> text::Span<'static> {
        text::Span {
            strikethrough: self.strike,
            ..text::Span::new(value)
                .font(Font {
                    weight: if self.bold {
                        font::Weight::Bold
                    } else {
                        font::Weight::Normal
                    },
                    style: if self.italic {
                        font::Style::Italic
                    } else {
                        font::Style::Normal
                    },
                    ..if self.code {
                        Font::MONOSPACE
                    } else {
                        Font::DEFAULT
                    }
                })
                .size(if self.heading == 0 {
                    size
                } else {
                    size * (1.0 + f32::from(7 - self.heading) * 0.12)
                })
        }
    }
}

pub(super) fn view(source: &str, size: f32) -> Element<'_, Message> {
    let spans: Vec<_> = format(source)
        .into_iter()
        .map(|(value, style)| style.span(value, size))
        .collect();
    rich_text(spans)
        .size(size)
        .wrapping(text::Wrapping::WordOrGlyph)
        .into()
}

#[derive(Default)]
struct Prose {
    fragments: Vec<(String, Style)>,
    pending_break: usize,
    trailing_breaks: usize,
}

impl Prose {
    fn separate(&mut self, lines: usize) {
        self.pending_break = self.pending_break.max(lines);
    }

    fn push(&mut self, value: &str, style: Style) {
        if value.is_empty() {
            return;
        }
        let breaks = std::mem::take(&mut self.pending_break);
        if !self.fragments.is_empty() {
            let missing = breaks.saturating_sub(self.trailing_breaks);
            if missing > 0 {
                self.append(&"\n".repeat(missing), Style::default());
            }
        }
        self.append(value, style);
    }

    fn append(&mut self, value: &str, style: Style) {
        let trailing = value.len() - value.trim_end_matches('\n').len();
        self.trailing_breaks = if trailing == value.len() {
            self.trailing_breaks + trailing
        } else {
            trailing
        };
        if let Some((text, _)) = self.fragments.last_mut().filter(|(_, s)| *s == style) {
            text.push_str(value);
        } else {
            self.fragments.push((value.to_owned(), style));
        }
    }
}

fn format(source: &str) -> Vec<(String, Style)> {
    let mut prose = Prose::default();
    let mut style = Style::default();
    let mut scopes = Vec::new();
    let mut lists = Vec::<Option<u64>>::new();
    let mut link = None::<CowStr<'_>>;
    for event in Parser::new_ext(source, Options::ENABLE_STRIKETHROUGH) {
        match event {
            Event::Start(tag) => {
                scopes.push(style);
                match tag {
                    Tag::Heading { level, .. } => {
                        prose.separate(2);
                        style = Style {
                            heading: level as u8,
                            bold: true,
                            ..Style::default()
                        };
                    }
                    Tag::CodeBlock(_) => {
                        prose.separate(2);
                        style.code = true;
                    }
                    Tag::Strong => style.bold = true,
                    Tag::Emphasis => style.italic = true,
                    Tag::Strikethrough => style.strike = true,
                    Tag::BlockQuote(_) => {
                        prose.separate(2);
                        prose.push(
                            "▎ ",
                            Style {
                                bold: true,
                                ..style
                            },
                        );
                        style.italic = true;
                    }
                    Tag::List(number) => {
                        prose.separate(if lists.is_empty() { 2 } else { 1 });
                        lists.push(number);
                    }
                    Tag::Item => {
                        let indent = "    ".repeat(lists.len().saturating_sub(1).min(12));
                        prose.push(&indent, style);
                        if let Some(Some(number)) = lists.last_mut() {
                            prose.push(&format!("{number}. "), style);
                            *number = number.saturating_add(1);
                        } else {
                            prose.push("• ", style);
                        }
                    }
                    Tag::Link { dest_url, .. } => link = Some(dest_url),
                    _ => {}
                }
            }
            Event::End(tag) => {
                match tag {
                    TagEnd::List(_) => {
                        lists.pop();
                        prose.separate(if lists.is_empty() { 2 } else { 1 });
                    }
                    TagEnd::Item => prose.separate(1),
                    TagEnd::Paragraph => prose.separate(if lists.is_empty() { 2 } else { 1 }),
                    TagEnd::Heading(_)
                    | TagEnd::CodeBlock
                    | TagEnd::BlockQuote(_)
                    | TagEnd::HtmlBlock => {
                        prose.separate(2);
                    }
                    TagEnd::Link => {
                        if let Some(destination) = link.take() {
                            prose.push(&format!(" ({destination})"), style);
                        }
                    }
                    _ => {}
                }
                style = scopes.pop().unwrap_or_default();
            }
            Event::Code(code) => prose.push(
                &code,
                Style {
                    code: true,
                    ..style
                },
            ),
            Event::Text(value) | Event::Html(value) | Event::InlineHtml(value) => {
                prose.push(&value, style);
            }
            Event::SoftBreak => prose.push(" ", style),
            Event::HardBreak => prose.push("\n", style),
            Event::Rule => {
                prose.separate(2);
                prose.push("────────────────────", style);
                prose.separate(2);
            }
            _ => {}
        }
    }
    prose.fragments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tagged_chat_commonmark_preserves_nested_styles_and_literal_code() {
        let formatted = format("## Plan\n\n**bold ~~old *word*~~** and `~~code~~`\nnext");
        assert!(
            formatted
                .iter()
                .any(|(s, style)| s == "Plan" && style.heading == 2 && style.bold)
        );
        assert!(
            formatted
                .iter()
                .any(|(s, style)| s == "word" && style.bold && style.strike && style.italic)
        );
        assert!(
            formatted
                .iter()
                .any(|(s, style)| s == "~~code~~" && style.code && !style.strike)
        );
        assert_eq!(
            formatted.into_iter().map(|(s, _)| s).collect::<String>(),
            "Plan\n\nbold old word and ~~code~~ next"
        );
    }

    #[test]
    fn chat_markdown_keeps_links_and_html_inert_and_preserves_list_structure() {
        let formatted = format(
            "3. [check](https://example.invalid/path)\n   - ![a diagram](https://example.invalid/image.png)\n4. next\n\n> `a`  \n> b\n\n<details>literal</details>",
        );
        let shown = formatted
            .iter()
            .map(|(s, _)| s.as_str())
            .collect::<String>();
        assert!(
            shown.contains("3. check (https://example.invalid/path)\n    • a diagram\n4. next")
        );
        assert!(shown.contains("▎ a\nb"));
        assert!(shown.contains("<details>literal</details>"));
        assert!(!shown.contains("image.png"));
        assert!(
            formatted
                .into_iter()
                .all(|(value, style)| style.span(value, 16.0).link.is_none())
        );
    }
}
