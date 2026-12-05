//! Finding and dependency cards keep their heading and details together where the page permits.
use std::io;

use super::{Font, HEADING, Item, Layout, PROSE, ReportBody, Style, WIDTH};
use crate::session_journal::export::pdf::{MUTED, PageBlock};

const INNER: f32 = WIDTH - 31.0;
const LABEL: Style = Style::new(Font::Bold, 8.8, MUTED);
const DETAIL: Style = Style::new(Font::Regular, 10.0, PROSE);
const TITLE: Style = Style::new(Font::Bold, 11.5, HEADING);
const CODE: Style = Style::new(Font::Mono, 8.4, HEADING);
const REC: [u8; 3] = [0xef, 0xf6, 0xff];

pub(super) fn findings(pdf: &mut Layout<'_>, item: &Item, depth: usize) -> io::Result<()> {
    let excerpts = super::super::excerpt_lines(item);
    for ((key, label), accent) in super::super::SECTIONS.into_iter().zip([
        [0xe5, 0x48, 0x4d],
        [0xd9, 0x77, 0x06],
        [0x8b, 0x5c, 0xf6],
    ]) {
        let findings = item
            .record
            .analysis
            .improvements
            .iter()
            .filter(|f| super::super::section(&f.category) == key);
        let count = findings.clone().count();
        if count == 0 {
            continue;
        }
        let heading = format!("{label} ({count})");
        for (index, f) in findings.enumerate() {
            let severity = super::super::severity(&f.severity);
            let (_, badge, color) = super::cover::SEVERITIES
                .iter()
                .find(|s| s.0 == severity)
                .unwrap_or(&super::cover::SEVERITIES[4]);
            let mut card = Card::new(accent, &f.id, badge, *color, item, &f.title);
            if !f.category.eq_ignore_ascii_case(key) {
                card.tags.push((
                    format!("Category: {}", f.category),
                    [0xee, 0xf2, 0xf7],
                    Style::new(Font::Regular, 7.4, [0x33, 0x41, 0x55]),
                ));
            }
            card.line = f.line.map(|line| format!("Line {line}"));
            card.text(pdf, TITLE, 15.5, &f.title, None);
            if let Some(file) = &f.file {
                card.text(pdf, LABEL, 12.5, file, None);
            }
            card.space(3.0, None);
            card.text(pdf, DETAIL, 14.2, &f.detail, None);
            card.callout(pdf, "Recommendation", &f.recommendation);
            if let Some(line) = f
                .line
                .filter(|n| f.file.is_none() && excerpts.get(n).is_some_and(Option::is_some))
            {
                card.space(6.0, None);
                card.text(
                    pdf,
                    Style::new(Font::Regular, 8.2, MUTED),
                    12.0,
                    &format!("Code at line {line}"),
                    None,
                );
                card.space(4.0, Some([0xf8, 0xfa, 0xfc]));
                let last = excerpts
                    .range(line.saturating_sub(3).max(1)..=line.saturating_add(3))
                    .next_back()
                    .map_or(line, |(n, _)| *n);
                for (n, text) in
                    excerpts.range(line.saturating_sub(3).max(1)..=line.saturating_add(3))
                {
                    if let Some(text) = text {
                        let fill = if *n == line {
                            [0xfe, 0xf3, 0xc7]
                        } else {
                            [0xf8, 0xfa, 0xfc]
                        };
                        card.rows.push(Row {
                            text: text.replace('\t', "    "),
                            style: CODE,
                            fill: Some(fill),
                            height: 11.6,
                            mark: RowMark::Code { number: *n, last },
                        });
                    }
                }
                card.space(5.0, Some([0xf8, 0xfa, 0xfc]));
            }
            card.change(pdf, item, &f.id);
            card.draw(pdf, (index == 0).then_some((depth, heading.as_str())))?;
        }
    }
    Ok(())
}

pub(super) fn dependencies(pdf: &mut Layout<'_>, item: &Item, depth: usize) -> io::Result<()> {
    let deps = &item.record.analysis.dependencies;
    if deps.is_empty() {
        return Ok(());
    }
    let heading = format!("Dependencies ({})", deps.len());
    for (index, dep) in deps.iter().enumerate() {
        let mut card = Card::new(
            [0x0d, 0x94, 0x88],
            &dep.id,
            &dep.kind,
            [0x64, 0x74, 0x8b],
            item,
            &dep.name,
        );
        card.text(pdf, TITLE, 15.5, &dep.name, None);
        if !dep.purpose.trim().is_empty() {
            card.space(3.0, None);
            card.text(pdf, LABEL, 12.5, "Purpose", None);
            card.text(pdf, DETAIL, 14.2, &dep.purpose, None);
        }
        card.callout(pdf, "Suggestion", &dep.suggestion);
        card.change(pdf, item, &dep.id);
        card.draw(pdf, (index == 0).then_some((depth, heading.as_str())))?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum RowMark {
    Plain,
    Bullet { first: bool },
    Code { number: usize, last: usize },
}

struct Row {
    mark: RowMark,
    text: String,
    style: Style,
    fill: Option<[u8; 3]>,
    height: f32,
}

struct Card<'a> {
    bookmark: String,
    accent: [u8; 3],
    title: &'a str,
    tags: Vec<(String, [u8; 3], Style)>,
    line: Option<String>,
    rows: Vec<Row>,
}

impl<'a> Card<'a> {
    fn new(
        accent: [u8; 3],
        id: &str,
        badge: &str,
        color: [u8; 3],
        item: &Item,
        title: &'a str,
    ) -> Self {
        let mut tags = Vec::new();
        if !badge.is_empty() {
            tags.push((
                badge.to_uppercase(),
                color,
                Style::new(Font::Bold, 7.4, [255; 3]),
            ));
        }
        tags.push((
            id.into(),
            [0xee, 0xf2, 0xf7],
            Style::new(Font::Mono, 7.8, [0x33, 0x41, 0x55]),
        ));
        if let Some(run) = item.post_run() {
            let (label, color) = super::post::status(run, id);
            tags.push((
                label.into(),
                super::post::tint(color, 0.86),
                Style::new(Font::Bold, 7.6, color),
            ));
        } else if item.selected(id) {
            tags.push((
                "Selected for applying".into(),
                [0xdb, 0xea, 0xfe],
                Style::new(Font::Bold, 7.4, [0x1d, 0x4e, 0xd8]),
            ));
        }
        Self {
            bookmark: format!("{id}  {title}"),
            accent,
            title,
            tags,
            line: None,
            rows: Vec::new(),
        }
    }

    fn text(
        &mut self,
        pdf: &Layout<'_>,
        style: Style,
        height: f32,
        text: &str,
        fill: Option<[u8; 3]>,
    ) {
        if text.is_empty() {
            return;
        }
        let width = if fill.is_some() { INNER - 20.0 } else { INNER };
        let lines = if style.font == Font::Mono {
            pdf.wrap_code(width, style, text)
        } else {
            pdf.wrap_text(width, style, text)
        };
        self.rows.extend(lines.into_iter().map(|text| Row {
            mark: RowMark::Plain,
            text,
            style,
            fill,
            height,
        }));
    }

    fn space(&mut self, height: f32, fill: Option<[u8; 3]>) {
        self.rows.push(Row {
            mark: RowMark::Plain,
            text: String::new(),
            style: DETAIL,
            fill,
            height,
        });
    }

    fn callout(&mut self, pdf: &Layout<'_>, label: &str, value: &str) {
        if !value.trim().is_empty() {
            self.space(4.0, None);
            self.space(6.0, Some(REC));
            self.text(
                pdf,
                Style::new(Font::Bold, 8.8, [0x1d, 0x4e, 0xd8]),
                13.0,
                label,
                Some(REC),
            );
            self.text(
                pdf,
                Style::new(Font::Regular, 9.6, HEADING),
                13.6,
                value,
                Some(REC),
            );
            self.space(6.0, Some(REC));
        }
    }

    fn change(&mut self, pdf: &Layout<'_>, item: &Item, id: &str) {
        let Some(run) = item.post_run() else { return };
        let mut reasons = run.reasons.iter().filter(|r| r.id == id).peekable();
        if reasons.peek().is_none() {
            return;
        }
        self.space(6.0, None);
        self.text(
            pdf,
            Style::new(Font::Bold, 9.2, HEADING),
            13.0,
            "Why it changed",
            None,
        );
        let style = Style::new(Font::Regular, 9.2, PROSE);
        for reason in reasons {
            for (index, text) in pdf
                .wrap_text(INNER - 12.0, style, &reason.reason)
                .into_iter()
                .enumerate()
            {
                self.rows.push(Row {
                    mark: RowMark::Bullet { first: index == 0 },
                    text,
                    style,
                    fill: None,
                    height: 12.8,
                });
            }
            if let Some(anchor) = reason
                .anchor
                .as_deref()
                .and_then(|a| a.lines().next())
                .filter(|s| !s.is_empty())
            {
                self.rows.push(Row {
                    mark: RowMark::Bullet { first: false },
                    text: anchor.into(),
                    style: Style::new(Font::Mono, 7.8, MUTED),
                    fill: None,
                    height: 12.0,
                });
            }
        }
    }

    fn heading(&self, block: &mut PageBlock<'_>) -> io::Result<()> {
        let mut x = 17.0;
        let mut right = WIDTH - 14.0;
        if let Some(line) = &self.line {
            let style = Style::new(Font::Mono, 8.4, MUTED);
            let width = block.text_width(style, line);
            block.label([right - width, 24.0], width + 1.0, style, line)?;
            right -= width + 10.0;
        }
        for (text, fill, style) in &self.tags {
            if right - x < 20.0 {
                break;
            }
            x += super::cover::pill(block, x, 24.0, right - x, *style, text, *fill)? + 5.0;
        }
        Ok(())
    }

    fn draw(&self, pdf: &mut Layout<'_>, heading: Option<(usize, &str)>) -> io::Result<()> {
        let full = 41.0 + self.rows.iter().map(|r| r.height).sum::<f32>();
        // Short cards move intact. Taller ones break only between measured text rows.
        if let Some((depth, title)) = heading {
            // Reserve the first card before registering the heading's contents destination.
            pdf.ensure_space((full + 46.0).min(707.0))?;
            pdf.heading(depth, title)?;
        } else {
            pdf.ensure_space(full.min(707.0))?;
        }
        pdf.card_bookmark(&self.bookmark)?;
        let mut offset = 0;
        loop {
            let mut height = if offset == 0 { 41.0 } else { 36.0 };
            let mut count = 0;
            for row in &self.rows[offset..] {
                if height + row.height > pdf.available() {
                    break;
                }
                height += row.height;
                count += 1;
            }
            let mut block = pdf.vector_block(height)?;
            let bounds = [0.0, 0.0, WIDTH, height];
            block.card(bounds, 7.0, [0xfc, 0xfc, 0xfd], [0xe5, 0xe7, 0xeb], 0.8)?;
            block.clipped_card(bounds, 7.0, |block| {
                block.rect([0.0, 0.0, 4.0, height], self.accent)
            })?;
            if offset == 0 {
                self.heading(&mut block)?;
            } else {
                block.label(
                    [17.0, 17.0],
                    INNER,
                    Style::new(Font::Regular, 8.4, MUTED),
                    &format!("{} (continued)", self.title),
                )?;
            }
            let mut y = if offset == 0 { 31.0 } else { 26.0 };
            for row in &self.rows[offset..offset + count] {
                let mut x = 17.0;
                let mut width = INNER;
                if let Some(fill) = row.fill {
                    block.rect([x, y, width, row.height], fill)?;
                    if fill == REC {
                        block.rect([x, y, 3.0, row.height], [0x3b, 0x82, 0xf6])?;
                    }
                    x += 12.0;
                    width -= 20.0;
                }
                if let RowMark::Code { number, last } = row.mark {
                    let style = Style::new(
                        Font::Mono,
                        7.6,
                        if row.fill == Some([0xfe, 0xf3, 0xc7]) {
                            [0x92, 0x40, 0x0e]
                        } else {
                            [0x94, 0xa3, 0xb8]
                        },
                    );
                    let gutter = block.text_width(style, &last.to_string()) + 14.0;
                    let number = number.to_string();
                    let nw = block.text_width(style, &number);
                    block.label(
                        [17.0 + gutter - 4.0 - nw, y + 8.6],
                        nw + 0.1,
                        style,
                        &number,
                    )?;
                    block.label(
                        [17.0 + gutter + 6.0, y + 8.6],
                        INNER - gutter - 12.0,
                        row.style,
                        &row.text,
                    )?;
                } else if let RowMark::Bullet { first } = row.mark {
                    if first {
                        block.card([x + 1.0, y + 5.0, 3.4, 3.4], 1.7, PROSE, PROSE, 0.0)?;
                    }
                    block.label(
                        [
                            x + 12.0,
                            y + if row.style.font == Font::Mono {
                                9.0
                            } else {
                                9.6
                            },
                        ],
                        width - 12.0,
                        row.style,
                        &row.text,
                    )?;
                } else {
                    block.label([x, y + row.height * 0.72], width, row.style, &row.text)?;
                }
                y += row.height;
            }
            offset += count;
            if offset == self.rows.len() {
                break;
            }
            pdf.new_page()?;
        }
        pdf.advance(10.0);
        Ok(())
    }
}
