//! Exports masked Swarm results to an explicitly selected new file.

use std::fmt;
use std::fmt::Write as _;
use std::io;
use std::io::Write as _;
use std::path::{Component, Path};

use crate::private_files::Directory;
use crate::session_journal::export_branding::PdfBranding;
use crate::session_journal::export_output::valid_component;
use crate::workspace::terminal_ai::conversation_pdf;

use super::{Queue, cell};

const MAX_EXPORT_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub enum Format {
    #[default]
    Markdown,
    Text,
    Pdf,
    CompactPdf,
}

impl Format {
    pub(crate) const ALL: [Self; 4] = [Self::Markdown, Self::Text, Self::Pdf, Self::CompactPdf];

    fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Text => "txt",
            Self::Pdf | Self::CompactPdf => "pdf",
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Markdown => "Markdown",
            Self::Text => "Plain text",
            Self::Pdf => "PDF report",
            Self::CompactPdf => "Compact PDF",
        })
    }
}

pub(crate) enum Report {
    Text(String),
    Conversation {
        title: String,
        profile: String,
        messages: Vec<ReportMessage>,
    },
}

pub(crate) struct ReportMessage {
    pub label: String,
    pub user: bool,
    pub body: String,
}

pub(crate) fn round(
    queue: &Queue,
    format: Format,
    comparison: Option<&str>,
) -> Result<Report, &'static str> {
    if !queue.complete() || queue.rows().iter().any(|row| row.target.private) {
        return Err("Only completed, non-private swarm rounds can be exported.");
    }
    if matches!(format, Format::Pdf | Format::CompactPdf) {
        let mut messages: Vec<_> = queue
            .rows()
            .iter()
            .map(|row| ReportMessage {
                label: "AI:".into(),
                user: false,
                body: format!(
                    "{} · {} · {}\n{}",
                    row.target.label,
                    row.status.label(),
                    row.detail,
                    row.transcript
                ),
            })
            .collect();
        if let Some(comparison) = comparison {
            messages.push(ReportMessage {
                label: "AI:".into(),
                user: false,
                body: format!("AI comparison\n{comparison}"),
            });
        }
        return Ok(Report::Conversation {
            title: "Swarm report".into(),
            profile: String::new(),
            messages,
        });
    }
    let mut report = if format == Format::Markdown {
        format!("# Swarm report\n\n{}", queue.report())
    } else {
        String::from("Swarm report\n")
    };
    for row in queue.rows() {
        if format == Format::Markdown {
            if row.transcript.is_empty() {
                continue;
            }
            let _ = writeln!(report, "\n## {}\n", cell(&row.target.label));
        } else {
            let _ = writeln!(report, "\n{} · {}", row.target.label, row.status.label());
            if !row.detail.is_empty() {
                let _ = writeln!(report, "{}", row.detail);
            }
        }
        append_body(&mut report, format, &row.transcript);
    }
    if let Some(comparison) = comparison {
        let heading = if format == Format::Markdown {
            "## AI comparison"
        } else {
            "AI comparison"
        };
        let _ = writeln!(report, "\n{heading}\n\n{comparison}");
    }
    Ok(Report::Text(report))
}

pub(crate) fn append_body(report: &mut String, format: Format, text: &str) {
    if text.is_empty() {
        return;
    }
    if format == Format::Markdown {
        for line in text.lines() {
            let _ = writeln!(report, "    {line}");
        }
        report.push('\n');
    } else {
        let _ = writeln!(report, "{text}\n");
    }
}

pub(crate) fn publish(
    path: &Path,
    format: Format,
    report: &Report,
    branding: &PdfBranding,
    check: impl Fn() -> io::Result<()>,
) -> io::Result<()> {
    publish_at(
        path,
        format,
        report,
        branding,
        jiff::Timestamp::now(),
        check,
    )
}

fn publish_at(
    path: &Path,
    format: Format,
    report: &Report,
    branding: &PdfBranding,
    created: jiff::Timestamp,
    check: impl Fn() -> io::Result<()>,
) -> io::Result<()> {
    let name = path.file_name().and_then(|name| name.to_str());
    let Some(name) = name.filter(|name| {
        path.is_absolute()
            && !path.components().any(|part| part == Component::ParentDir)
            && valid_component(name)
            && name.rsplit_once('.').is_some_and(|(stem, extension)| {
                !stem.is_empty() && extension.eq_ignore_ascii_case(format.extension())
            })
    }) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Choose an absolute report filename with the selected format extension.",
        ));
    };
    let source_len = match report {
        Report::Text(text) => text.len(),
        Report::Conversation {
            title,
            profile,
            messages,
        } => {
            title.len()
                + profile.len()
                + messages
                    .iter()
                    .map(|m| m.label.len() + m.body.len())
                    .sum::<usize>()
        }
    };
    if source_len > MAX_EXPORT_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "The swarm report exceeds its size limit.",
        ));
    }
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "The report directory is unavailable.",
        )
    })?;
    check()?;
    let pdf;
    let bytes = match report {
        Report::Conversation {
            title,
            profile,
            messages,
        } => {
            let messages: Vec<_> = messages
                .iter()
                .map(|m| conversation_pdf::Message {
                    label: &m.label,
                    user: m.user,
                    text: &m.body,
                    context: None,
                    reasoning: None,
                })
                .collect();
            pdf = conversation_pdf::render(
                title,
                profile,
                &messages,
                format == Format::CompactPdf,
                branding,
                created,
            )?;
            pdf.as_slice()
        }
        Report::Text(text) => text.as_bytes(),
    };
    if bytes.len() > MAX_EXPORT_BYTES {
        return Err(io::Error::other("The swarm report exceeds its size limit."));
    }
    Directory::open(parent, false)?.publish_checked(name, |file| file.write_all(bytes), check)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionId;
    use crate::snippets::tests::Profile;
    use crate::terminal_agent::swarm::{Key, Status, Target};

    #[test]
    #[ignore = "writes the sample Swarm report into the test scratch directory"]
    fn pdf_preview_swarm() {
        let targets = ["Staging east", "Staging west"]
            .into_iter()
            .enumerate()
            .map(|(i, label)| Target {
                key: Key::Live {
                    session: SessionId(i as u64 + 1),
                    stream: 1,
                },
                label: label.into(),
                private: false,
            })
            .collect();
        let mut queue = Queue::new(1, targets, 2).unwrap();
        for (ticket, result) in queue
            .reserve()
            .into_iter()
            .zip(["52 GiB available", "43 GiB available"])
        {
            assert!(queue.change(
                ticket,
                Status::Succeeded,
                "Capacity check completed",
                result
            ));
        }
        let report = round(
            &queue,
            Format::Pdf,
            Some("Both staging nodes have sufficient capacity for the next archive."),
        )
        .unwrap();
        for (format, name) in [
            (Format::Pdf, "preview-swarm.pdf"),
            (Format::CompactPdf, "preview-swarm-compact.pdf"),
        ] {
            publish_at(
                &std::env::temp_dir().join(name),
                format,
                &report,
                &Default::default(),
                "2026-12-05T08:12:00Z".parse().unwrap(),
                || Ok(()),
            )
            .unwrap();
        }
    }

    #[test]
    fn swarm_report_keeps_each_target_result_and_never_replaces_an_existing_file() {
        let profile = Profile::new();
        let path = profile.0.canonicalize().unwrap().join("swarm.md");
        let mut queue = Queue::new(
            1,
            vec![Target {
                key: Key::Live {
                    session: SessionId(1),
                    stream: 1,
                },
                label: "server | <tag>".into(),
                private: false,
            }],
            1,
        )
        .unwrap();
        let ticket = queue.reserve()[0];
        queue.change(
            ticket,
            Status::Succeeded,
            "Completed",
            "\n```\n# Output\n```",
        );
        let report = round(&queue, Format::Markdown, None).unwrap();
        let Report::Text(text) = &report else {
            panic!("expected Markdown");
        };
        assert!(text.contains("server \\| \\<tag\\>"));
        assert!(text.contains("    ```\n    # Output"));
        publish(
            &path,
            Format::Markdown,
            &report,
            &Default::default(),
            || Ok(()),
        )
        .unwrap();
        assert!(
            publish(
                &path,
                Format::Markdown,
                &Report::Text("replacement".into()),
                &Default::default(),
                || Ok(())
            )
            .is_err()
        );
        assert_eq!(std::fs::read_to_string(path).unwrap(), *text);
        let Report::Text(plain) = round(&queue, Format::Text, None).unwrap() else {
            panic!("expected plain text");
        };
        assert!(plain.contains("server | <tag> · Completed"));
        let pdf = profile.0.canonicalize().unwrap().join("swarm.pdf");
        publish(
            &pdf,
            Format::Pdf,
            &round(&queue, Format::Pdf, None).unwrap(),
            &Default::default(),
            || Ok(()),
        )
        .unwrap();
        assert!(std::fs::read(pdf).unwrap().starts_with(b"%PDF-"));
    }
}
