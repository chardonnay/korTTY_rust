//! Side-by-side line numbers and finding references in unified diff hunks.
use super::{ApplyRun, ExportDiff, Font, HEADING, Layout, PROSE, Style, WIDTH, cover};
use crate::session_journal::export::pdf::MUTED;
use std::io;

enum Row {
    Note(String),
    Space(f32),
    Line {
        old: Option<usize>,
        new: Option<usize>,
        sign: char,
        text: String,
        first: bool,
    },
}

impl Row {
    fn height(&self) -> f32 {
        match self {
            Self::Note(_) => 12.0,
            Self::Space(height) => *height,
            Self::Line { .. } => 11.6,
        }
    }
}

pub(super) fn draw(pdf: &mut Layout<'_>, diff: &ExportDiff, run: &ApplyRun) -> io::Result<()> {
    pdf.vector_block(18.0)?.label(
        [0.0, 12.96],
        WIDTH,
        Style::new(Font::Regular, 9.6, MUTED),
        &format!(
            "Lines: +{} / −{} · changed regions: {}",
            diff.added,
            diff.removed,
            diff.hunks.len()
        ),
    )?;
    let code = Style::new(Font::Mono, 8.4, HEADING);
    let note = Style::new(Font::Regular, 8.6, PROSE);
    let old_len = run.before.lines().count();
    let new_len = run.after.lines().count();
    for hunk in &diff.hunks {
        let [(mut old, old_count), (mut new, new_count)] = hunk.spans;
        // The editor includes an insertion position after the final newline. The printed script ends at the final physical line.
        let terminal = run.before.ends_with('\n')
            && run.after.ends_with('\n')
            && hunk.lines.last().is_some_and(|s| s == " ")
            && old + old_count == old_len + 2
            && new + new_count == new_len + 2;
        let trim = usize::from(terminal);
        let header = format!(
            "@@ -{old},{} +{new},{} @@",
            old_count - trim,
            new_count - trim
        );
        let mut rows = Vec::new();
        for reason in hunk.reasons(run) {
            rows.extend(
                pdf.wrap_text(
                    WIDTH - 20.0,
                    note,
                    &format!("{}: {}", reason.id, reason.reason),
                )
                .into_iter()
                .map(Row::Note),
            );
        }
        if !rows.is_empty() {
            rows.insert(0, Row::Space(3.0));
            rows.push(Row::Space(4.0));
        }
        for line in &hunk.lines[..hunk.lines.len() - trim] {
            let (prefix, source) = line.split_at_checked(1).unwrap_or((" ", line));
            let left = (prefix != "+").then_some(old);
            let right = (prefix != "-").then_some(new);
            for (i, text) in pdf
                .wrap_code(WIDTH - 72.0, code, source)
                .into_iter()
                .enumerate()
            {
                rows.push(Row::Line {
                    old: left,
                    new: right,
                    sign: prefix.chars().next().unwrap_or(' '),
                    text,
                    first: i == 0,
                });
            }
            old += usize::from(left.is_some());
            new += usize::from(right.is_some());
        }
        rows.push(Row::Space(3.0));
        let full = 22.0 + rows.iter().map(Row::height).sum::<f32>();
        pdf.ensure_space(full.min(707.0))?;
        let mut start = 0;
        while start < rows.len() {
            let available = pdf.available();
            let mut height = 22.0;
            let mut end = start;
            while end < rows.len() && height + rows[end].height() <= available {
                height += rows[end].height();
                end += 1;
            }
            if end == start {
                pdf.new_page()?;
                continue;
            }
            let mut block = pdf.vector_block(height)?;
            block.card(
                [0.0, 0.0, WIDTH, height],
                5.0,
                [255; 3],
                [226, 232, 240],
                0.8,
            )?;
            block.card(
                [0.4, 0.4, WIDTH - 0.8, 19.6],
                4.6,
                [238, 242, 247],
                [238, 242, 247],
                0.0,
            )?;
            block.rect([0.4, 14.0, WIDTH - 0.8, 6.0], [238, 242, 247])?;
            let label = if start == 0 {
                header.clone()
            } else {
                format!("{header} (continued)")
            };
            block.label([8.0, 13.5], WIDTH - 16.0, code, &label)?;
            let mut x = 16.0 + block.text_width(code, &label);
            for id in &hunk.findings {
                if x > WIDTH - 60.0 {
                    break;
                }
                x += cover::pill(
                    &mut block,
                    x,
                    13.5,
                    WIDTH - x - 4.0,
                    Style::new(Font::Mono, 7.4, HEADING),
                    id,
                    [255; 3],
                )? + 4.0;
            }
            let mut y = 22.0;
            for row in &rows[start..end] {
                match row {
                    Row::Note(text) => block.label([10.0, y + 9.0], WIDTH - 20.0, note, text)?,
                    Row::Space(_) => {}
                    Row::Line {
                        old,
                        new,
                        sign,
                        text,
                        first,
                    } => {
                        let (fill, ink) = match sign {
                            '+' => (Some([230, 255, 236]), [26, 127, 55]),
                            '-' => (Some([255, 235, 233]), [207, 34, 46]),
                            _ => (None, [87, 96, 106]),
                        };
                        if let Some(fill) = fill {
                            block.rect([0.8, y - 0.5, WIDTH - 1.6, 12.1], fill)?;
                        }
                        let style = Style::new(Font::Mono, 8.4, ink);
                        if *first {
                            for (right, line) in [(22.0, old), (48.0, new)] {
                                if let Some(line) = line {
                                    let number = line.to_string();
                                    let ns = Style::new(Font::Mono, 7.6, [148, 163, 184]);
                                    let w = block.text_width(ns, &number);
                                    block.label([right - w, y + 8.6], w + 0.1, ns, &number)?;
                                }
                            }
                            block.label([55.0, y + 8.6], 10.0, style, &sign.to_string())?;
                        }
                        block.label([66.0, y + 8.6], WIDTH - 72.0, style, text)?;
                    }
                }
                y += row.height();
            }
            start = end;
            if end < rows.len() {
                pdf.new_page()?;
            }
        }
        pdf.advance(10.0);
    }
    Ok(())
}
