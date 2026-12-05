//! Saved native flowcharts are bound to the immutable analysis source.

use std::collections::HashMap;

use kortty_diagram::{
    Diagram, DiagramKind, Direction, MAX_NODES, MAX_SOURCE_BYTES, SourceRange, Theme, parse_mermaid,
};
use serde::{Deserialize, Serialize};

use crate::diagram_window::Chart;

use super::model::now_millis;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnalysisDiagram {
    pub(crate) mermaid: String,
    pub(crate) fallback: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) fallback_reason: Option<String>,
    generated_at: u64,
    references: Vec<CodeReference>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct CodeReference {
    node: usize,
    start_line: u32,
    end_line: u32,
}

impl AnalysisDiagram {
    pub(crate) const FALLBACK_NOTICE: &str =
        "AI diagram unavailable. Showing the locally generated flowchart.";

    pub(crate) fn capture(chart: &Chart, line_count: usize) -> Result<Self, String> {
        let mermaid = chart.diagram().to_mermaid();
        let references = chart
            .diagram()
            .nodes()
            .iter()
            .enumerate()
            .filter_map(|(index, node)| {
                let range = chart.source_range(node)?;
                (range.end() as usize <= line_count).then_some(CodeReference {
                    node: index,
                    start_line: range.start(),
                    end_line: range.end(),
                })
            })
            .collect();
        let saved = Self {
            mermaid,
            fallback: chart.is_fallback(),
            fallback_reason: chart.fallback_reason().map(str::to_owned),
            generated_at: now_millis(),
            references,
        };
        saved.restore(line_count)?;
        Ok(saved)
    }

    pub(in crate::snippet_analysis) fn from_java(
        input: &super::model::java_history::Diagram,
        source: &super::model::Source,
    ) -> Result<Self, String> {
        if input.type_id != "logical-structure" || input.mermaid.len() > MAX_SOURCE_BYTES {
            return Err("This historical diagram uses a different format.".into());
        }
        let diagram = parse_mermaid(&input.mermaid).map_err(|error| error.to_string())?;
        let mut references = Vec::new();
        if input.source_sha256 == source.sha256 && source.content.is_some() {
            for link in &input.code_references {
                let Some(node) = diagram
                    .nodes()
                    .iter()
                    .position(|node| node.id() == link.node_id)
                else {
                    continue;
                };
                if SourceRange::new(link.start_line, link.end_line)
                    .is_some_and(|range| range.end() as usize <= source.line_count)
                    && !references
                        .iter()
                        .any(|reference: &CodeReference| reference.node == node)
                {
                    references.push(CodeReference {
                        node,
                        start_line: link.start_line,
                        end_line: link.end_line,
                    });
                }
            }
        }
        let native = Self {
            mermaid: input.mermaid.clone(),
            fallback: input.fallback,
            fallback_reason: (!input.notice.is_empty()).then(|| input.notice.clone()),
            generated_at: input.generated_at,
            references,
        };
        native.validate(source.line_count)?;
        Ok(native)
    }

    pub(crate) fn parse(&self) -> Result<Diagram, String> {
        if self.mermaid.len() > MAX_SOURCE_BYTES
            || self.references.len() > MAX_NODES
            || self
                .fallback_reason
                .as_ref()
                .is_some_and(|reason| reason.len() > 4096)
        {
            return Err("The saved flowchart exceeds its size limit.".into());
        }
        let diagram = parse_mermaid(&self.mermaid).map_err(|error| error.to_string())?;
        if diagram.kind() != DiagramKind::Flowchart || diagram.edges().is_empty() {
            return Err("The saved diagram is not a connected flowchart.".into());
        }
        Ok(diagram)
    }

    pub(crate) fn chart(&self, line_count: usize, source_retained: bool) -> Result<Chart, String> {
        let (diagram, mut links) = self.restore(line_count)?;
        if !source_retained {
            links.clear();
        }
        Ok(Chart::stored(
            diagram,
            links,
            self.fallback,
            self.fallback_reason.clone(),
        ))
    }

    pub(crate) fn report_diagram(&self) -> Result<Diagram, String> {
        let mut diagram = self.parse()?;
        diagram.set_direction(Direction::TopToBottom);
        Ok(diagram)
    }

    pub(crate) fn report_png(&self) -> Result<Vec<u8>, String> {
        self.report_diagram()?
            .layout()
            .to_png(Theme::Light, 2)
            .map_err(|error| error.to_string())
    }

    pub(crate) fn pdf_png(&self) -> Result<Vec<u8>, String> {
        use resvg::usvg::fontdb::Database;
        use std::sync::{Arc, OnceLock};
        static FONTS: OnceLock<Arc<Database>> = OnceLock::new();
        let fonts = FONTS.get_or_init(|| {
            let mut db = Database::new();
            for bytes in [
                include_bytes!("../session_journal/export/pdf/fonts/NotoSans-Regular.ttf")
                    .as_slice(),
                include_bytes!("../session_journal/export/pdf/fonts/NotoSansSymbols2-Regular.ttf")
                    .as_slice(),
                include_bytes!("../session_journal/export/pdf/fonts/NotoEmoji-Variable.ttf")
                    .as_slice(),
            ] {
                db.load_font_data(bytes.to_vec());
            }
            // The installed fonts supply glyphs outside the bundled report faces.
            db.load_system_fonts();
            Arc::new(db)
        });
        self.report_diagram()?
            .print_png(Arc::clone(fonts))
            .map_err(|error| error.to_string())
    }

    pub(crate) fn validate(&self, line_count: usize) -> Result<(), String> {
        self.restore(line_count).map(|_| ())
    }

    fn restore(
        &self,
        line_count: usize,
    ) -> Result<(Diagram, HashMap<String, SourceRange>), String> {
        let diagram = self.parse()?;
        let mut links = HashMap::with_capacity(self.references.len());
        for link in &self.references {
            let range = SourceRange::new(link.start_line, link.end_line)
                .filter(|range| range.end() as usize <= line_count)
                .ok_or("The saved flowchart has an invalid source range.")?;
            let node = diagram
                .nodes()
                .get(link.node)
                .ok_or("The saved flowchart references an unknown node.")?;
            if links.insert(node.id().into(), range).is_some() {
                return Err("The saved flowchart contains duplicate source references.".into());
            }
        }
        Ok((diagram, links))
    }
}
