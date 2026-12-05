//! The Java AI chat report and compact layouts, shared with Swarm exports.
use std::io;

use jiff::{Timestamp, tz::TimeZone};

use crate::session_journal::export::pdf::{
    Font, HEADING, Layout, MUTED, Metadata, Orientation, PageStyle, REPORT_RULE, Style, WIDTH,
};
use crate::session_journal::export_branding::PdfBranding;

use super::{code_blocks, tables};

const BLUE: [u8; 3] = [0, 0x66, 0xcc];
const LIGHT: [u8; 3] = [0xd9, 0xea, 0xff];

#[derive(Clone, Copy)]
pub(crate) struct Message<'a> {
    pub label: &'a str,
    pub user: bool,
    pub text: &'a str,
    pub context: Option<&'a str>,
    pub reasoning: Option<&'a str>,
}

pub(crate) fn render(
    title: &str,
    profile: &str,
    messages: &[Message<'_>],
    compact: bool,
    branding: &PdfBranding,
    created: Timestamp,
) -> io::Result<Vec<u8>> {
    let date = created
        .to_zoned(TimeZone::system())
        .strftime("%d.%m.%Y %H:%M")
        .to_string();
    let mut meta = format!("Exported: {date}");
    if !profile.is_empty() {
        meta.push_str(&format!(" | Profile: {profile}"));
    }
    meta.push_str(&format!(" | Messages: {}", messages.len()));
    let style = if compact {
        PageStyle::CompactChat
    } else {
        PageStyle::Report
    };
    let mut pdf = Layout::styled(&|| false, Orientation::Portrait, style)?;
    pdf.continuation_header(title, &date);
    let muted = if compact { [0x60, 0x72, 0x89] } else { MUTED };
    let rule = if compact {
        [0xd0, 0xd7, 0xde]
    } else {
        REPORT_RULE
    };
    let mut opening = pdf.vector_block(if compact { 62.0 } else { 176.0 })?;
    let (meta_y, credit_y, rule_y) = if compact {
        opening.label(
            [0.0, 0.0],
            WIDTH,
            Style::new(Font::Bold, 21.0, HEADING),
            title,
        )?;
        (22.0, 38.0, 48.0)
    } else {
        opening.rect([0.0, 0.0, WIDTH, 112.0], BLUE)?;
        opening.label(
            [18.0, 24.0],
            WIDTH - 36.0,
            Style::new(Font::Bold, 10.5, LIGHT),
            "AI Chat Export",
        )?;
        opening.label(
            [18.0, 56.0],
            WIDTH - 36.0,
            Style::new(Font::Bold, 24.0, [255; 3]),
            title,
        )?;
        (134.0, 152.0, 162.0)
    };
    opening.label(
        [0.0, meta_y],
        WIDTH,
        Style::new(Font::Regular, if compact { 10.2 } else { 10.0 }, muted),
        &meta,
    )?;
    let credit = if compact {
        Style::new(Font::Regular, 9.4, muted)
    } else {
        Style::new(Font::Bold, 10.2, HEADING)
    };
    opening.label(
        [0.0, credit_y],
        WIDTH,
        credit,
        "Created with KorTTY by Daniel Mengel",
    )?;
    opening.rect([0.0, rule_y, WIDTH, 0.75], rule)?;
    for (index, message) in messages.iter().enumerate() {
        pdf.ensure_space(28.0)?;
        pdf.bookmark(&format!("{}. {}", index + 1, message.label))?;
        let accent = if message.user {
            BLUE
        } else {
            [0x4b, 0x55, 0x63]
        };
        let mut header = pdf.vector_block(if compact { 22.0 } else { 24.0 })?;
        let label = Style::new(
            Font::Bold,
            if compact { 12.2 } else { 11.5 },
            if compact { accent } else { [255; 3] },
        );
        let width = header.text_width(label, message.label).min(WIDTH - 18.0);
        if compact {
            header.label([0.0, 0.0], WIDTH, label, message.label)?;
            header.rect([width + 10.0, -3.0, WIDTH - width - 10.0, 0.7], rule)?;
        } else {
            header.rect([0.0, 0.0, width + 18.0, 18.0], accent)?;
            header.label([9.0, 13.0], WIDTH - 18.0, label, message.label)?;
        }
        let mut body = Body {
            pdf: &mut pdf,
            compact,
            user: message.user,
        };
        if let Some(context) = message.context {
            body.panel(context, Some("Terminal context"))?;
        }
        let mut start = 0;
        if !message.user {
            for block in code_blocks::blocks(message.text) {
                body.prose(&message.text[start..block.range.start])?;
                body.panel(&block.code(message.text), Some(block.language))?;
                start = block.range.end;
            }
        }
        body.prose(&message.text[start..])?;
        if let Some(reasoning) = message.reasoning {
            body.panel(reasoning, Some("Model reasoning"))?;
        }
        if index + 1 < messages.len() {
            pdf.advance(16.0);
        }
    }
    pdf.finish_with_metadata(
        branding,
        Some(Metadata {
            title,
            subject: "AI chat export",
            keywords: "korTTY, AI chat",
            created,
        }),
    )
}

struct Body<'a, 'b> {
    pdf: &'a mut Layout<'b>,
    compact: bool,
    user: bool,
}

impl Body<'_, '_> {
    fn prose(&mut self, value: &str) -> io::Result<()> {
        let mut start = 0;
        for (range, rows) in tables::pdf_tables(value) {
            self.paragraphs(&value[start..range.start])?;
            self.table(&rows)?;
            start = range.end;
        }
        self.paragraphs(&value[start..])
    }

    fn paragraphs(&mut self, text: &str) -> io::Result<()> {
        for paragraph in text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
            self.panel(paragraph, None)?;
        }
        Ok(())
    }

    fn panel(&mut self, value: &str, language: Option<&str>) -> io::Result<()> {
        let code = language.is_some();
        let (fill, border) = if self.compact {
            (
                [255; 3],
                if code {
                    [0x9f, 0xa9, 0xb7]
                } else {
                    [0xd0, 0xd7, 0xde]
                },
            )
        } else if code {
            ([0x12, 0x17, 0x20], [0x27, 0x36, 0x4a])
        } else if self.user {
            ([0xea, 0xf3, 0xff], [0xc8, 0xde, 0xf7])
        } else {
            ([0xf4, 0xf6, 0xf8], [0xdd, 0xe2, 0xe8])
        };
        let pad = if self.compact { 10.0 } else { 12.0 };
        let inner = WIDTH - 2.0 * pad;
        let style = if code {
            Style::new(
                Font::Mono,
                10.2,
                if self.compact {
                    HEADING
                } else {
                    [0xe8, 0xee, 0xf7]
                },
            )
        } else {
            Style::new(Font::Regular, 11.5, HEADING)
        };
        let lines = if code {
            self.pdf.wrap_code(inner, style, value)
        } else {
            self.pdf.wrap_text(inner, style, value)
        };
        let leading = if code { 14.0 } else { 15.9 };
        let header = if code { 18.0 } else { 0.0 };
        let padding = if self.compact || code { 8.0 } else { 9.0 };
        let fixed = padding + if self.compact { 8.0 } else { 9.0 } + header;
        let mut remaining = lines.as_slice();
        while !remaining.is_empty() {
            self.pdf.ensure_space(fixed + leading)?;
            let count = (((self.pdf.available() - fixed) / leading).floor() as usize)
                .max(1)
                .min(remaining.len());
            let height = fixed + count as f32 * leading;
            let mut block = self.pdf.vector_block(height)?;
            block.card([0.0, 0.0, WIDTH, height], 0.0, fill, border, 0.75)?;
            if let Some(language) = language {
                if !self.compact {
                    block.rect([0.0, 0.0, WIDTH, header], [0x20, 0x2a, 0x38])?;
                }
                block.label(
                    [pad, 12.5],
                    inner,
                    Style::new(
                        Font::Bold,
                        9.4,
                        if self.compact {
                            HEADING
                        } else {
                            [0xc6, 0xdb, 0xff]
                        },
                    ),
                    if language.is_empty() {
                        "Code"
                    } else {
                        language
                    },
                )?;
            }
            for (index, line) in remaining[..count].iter().enumerate() {
                block.label(
                    [pad, header + padding + style.size + index as f32 * leading],
                    inner,
                    style,
                    line,
                )?;
            }
            self.pdf.advance(10.0);
            remaining = &remaining[count..];
        }
        Ok(())
    }

    fn table(&mut self, rows: &[Vec<String>]) -> io::Result<()> {
        let width = WIDTH / rows[0].len() as f32;
        let wrap = |row: &[String], style| {
            row.iter()
                .map(|value| self.pdf.wrap_text(width - 12.0, style, value))
                .collect::<Vec<_>>()
        };
        let header_style = Style::new(Font::Bold, 10.2, HEADING);
        let header = wrap(&rows[0], header_style);
        let header_lines = header.iter().map(Vec::len).max().unwrap_or(1);
        let header_height = 10.0 + header_lines as f32 * 13.6;
        // A very tall header also needs to fit on a page with at least one body line.
        let repeat = header_height + 23.6 <= 700.0;
        let mut next_page_header = false;
        for (index, row) in rows.iter().enumerate() {
            let style = if index == 0 {
                header_style
            } else {
                Style::new(Font::Regular, 10.2, HEADING)
            };
            let cells: Vec<_> = row
                .iter()
                .map(|v| self.pdf.wrap_text(width - 12.0, style, v))
                .collect();
            let lines = cells.iter().map(Vec::len).max().unwrap_or(1);
            let mut start = 0;
            if index == 0 && repeat {
                self.pdf.ensure_space(header_height + 23.6)?;
            }
            let full_height = 10.0 + lines as f32 * 13.6;
            if index > 0
                && full_height > self.pdf.available()
                && full_height + header_height <= 700.0
            {
                self.pdf.new_page()?;
                next_page_header = true;
            }
            while start < lines {
                if self.pdf.available() < 23.6 {
                    self.pdf.new_page()?;
                    next_page_header = true;
                }
                if next_page_header && index > 0 && repeat {
                    self.table_row(&header, width, header_style, 0, 0, header_lines)?;
                }
                next_page_header = false;
                let count = (((self.pdf.available() - 10.0) / 13.6).floor() as usize)
                    .max(1)
                    .min(lines - start);
                self.table_row(&cells, width, style, index, start, count)?;
                start += count;
            }
        }
        self.pdf.advance(10.0);
        Ok(())
    }
    fn table_row(
        &mut self,
        cells: &[Vec<String>],
        width: f32,
        style: Style,
        index: usize,
        start: usize,
        count: usize,
    ) -> io::Result<()> {
        let height = 10.0 + count as f32 * 13.6;
        let fill = match (self.compact, index) {
            (true, 0) => [0xf3, 0xf4, 0xf6],
            (false, 0) => [0xdb, 0xea, 0xfe],
            (_, i) if i % 2 == 1 => [255; 3],
            (true, _) => [0xfa; 3],
            _ => [0xf8, 0xfa, 0xfc],
        };
        let mut block = self.pdf.vector_block(height)?;
        for (column, cell) in cells.iter().enumerate() {
            let x = column as f32 * width;
            block.card(
                [x, 0.0, width, height],
                0.0,
                fill,
                if self.compact {
                    [0xc7, 0xd0, 0xd9]
                } else {
                    [0xc9, 0xd4, 0xe0]
                },
                0.65,
            )?;
            for (n, line) in cell.iter().skip(start).take(count).enumerate() {
                let numeric = index != 0
                    && line
                        .trim_end_matches('%')
                        .replace(',', ".")
                        .parse::<f64>()
                        .is_ok();
                let offset = if numeric {
                    width - 6.0 - block.text_width(style, line)
                } else {
                    6.0
                };
                block.label(
                    [x + offset, 16.2 + n as f32 * 13.6],
                    width - 12.0,
                    style,
                    line,
                )?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chat_pdf_repeats_table_headers_and_preserves_symbol_fallbacks() {
        let mut table = String::from("| Node | Capacity |\n| --- | --- |\n");
        for i in 0..22 {
            table.push_str(&format!(
                "| Node {i} | {} |\n",
                "Reserved space ".repeat(20)
            ));
        }
        let message = Message {
            label: "AI:",
            user: false,
            text: &table,
            context: Some("Status 😀"),
            reasoning: None,
        };
        let pdf = render(
            "Capacity",
            "",
            &[message],
            false,
            &Default::default(),
            Timestamp::now(),
        )
        .unwrap();
        let doc = lopdf::Document::load_mem(&pdf).unwrap();
        let pages = doc.get_pages();
        assert!(pages.len() >= 2);
        for page in pages.keys() {
            let text = doc.extract_text(&[*page]).unwrap();
            assert!(text.contains("Capacity") && text.contains("Node"));
            if *page == 1 {
                assert!(text.contains('😀'));
            }
        }
        let text = doc
            .extract_text(&pages.keys().copied().collect::<Vec<_>>())
            .unwrap();
        assert!(text.contains("Node 21"));
    }

    #[test]
    #[ignore = "writes both sample AI chat layouts into the test scratch directory"]
    fn pdf_preview_chat() {
        let messages = [
            Message {
                label: "You:",
                user: true,
                text: "Is there enough space for today's archive?",
                context: None,
                reasoning: None,
            },
            Message {
                label: "AI:",
                user: false,
                text: "Yes. The staging volume has 52 GiB free. The next archive is expected to use 12 GiB.\n\n| Volume | Free | Expected archive |\n| --- | --- | --- |\n| Staging | 52 GiB | 12 GiB |\n\n```sh\ndf -h /\n```",
                context: None,
                reasoning: None,
            },
        ];
        for (compact, name) in [(false, "report"), (true, "compact")] {
            for (suffix, pairs) in [("", 1), ("-multi", 6)] {
                let conversation = messages.repeat(pairs);
                let bytes = render(
                    "Archive capacity review",
                    "Operations lab",
                    &conversation,
                    compact,
                    &Default::default(),
                    "2026-12-05T08:12:00Z".parse().unwrap(),
                )
                .unwrap();
                std::fs::write(
                    std::env::temp_dir().join(format!("preview-chat-{name}{suffix}.pdf")),
                    bytes,
                )
                .unwrap();
            }
        }
    }
}
