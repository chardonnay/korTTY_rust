use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::session_journal::export::pdf::{
    Font, HEADING, Layout, MARGIN, Metadata, Orientation, PROSE, PageStyle, REPORT_RULE, Style,
    WIDTH,
};
use crate::snippet_analysis::diagram::AnalysisDiagram;
use crate::snippet_analysis::model::ApplyRun;
use crate::snippet_window::compare::ExportDiff;

use super::{Item, Options, Packing, ReportBody, check_cancelled, label, single_line, timestamp};

mod cards;
mod cover;
mod diff;
mod post;

const BODY: [f32; 2] = [MARGIN, WIDTH];

pub(super) fn write(
    output: &mut impl Write,
    items: &[Item],
    options: &Options,
    packing: Packing,
    cancelled: &AtomicBool,
    rendered: &mut impl FnMut(&Item),
) -> io::Result<usize> {
    let is_cancelled = || cancelled.load(Ordering::Relaxed);
    let mut document = Layout::styled(&is_cancelled, Orientation::Portrait, PageStyle::Report)?;
    let exported = date(options.exported_at);
    let combined = packing == Packing::Combined;
    let mut contents = Vec::new();
    if combined {
        document.continuation_header("Code analysis reports", &exported);
        let mut hero = document.page_block();
        hero.rect([-MARGIN, 0.0, WIDTH + 2.0 * MARGIN, 130.0], [0, 0x66, 0xcc])?;
        let light = [0xd9, 0xea, 0xff];
        hero.label(
            [8.0, 52.0],
            WIDTH - 16.0,
            Style::new(Font::Bold, 9.0, light),
            "KORTTY",
        )?;
        hero.label(
            [8.0, 82.0],
            WIDTH - 16.0,
            Style::new(Font::Bold, 22.0, [255; 3]),
            "Code analysis reports",
        )?;
        hero.label(
            [8.0, 104.0],
            WIDTH - 16.0,
            Style::new(Font::Regular, 10.5, light),
            &format!("{} reports · exported {exported}", items.len()),
        )?;
        hero.label(
            [8.0, 170.0],
            WIDTH - 16.0,
            Style::new(Font::Bold, 14.0, HEADING),
            "Contents",
        )?;
        document.begin_batch_index("Code analysis reports")?;
        let regular = Style::new(Font::Regular, 10.5, HEADING);
        for (index, item) in items.iter().enumerate() {
            contents.push(document.batch_index_row(
                &format!(
                    "{}.  {}  ·  {}",
                    index + 1,
                    single_line(&label(item)),
                    kind(item)
                ),
                regular,
                0.0,
            )?);
        }
        if !options.skipped.is_empty() {
            document.batch_index_row("", regular, 0.0)?;
            document.batch_index_row(
                "Skipped — no stored analysis",
                Style::new(Font::Bold, 10.5, [0x92, 0x40, 0x0e]),
                0.0,
            )?;
            for name in &options.skipped {
                document.batch_index_row(&format!("–  {}", single_line(name)), regular, 12.0)?;
            }
        }
        let skipped_rows = if options.skipped.is_empty() {
            0
        } else {
            options.skipped.len() + 2
        };
        document.finish_batch_index(items.len() + skipped_rows)?;
    }
    let mut contents = contents.into_iter();
    let mut failed_diagrams = 0;
    for item in items {
        check_cancelled(cancelled)?;
        if let Some(row) = contents.next() {
            document.new_page()?;
            document.link_contents_row(row)?;
        }
        let chapter_title = if combined {
            single_line(&label(item))
        } else {
            format!("AI Code Analysis — {}", single_line(super::title(item)))
        };
        document.begin_chapter(&chapter_title)?;
        document.continuation_header(
            &format!("AI Code Analysis — {}", single_line(super::title(item))),
            &format!("{}  ·  {exported}", kind(item)),
        );
        cover::draw(&mut document, item, options)?;
        let mut sections = Vec::new();
        let analysis = &item.record.analysis;
        if !analysis.summary.is_empty() {
            sections.push("Summary".to_owned());
        }
        if item.record.java_history.is_some() {
            sections.push("Imported Java history".into());
        }
        if item.post_run().is_some() {
            sections.push("Apply result".into());
        }
        for (key, label) in super::SECTIONS {
            let count = analysis
                .improvements
                .iter()
                .filter(|v| super::section(&v.category) == key)
                .count();
            if count > 0 {
                sections.push(format!("{label} ({count})"));
            }
        }
        if !analysis.dependencies.is_empty() {
            sections.push(format!("Dependencies ({})", analysis.dependencies.len()));
        }
        if item.post_run().is_some() {
            sections.push("Changes to the script".into());
        }
        if item.post.as_ref().is_some_and(|p| p.verification.is_some()) {
            sections.push("Verification".into());
        }
        sections.push("Diagram".into());
        if options.include_code {
            sections.push(
                if item.post_run().is_some() {
                    "Resulting code"
                } else {
                    "Analysed code"
                }
                .into(),
            );
        }
        let count = sections.len() as f32;
        document.ensure_space(26.0 + count * 13.0)?;
        let row_height = ((document.available() - 26.0) / count).min(16.0);
        let mut contents = document.vector_block(24.0)?;
        contents.label(
            [0.0, 11.0],
            WIDTH,
            Style::new(Font::Bold, 11.0, HEADING),
            "Contents",
        )?;
        contents.rect([0.0, 18.0, WIDTH, 0.7], REPORT_RULE)?;
        for section in sections {
            document.section_row(&section, section_title(&section), row_height)?;
        }

        document.new_page()?;
        failed_diagrams += usize::from(document.report_sections(item, options, 1)?);
        rendered(item);
    }
    let title = if combined {
        "Code analysis reports"
    } else {
        super::title(&items[0])
    };
    let metadata = timestamp(options.exported_at).map(|created| Metadata {
        title,
        subject: "Code analysis report",
        keywords: "korTTY, code analysis",
        created,
    });
    output.write_all(&document.finish_with_metadata(&options.branding, metadata)?)?;
    Ok(failed_diagrams)
}

fn date(millis: u64) -> String {
    timestamp(millis)
        .map(|ts| {
            ts.to_zoned(jiff::tz::TimeZone::system())
                .strftime("%b %-d, %Y, %-I:%M %p")
                .to_string()
        })
        .unwrap_or_default()
}

fn kind(item: &Item) -> &'static str {
    if item.post_run().is_some() {
        "After applying"
    } else {
        "Before applying"
    }
}

impl ReportBody for Layout<'_> {
    fn report_sections(
        &mut self,
        item: &Item,
        options: &Options,
        depth: usize,
    ) -> io::Result<bool> {
        self.introduction(item, depth)?;
        if let Some(run) = item.post_run() {
            self.heading(depth + 1, "Apply result")?;
            post::result(self, item, run)?;
        }
        self.findings(item, depth + 1)?;
        self.dependencies(item, depth + 1)?;
        if let Some(run) = item.post_run() {
            self.heading(depth + 1, "Changes to the script")?;
            self.apply_diff(item, run)?;
        }
        if let Some(verification) = item.post.as_ref().and_then(|p| p.verification.as_ref()) {
            self.verification(verification, depth + 1)?;
        }
        let failed = self.diagram_section(item, depth)?;
        self.appendix(item, options, depth)?;
        Ok(failed)
    }

    fn heading(&mut self, depth: usize, value: &str) -> io::Result<()> {
        let appendix = matches!(value, "Analysed code" | "Resulting code") && depth == 2;
        if appendix {
            self.new_page()?;
        } else {
            self.ensure_portrait()?;
        }
        let style = heading_style(depth);
        self.ensure_space(style.size + 24.0)?;
        if depth == 2 {
            if !self.at_page_top() {
                self.ensure_space(106.0)?;
                if !self.at_page_top() {
                    self.advance(14.0);
                }
            }
            self.enter_section(value)?;
            let mut section = self.vector_block(32.0)?;
            let category = ["Security (", "Optimization (", "Design (", "Dependencies ("]
                .iter()
                .position(|prefix| value.starts_with(prefix));
            let (left, style) = if let Some(index) = category {
                let (path, color) = cover::CATEGORIES[index];
                section.icon([0.0, 3.0], 14.0, path, color)?;
                (20.0, Style::new(Font::Bold, 15.0, color))
            } else {
                (0.0, style)
            };
            section.label([left, 15.0], WIDTH - left, style, section_title(value))?;
            section.rect([0.0, 23.0, WIDTH, 0.8], REPORT_RULE)
        } else {
            self.paragraph(BODY, style, &single_line(value), 4.0)
        }
    }

    fn text(&mut self, value: &str) -> io::Result<()> {
        if value.trim().is_empty() {
            return Ok(());
        }
        let style = Style::new(Font::Regular, 10.0, PROSE);
        for line in self.wrap_text(WIDTH, style, value) {
            self.vector_block(14.2)?
                .label([0.0, 10.224], WIDTH, style, &line)?;
        }
        Ok(())
    }

    fn field(&mut self, name: &str, value: &str) -> io::Result<()> {
        if value.trim().is_empty() {
            return Ok(());
        }
        self.text(&format!("{name}: {value}"))
    }

    fn code(&mut self, content: &str, _language: &str) -> io::Result<()> {
        panel_edge(&mut self.vector_block(5.0)?, true)?;
        let style = Style::new(Font::Mono, 8.4, HEADING);
        let number_style = Style::new(Font::Mono, 7.6, [0x94, 0xa3, 0xb8]);
        let gutter = (self
            .page_block()
            .text_width(number_style, &content.lines().count().to_string())
            + 12.0)
            .max(24.0);
        for (idx, source) in content.lines().enumerate() {
            for (part, line) in self
                .wrap_code(WIDTH - gutter - 12.0, style, source)
                .iter()
                .enumerate()
            {
                let mut row = self.vector_block(11.6)?;
                row.rect([0.0, 0.0, WIDTH, 11.6], [0xf8, 0xfa, 0xfc])?;
                for x in [0.0, WIDTH - 0.7] {
                    row.rect([x, 0.0, 0.7, 11.6], [0xe2, 0xe8, 0xf0])?;
                }
                row.rect([gutter - 0.3, 0.0, 0.6, 11.6], [0xe2, 0xe8, 0xf0])?;
                if part == 0 {
                    let number = (idx + 1).to_string();
                    let width = row.text_width(number_style, &number);
                    row.label(
                        [gutter - 5.0 - width, 8.6],
                        width + 0.1,
                        number_style,
                        &number,
                    )?;
                }
                row.label([gutter + 6.0, 8.6], WIDTH - gutter - 12.0, style, line)?;
            }
        }
        panel_edge(&mut self.vector_block(6.0)?, false)
    }

    fn diff(&mut self, diff: &ExportDiff, run: &ApplyRun) -> io::Result<()> {
        diff::draw(self, diff, run)
    }

    fn diagram_section(&mut self, item: &Item, depth: usize) -> io::Result<bool> {
        if let Some(saved) = &item.record.diagram {
            return self.diagram(depth + 1, saved);
        }
        self.heading(depth + 1, "Diagram")?;
        self.vector_block(13.5)?.label(
            [0.0, 9.72],
            WIDTH,
            Style::new(
                Font::Regular,
                9.6,
                crate::session_journal::export::pdf::MUTED,
            ),
            "No flow diagram available.",
        )?;
        Ok(false)
    }

    fn diagram(&mut self, depth: usize, saved: &AnalysisDiagram) -> io::Result<bool> {
        let image = saved.pdf_png().and_then(|png| {
            image::load_from_memory_with_format(&png, image::ImageFormat::Png)
                .map_err(|error| error.to_string())
        });
        match image {
            Ok(image) => {
                self.report_image(
                    &image.into_rgb8(),
                    "Flow diagram",
                    saved.fallback.then_some(AnalysisDiagram::FALLBACK_NOTICE),
                    heading_style(depth),
                )?;
                if let Some(reason) = saved.fallback_reason.as_ref().filter(|_| saved.fallback) {
                    self.field("Fallback reason", reason)?;
                }
                Ok(false)
            }
            Err(error) => {
                self.heading(depth, "Diagram")?;
                self.diagram_note(saved)?;
                self.text(&format!(
                    "The saved flowchart could not be rendered ({error})."
                ))?;
                Ok(true)
            }
        }
    }

    fn findings(&mut self, item: &Item, depth: usize) -> io::Result<()> {
        cards::findings(self, item, depth)
    }

    fn dependencies(&mut self, item: &Item, depth: usize) -> io::Result<()> {
        cards::dependencies(self, item, depth)
    }

    fn metadata_fields(&mut self, entries: &[(&str, &str)]) -> io::Result<()> {
        for (name, value) in entries {
            self.field(name, &single_line(value))?;
        }
        Ok(())
    }
}

fn panel_edge(
    block: &mut crate::session_journal::export::pdf::PageBlock<'_>,
    upper: bool,
) -> io::Result<()> {
    block.clipped([0.0, 0.0, WIDTH, 5.0], |block| {
        block.card(
            [0.35, if upper { 0.35 } else { -5.35 }, WIDTH - 0.7, 10.0],
            4.0,
            [248, 250, 252],
            [226, 232, 240],
            0.7,
        )
    })
}

fn section_title(value: &str) -> &str {
    match value {
        "Analysed code" => "Analysed script",
        "Resulting code" => "Final script",
        "Diagram" => "Flow diagram",
        value => value,
    }
}

fn heading_style(depth: usize) -> Style {
    let size = match depth {
        1 => 18.0,
        2 => 15.0,
        _ => 11.0,
    };
    Style::new(Font::Bold, size, HEADING)
}
