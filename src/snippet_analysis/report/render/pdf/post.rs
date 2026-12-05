//! Outcome banner, run metadata and finding status for the after-apply report.
use super::{ApplyRun, Font, HEADING, Item, Layout, Style, WIDTH, date};
use crate::session_journal::export::pdf::MUTED;
use crate::snippet_analysis::model::ApplyStatus;
use std::io;

pub(super) fn outcome(run: &ApplyRun) -> (&'static str, [u8; 3]) {
    match run.status {
        ApplyStatus::Accepted if run.partial.is_some() => ("Partially applied", [180, 83, 9]),
        ApplyStatus::Accepted => ("Accepted and applied", [21, 128, 61]),
        ApplyStatus::Rejected => ("Rejected, not applied", [185, 28, 28]),
        ApplyStatus::Proposed => ("Proposed, awaiting review", [29, 78, 216]),
    }
}

pub(super) fn status(run: &ApplyRun, id: &str) -> (&'static str, [u8; 3]) {
    match super::super::finding_status(run, id) {
        "applied" => ("Applied", [21, 128, 61]),
        "rejected" => ("Rejected", [185, 28, 28]),
        "proposed" => ("Proposed", [29, 78, 216]),
        "unconfirmed" => ("Unconfirmed", [107, 114, 128]),
        _ => ("Not selected", [107, 114, 128]),
    }
}

pub(super) fn tint(color: [u8; 3], white: f32) -> [u8; 3] {
    color.map(|v| (v as f32 * (1.0 - white) + 255.0 * white).round() as u8)
}

pub(super) fn result(pdf: &mut Layout<'_>, item: &Item, run: &ApplyRun) -> io::Result<()> {
    let (label, color) = outcome(run);
    let fill = tint(color, 0.9);
    let mut banner = pdf.vector_block(40.0)?;
    banner.card([0.0, 0.0, WIDTH, 32.0], 8.0, fill, color, 1.0)?;
    banner.card([10.0, 10.0, 12.0, 12.0], 6.0, color, color, 0.0)?;
    banner.label(
        [30.0, 20.5],
        WIDTH * 0.5,
        Style::new(Font::Bold, 12.0, color),
        label,
    )?;
    let count = item.record.apply_runs.len();
    let index = item.run_number(run.id);
    let stamp = format!("Apply run {index} of {count}  ·  {}", date(run.started_at));
    let small = Style::new(Font::Regular, 8.8, MUTED);
    let width = banner.text_width(small, &stamp).min(WIDTH * 0.45);
    banner.label([WIDTH - 12.0 - width, 20.0], width + 1.0, small, &stamp)?;
    let total = run
        .partial
        .map_or_else(|| run.selected.len(), |partial| partial.total_items);
    let usage = run.provenance.usage;
    let seconds = run.provenance.duration_millis / 1000;
    let duration = if run.provenance.duration_millis == 0 {
        "not reported".into()
    } else if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    };
    let mut fields = vec![
        ("Applied", date(run.started_at)),
        ("Profile", run.provenance.profile_name.clone()),
        ("Duration", duration),
        (
            "Tokens",
            if usage.total_tokens == 0 {
                "not reported".into()
            } else {
                format!(
                    "{} prompt / {} completion / {} total ({} cached)",
                    usage.prompt_tokens,
                    usage.completion_tokens,
                    usage.total_tokens,
                    usage.cached_prompt_tokens
                )
            },
        ),
        (
            "Retries",
            item.record
                .java_history
                .as_ref()
                .and_then(|history| history.apply_runs.iter().find(|saved| saved.id == run.id))
                .and_then(|saved| saved.details.as_ref()?.progress.as_ref())
                .map_or_else(
                    || "not recorded".into(),
                    |details| details.retries.to_string(),
                ),
        ),
    ];
    if total > 0 {
        fields.push((
            "Work items",
            run.partial.map_or_else(
                || format!("{} of {total}", run.reasons.len()),
                |partial| partial.progress(),
            ),
        ));
    }
    use crate::snippet_analysis::model::hardening::Requirement;
    for (key, script) in [("Script hardening", true), ("Input hardening", false)] {
        let labels: Vec<_> = run
            .selected
            .requirements
            .iter()
            .filter(|r| {
                matches!(
                    (r, script),
                    (Requirement::Hardening { .. }, true) | (Requirement::Input { .. }, false)
                )
            })
            .map(|r| r.label())
            .collect();
        fields.push((
            key,
            if labels.is_empty() {
                "None".into()
            } else {
                labels.join(", ")
            },
        ));
    }
    if let Some(decided) = run
        .decided_at
        .map(date)
        .filter(|at| *at != date(run.started_at))
    {
        fields.push(("Decided at", decided));
    }
    let body = Style::new(Font::Regular, 9.6, HEADING);
    for (index, (key, value)) in fields.iter().filter(|(_, v)| !v.is_empty()).enumerate() {
        for (n, line) in pdf.wrap_text(WIDTH - 162.0, body, value).iter().enumerate() {
            let mut row = pdf.vector_block(19.0)?;
            if index % 2 == 0 {
                row.rect([0.0, 0.0, WIDTH, 19.0], [248, 250, 252])?;
            }
            if n == 0 {
                row.label(
                    [8.0, 12.5],
                    138.0,
                    Style::new(Font::Regular, 9.0, MUTED),
                    key,
                )?;
            }
            row.label([150.0, 12.5], WIDTH - 162.0, body, line)?;
        }
    }
    let columns = [6.0, 68.0, WIDTH - 190.0, WIDTH - 114.0, WIDTH];
    let entries = item
        .record
        .analysis
        .improvements
        .iter()
        .map(|f| (f.id.as_str(), f.title.as_str(), f.severity.as_str()))
        .chain(
            item.record
                .analysis
                .dependencies
                .iter()
                .map(|d| (d.id.as_str(), d.name.as_str(), "")),
        );
    pdf.ensure_space(64.0)?;
    let mut heading = pdf.vector_block(24.0)?;
    heading.label(
        [0.0, 19.5],
        WIDTH,
        Style::new(Font::Bold, 11.0, HEADING),
        "Findings and their result",
    )?;
    let mut needs_header = true;
    for (index, (id, name, severity)) in entries.enumerate() {
        let (status, ink) = status(run, id);
        for (n, line) in pdf
            .wrap_text(columns[2] - columns[1] - 10.0, body, name)
            .iter()
            .enumerate()
        {
            if pdf.available() < 20.0 {
                pdf.new_page()?;
                needs_header = true;
            }
            if needs_header {
                pdf.ensure_space(40.0)?;
                let mut header = pdf.vector_block(20.0)?;
                header.rect([0.0, 0.0, WIDTH, 20.0], [241, 245, 249])?;
                for (i, label) in ["ID", "Title", "Severity", "Status"].iter().enumerate() {
                    header.label(
                        [columns[i], 13.5],
                        columns[i + 1] - columns[i] - 6.0,
                        Style::new(Font::Bold, 8.4, MUTED),
                        label,
                    )?;
                }
                needs_header = false;
            }
            let mut row = pdf.vector_block(20.0)?;
            if index % 2 == 1 {
                row.rect([0.0, 0.0, WIDTH, 20.0], [248, 250, 252])?;
            }
            row.rect([0.0, 19.5, WIDTH, 0.5], [226, 232, 240])?;
            row.label(
                [columns[1], 13.0],
                columns[2] - columns[1] - 6.0,
                body,
                line,
            )?;
            if n == 0 {
                row.label(
                    [columns[0], 13.0],
                    columns[1] - columns[0] - 6.0,
                    Style::new(Font::Mono, 8.4, MUTED),
                    id,
                )?;
                if !severity.is_empty() {
                    let level = super::super::severity(severity);
                    let (_, label, color) = super::cover::SEVERITIES
                        .iter()
                        .find(|s| s.0 == level)
                        .unwrap_or(&super::cover::SEVERITIES[4]);
                    let style = Style::new(Font::Bold, 6.8, [255; 3]);
                    super::cover::pill(
                        &mut row,
                        columns[2],
                        13.0,
                        columns[3] - columns[2] - 6.0,
                        style,
                        &label.to_uppercase(),
                        *color,
                    )?;
                }
                super::cover::pill(
                    &mut row,
                    columns[3],
                    13.0,
                    WIDTH - columns[3] - 6.0,
                    Style::new(Font::Bold, 7.6, ink),
                    status,
                    tint(ink, 0.86),
                )?;
            }
        }
    }
    Ok(())
}
