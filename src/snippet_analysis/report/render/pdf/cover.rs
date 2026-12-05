//! Native cover statistics calculated from the report's exported analysis and apply run.

use std::io;

use crate::session_journal::export::pdf::{Font, HEADING, Layout, PageBlock, Style, WIDTH};

use super::super::{SECTIONS, finding_status, section, severity, single_line};
use super::{Item, Options};

pub(super) const CATEGORIES: [(&str, [u8; 3]); 4] = [
    (
        "M8 1.2 A3.35 3.35 0 0 0 4.65 4.55 V7.7 H6.35 V4.55 A1.65 1.65 0 0 1 9.65 4.55 V7.7 H11.35 V4.55 A3.35 3.35 0 0 0 8 1.2 Z M3.4 7.7 H12.6 V14.8 H3.4 Z M8.72 11.68 A1.3 1.3 0 1 0 7.28 11.68 L6.95 13.5 H9.05 Z",
        [0xe5, 0x48, 0x4d],
    ),
    (
        "M1.8 9.2 A6.2 6.2 0 0 1 14.2 9.2 H12.2 A4.2 4.2 0 0 0 3.8 9.2 Z M10.6 6.6 7.19 8.4 A1.15 1.15 0 1 0 8.81 10 Z",
        [0xd9, 0x77, 0x06],
    ),
    (
        "M8 1.3 14.6 4.6 8 7.9 1.4 4.6 Z M8 9.35 2.85 6.78 1.4 7.5 8 10.8 14.6 7.5 13.15 6.78 Z M8 12.25 2.85 9.68 1.4 10.4 8 13.7 14.6 10.4 13.15 9.68 Z",
        [0x8b, 0x5c, 0xf6],
    ),
    (
        "M8 1.2 14 4.6 V11.4 L8 14.8 2 11.4 V4.6 Z M8 4.6 4.6 6.55 V10.45 L8 12.4 11.4 10.45 V6.55 Z",
        [0x0d, 0x94, 0x88],
    ),
];
const BLUE: [u8; 3] = [0x00, 0x66, 0xcc];
const MUTED: [u8; 3] = [0x5e, 0x6e, 0x82];
const TRACK: [u8; 3] = [0xf1, 0xf5, 0xf9];
const DEPENDENCIES: [u8; 3] = [0x0d, 0x94, 0x88];
const BAR_HEIGHT: f32 = 10.0;
const BAR_X: f32 = 122.0;
const BAR_WIDTH: f32 = WIDTH - BAR_X - 30.0;
pub(super) const SEVERITIES: [(&str, &str, [u8; 3]); 5] = [
    ("critical", "Critical", [0x99, 0x1b, 0x1b]),
    ("high", "High", [0xc0, 0x39, 0x2b]),
    ("medium", "Medium", [0xe6, 0x7e, 0x22]),
    ("low", "Low", [0xb7, 0x95, 0x0b]),
    ("info", "Info", [0x7f, 0x8c, 0x8d]),
];
const RESULTS: [(&str, &str, [u8; 3]); 4] = [
    ("applied", "Applied", [0x15, 0x80, 0x3d]),
    ("rejected", "Rejected", [0xb9, 0x1c, 0x1c]),
    ("unconfirmed", "Unconfirmed", [0x6b, 0x72, 0x80]),
    ("proposed", "Proposed", [0x1d, 0x4e, 0xd8]),
];

pub(super) fn draw(document: &mut Layout<'_>, item: &Item, options: &Options) -> io::Result<()> {
    let analysis = &item.record.analysis;
    let mut counts = [[0; SEVERITIES.len()]; SECTIONS.len()];
    for finding in &analysis.improvements {
        let category = section(&finding.category);
        let row = SECTIONS
            .iter()
            .position(|entry| entry.0 == category)
            .unwrap_or(2);
        let severity = severity(&finding.severity);
        let column = SEVERITIES
            .iter()
            .position(|entry| entry.0 == severity)
            .unwrap_or(4);
        counts[row][column] += 1;
    }
    let critical_high: usize = counts.iter().map(|row| row[0] + row[1]).sum();
    let selected = analysis
        .improvements
        .iter()
        .map(|item| item.id.as_str())
        .chain(analysis.dependencies.iter().map(|item| item.id.as_str()))
        .filter(|id| item.selected(id));
    let selected_count = selected.clone().count();
    let results = item.post_run().map(|run| {
        let mut results = [0; RESULTS.len()];
        for id in selected {
            let status = finding_status(run, id);
            if let Some(index) = RESULTS.iter().position(|entry| entry.0 == status) {
                results[index] += 1;
            }
        }
        results
    });
    let dependencies = analysis.dependencies.len();
    let is_post = results.is_some();
    // The Java cover starts 46 pt from the top, above the normal 72 pt text inset.
    document.advance(-26.0);
    let mut hero = document.vector_block(138.0)?;
    hero.clipped_card([0.0, 0.0, WIDTH, 124.0], 12.0, |hero| {
        hero.rect([0.0, 0.0, WIDTH, 124.0], BLUE)?;
        for (x, y, r, color) in [
            (WIDTH - 36.0, 6.0, 92.0, [0x0b, 0x72, 0xd9]),
            (WIDTH - 36.0, 6.0, 62.0, [0x19, 0x7e, 0xe0]),
            (WIDTH - 150.0, 154.0, 60.0, [0x07, 0x6c, 0xd4]),
        ] {
            hero.card([x - r, y - r, 2.0 * r, 2.0 * r], r, color, color, 0.0)?;
        }
        Ok(())
    })?;
    let light = [0xd9, 0xea, 0xff];
    hero.label(
        [24.0, 30.0],
        WIDTH - 198.0,
        Style::new(Font::Bold, 9.5, light),
        if is_post {
            "REPORT AFTER APPLYING"
        } else {
            "REPORT BEFORE APPLYING"
        },
    )?;
    hero.label(
        [24.0, 62.0],
        WIDTH - 48.0,
        Style::new(Font::Bold, 24.0, [255; 3]),
        &single_line(super::super::title(item)),
    )?;
    hero.label(
        [24.0, 82.0],
        WIDTH - 48.0,
        Style::new(Font::Regular, 12.0, light),
        "AI Code Analysis",
    )?;
    let mut chips = vec![
        item.record.source.language.clone(),
        format!("Findings: {}", analysis.improvements.len()),
    ];
    let mut run_number = String::new();
    if let Some(run) = item.post_run() {
        run_number = format!(
            "{} of {}",
            item.run_number(run.id),
            item.record.apply_runs.len()
        );
        chips.push(format!("Apply run {run_number}"));
        let (label, ink) = super::post::outcome(run);
        let style = Style::new(Font::Bold, 8.6, ink);
        let width = hero.text_width(style, label) + 2.0 * style.size * 0.65;
        pill(
            &mut hero,
            WIDTH - 20.0 - width,
            30.0,
            width + 0.1,
            style,
            label,
            [255; 3],
        )?;
    }
    let chip = Style::new(Font::Regular, 8.4, [255; 3]);
    let mut x = 24.0;
    for label in chips.iter().filter(|v| !v.is_empty()) {
        x += pill(&mut hero, x, 109.0, 134.0, chip, label, [0x0a, 0x55, 0xae])? + 6.0;
    }
    let record = &item.record;
    let profile = [&record.provenance.profile_name, &record.provenance.model]
        .into_iter()
        .map(String::as_str)
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let text_language = item
        .post_run()
        .and_then(|run| run.code_text_language_code())
        .unwrap_or(&record.source.code_text_language_code);
    let mut languages = vec![record.source.report_language_code.as_str(), text_language];
    languages.dedup();
    let mut fields = vec![
        ("Script language", record.source.language.clone()),
        ("Profile", profile),
        (
            "Report / text language",
            languages
                .iter()
                .map(|code| {
                    crate::ai_manager::CodeTextLanguage::ALL
                        .into_iter()
                        .find(|lang| lang.explicit_code() == Some(*code))
                        .map_or(*code, |lang| lang.name())
                })
                .collect::<Vec<_>>()
                .join(" / "),
        ),
        ("Analysed", super::date(record.analyzed_at)),
        (
            "Applied",
            item.post_run()
                .map(|r| super::date(r.started_at))
                .unwrap_or_default(),
        ),
        ("Exported", super::date(options.exported_at)),
        ("AI skills", record.provenance.skill_names.join(", ")),
    ];
    if is_post {
        fields.push(("Apply run", run_number));
    }
    fields.push((
        "Source SHA-256",
        record.source.sha256.chars().take(12).collect(),
    ));
    let height = fields.len().div_ceil(3) as f32 * 31.0 + 10.0;
    let mut grid = document.vector_block(height + 10.0)?;
    grid.card(
        [0.0, 0.0, WIDTH, height],
        9.0,
        [0xf8, 0xfa, 0xfc],
        [0xe5, 0xe7, 0xeb],
        0.8,
    )?;
    let col = (WIDTH - 60.0) / 3.0;
    for (index, (label, value)) in fields.iter().enumerate() {
        let x = 14.0 + (index % 3) as f32 * (col + 16.0);
        let y = 16.0 + (index / 3) as f32 * 31.0;
        grid.label(
            [x, y],
            col,
            Style::new(Font::Regular, 7.8, MUTED),
            &label.to_uppercase(),
        )?;
        grid.label(
            [x, y + 13.5],
            col,
            Style::new(
                if *label == "Source SHA-256" {
                    Font::Mono
                } else {
                    Font::Regular
                },
                9.8,
                HEADING,
            ),
            if value.is_empty() { "—" } else { value },
        )?;
    }
    if item.stale() {
        let mut warning = document.vector_block(38.0)?;
        warning.card(
            [0.0, 0.0, WIDTH, 26.0],
            7.0,
            [0xff, 0xfb, 0xeb],
            [0xf5, 0x9e, 0x0b],
            0.9,
        )?;
        warning.label(
            [11.0, 18.0],
            12.0,
            Style::new(Font::Bold, 10.0, [0xf5, 0x9e, 0x0b]),
            "!",
        )?;
        warning.label(
            [26.0, 16.4],
            WIDTH - 36.0,
            Style::new(Font::Regular, 9.0, [0x92, 0x40, 0x0e]),
            "The source has changed since this analysis.",
        )?;
    }
    let mut block = document.vector_block(if is_post && selected_count > 0 {
        265.0
    } else {
        193.0
    })?;
    let fourth = results.map_or(("Dependencies", dependencies, DEPENDENCIES), |results| {
        ("Applied", results[0], RESULTS[0].2)
    });
    tiles(
        &mut block,
        [
            ("Findings", analysis.improvements.len(), HEADING),
            (
                "Critical / high",
                critical_high,
                if critical_high == 0 {
                    HEADING
                } else {
                    SEVERITIES[1].2
                },
            ),
            ("Selected", selected_count, BLUE),
            fourth,
        ],
    )?;
    severity_chart(&mut block, counts, dependencies)?;
    if let Some(results) = results.filter(|_| selected_count > 0) {
        result_chart(&mut block, results)?;
    }
    Ok(())
}

fn tiles(block: &mut PageBlock<'_>, stats: [(&str, usize, [u8; 3]); 4]) -> io::Result<()> {
    const GAP: f32 = 10.0;
    let width = (WIDTH - 3.0 * GAP) / 4.0;
    for (index, (label, count, color)) in stats.into_iter().enumerate() {
        let x = index as f32 * (width + GAP);
        block.card(
            [x, 0.0, width, 50.0],
            8.0,
            [0xfc, 0xfc, 0xfd],
            [0xe5, 0xe7, 0xeb],
            0.8,
        )?;
        block.card([x + 10.0, 4.0, 22.0, 3.0], 1.5, color, color, 0.0)?;
        block.label(
            [x + 10.0, 28.0],
            width - 20.0,
            Style::new(Font::Bold, 19.0, color),
            &count.to_string(),
        )?;
        block.label(
            [x + 10.0, 41.5],
            width - 20.0,
            Style::new(Font::Regular, 8.4, MUTED),
            label,
        )?;
    }
    Ok(())
}

fn severity_chart(
    block: &mut PageBlock<'_>,
    counts: [[usize; SEVERITIES.len()]; SECTIONS.len()],
    dependencies: usize,
) -> io::Result<()> {
    let title = Style::new(Font::Bold, 11.0, HEADING);
    block.label(
        [0.0, 77.0],
        WIDTH,
        title,
        "Findings by category and severity",
    )?;
    let totals = counts.map(|row| row.into_iter().sum::<usize>());
    let max = totals.into_iter().fold(dependencies, usize::max);
    let colors = SEVERITIES.map(|entry| entry.2);
    for (index, (_, label)) in SECTIONS.into_iter().enumerate() {
        let top = chart_row(block, index, label, totals[index])?;
        stacked_bar(
            block,
            [BAR_X, top, BAR_WIDTH],
            max,
            counts[index].into_iter().zip(colors),
        )?;
    }
    let top = chart_row(block, SECTIONS.len(), "Dependencies", dependencies)?;
    stacked_bar(
        block,
        [BAR_X, top, BAR_WIDTH],
        max,
        [(dependencies, DEPENDENCIES)],
    )?;
    let mut x = BAR_X;
    for (_, label, color) in SEVERITIES {
        legend(block, x, 163.5, label, color)?;
        x += 25.0 + block.text_width(Style::new(Font::Regular, 8.2, MUTED), label);
    }
    Ok(())
}

fn chart_row(
    block: &mut PageBlock<'_>,
    index: usize,
    label: &str,
    count: usize,
) -> io::Result<f32> {
    let top = 93.0 + index as f32 * 18.0;
    let style = Style::new(Font::Regular, 9.4, HEADING);
    let (path, color) = CATEGORIES[index];
    block.icon([0.0, top - 1.5], 10.5, path, color)?;
    block.label([16.0, top + 7.5], BAR_X - 22.0, style, label)?;
    block.label(
        [BAR_X + BAR_WIDTH + 8.0, top + 7.5],
        26.0,
        Style::new(Font::Bold, 9.4, HEADING),
        &count.to_string(),
    )?;
    Ok(top)
}

fn result_chart(block: &mut PageBlock<'_>, results: [usize; RESULTS.len()]) -> io::Result<()> {
    let title = Style::new(Font::Bold, 11.0, HEADING);
    block.label([0.0, 202.0], WIDTH, title, "Selected findings by result")?;
    let total = results.into_iter().sum();
    let colors = RESULTS.map(|entry| entry.2);
    stacked_bar(
        block,
        [0.0, 218.0, WIDTH],
        total,
        results.into_iter().zip(colors),
    )?;
    for (index, (count, (_, label, color))) in results
        .into_iter()
        .zip(RESULTS)
        .filter(|(count, _)| *count > 0)
        .enumerate()
    {
        legend(
            block,
            index as f32 * 116.0,
            235.5,
            &format!("{label} ({count})"),
            color,
        )?;
    }
    Ok(())
}

fn stacked_bar(
    block: &mut PageBlock<'_>,
    [left, top, width]: [f32; 3],
    max: usize,
    segments: impl IntoIterator<Item = (usize, [u8; 3])>,
) -> io::Result<()> {
    block.clipped_card([left, top, width, BAR_HEIGHT], 2.5, |block| {
        block.rect([left, top, width, BAR_HEIGHT], TRACK)?;
        let mut start = 0;
        let scale = width / max.max(1) as f32;
        for (count, color) in segments {
            if count > 0 {
                block.rect(
                    [
                        left + start as f32 * scale,
                        top,
                        count as f32 * scale,
                        BAR_HEIGHT,
                    ],
                    color,
                )?;
                start += count;
            }
        }
        Ok(())
    })
}

fn legend(
    block: &mut PageBlock<'_>,
    x: f32,
    y: f32,
    label: &str,
    color: [u8; 3],
) -> io::Result<()> {
    block.card([x, y, 8.0, 8.0], 2.0, color, color, 0.0)?;
    block.label(
        [x + 11.0, y + 7.5],
        WIDTH - x - 11.0,
        Style::new(Font::Regular, 8.2, MUTED),
        label,
    )
}

pub(super) fn pill(
    block: &mut PageBlock<'_>,
    x: f32,
    baseline: f32,
    maximum: f32,
    style: Style,
    label: &str,
    fill: [u8; 3],
) -> io::Result<f32> {
    let padding = (style.size * 0.65).max(4.0);
    let width = (block.text_width(style, label) + 2.0 * padding).min(maximum);
    let height = style.size * 1.45;
    block.card(
        [x, baseline - height + 0.3 * style.size, width, height],
        height / 2.0,
        fill,
        fill,
        0.0,
    )?;
    block.label(
        [x + padding, baseline],
        width - 2.0 * padding + 0.1,
        style,
        label,
    )?;
    Ok(width)
}
