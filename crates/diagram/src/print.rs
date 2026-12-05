//! Printed logical flowcharts use the dimensions and light palette of the Java report.
use std::{fmt::Write as _, sync::Arc};

use crate::{
    Arrowheads, Diagram, EdgeStyle, NodeShape, NodeTone, PngError, Point, Scene, SceneEdge,
    svg::write_text,
};
use resvg::{tiny_skia, usvg};

impl Diagram {
    /// Rasterizes a logical flowchart at the PDF writer's two pixels per diagram unit.
    pub fn print_png(&self, fonts: Arc<usvg::fontdb::Database>) -> Result<Vec<u8>, PngError> {
        let scene = self.graph_layout(true);
        // JavaFX measures a single line of 16 pt Arial at 17.875 diagram units.
        // Convert the integer rank grid back to that fractional line height.
        let step = scene
            .nodes
            .first()
            .map_or(82, |node| node.bounds.height + 40) as f32;
        let y_scale = (step - 0.125) / step;
        let width = scene.bounds.width as f32;
        let height = (scene.bounds.height - 16) as f32 * y_scale + 16.0;
        let (w, h) = ((width * 2.0).ceil() as u32, (height * 2.0).ceil() as u32);
        if w.max(h) > 16_384 || u64::from(w) * u64::from(h) > 16 * 1024 * 1024 {
            return Err(PngError::ImageTooLarge);
        }
        let mut svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" font-family="Noto Sans" font-size="16"><defs><linearGradient id="border"><stop stop-color="#f6d79a"/><stop offset="1" stop-color="#dda3ff"/></linearGradient><marker id="arrow" markerUnits="userSpaceOnUse" markerWidth="12" markerHeight="14" refX="11.5" refY="7" orient="auto-start-reverse"><path d="M0 0 L11.5 7 L0 14 Z"/></marker></defs><rect width="100%" height="100%" fill="white"/><g transform="translate(0 8) scale(1 {y_scale}) translate(0 -8)">"##
        );
        for edge in &scene.edges {
            edge_path(&mut svg, &scene, edge);
        }
        for edge in &scene.edges {
            if let Some(b) = edge.label_bounds {
                let _ = write!(
                    svg,
                    r#"<rect x="{}" y="{}" width="{}" height="{}" fill="white"/>"#,
                    b.x, b.y, b.width, b.height
                );
                labels(
                    &mut svg,
                    &edge.label_lines,
                    b.x + b.width / 2,
                    b.y + b.height / 2,
                );
            }
        }
        for n in &scene.nodes {
            let b = n.bounds;
            let (x, y, w, h) = (b.x, b.y, b.width, b.height);
            let (cx, cy) = (x + w / 2, y + h / 2);
            let (fill, stroke) = match n.tone {
                NodeTone::Neutral => ("white", "url(#border)"),
                NodeTone::Active => ("#eaf4ff", "#475569"),
                NodeTone::Success => ("#dcfce7", "#475569"),
                NodeTone::Failure => ("#fdecec", "#475569"),
                tone => crate::Theme::Light.node_colors(tone),
            };
            let _ = write!(svg, r#"<g fill="{fill}" stroke="{stroke}">"#);
            match n.shape {
                NodeShape::Decision => {
                    let _ = write!(
                        svg,
                        r#"<path d="M{cx} {y} L{} {cy} L{cx} {} L{x} {cy} Z"/>"#,
                        x + w,
                        y + h
                    );
                }
                _ => {
                    let rx = if n.shape == NodeShape::Terminal {
                        h / 2
                    } else {
                        0
                    };
                    let _ = write!(
                        svg,
                        r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}"/>"#
                    );
                }
            }
            svg.push_str("</g>");
            labels(&mut svg, &n.lines, cx, cy);
        }
        svg.push_str("</g></svg>");
        let options = usvg::Options {
            fontdb: fonts,
            ..Default::default()
        };
        let tree =
            usvg::Tree::from_str(&svg, &options).map_err(|e| PngError::Render(Box::new(e)))?;
        let mut raster = tiny_skia::Pixmap::new(w, h).ok_or(PngError::ImageTooLarge)?;
        raster.fill(tiny_skia::Color::WHITE);
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(2.0, 2.0),
            &mut raster.as_mut(),
        );
        raster
            .encode_png()
            .map_err(|e| PngError::Encode(Box::new(e)))
    }
}

fn labels(svg: &mut String, lines: &[String], x: i32, center: i32) {
    let y = center + 7 - (lines.len().saturating_sub(1) as i32 * 9);
    for (i, line) in lines.iter().enumerate() {
        let _ = write!(
            svg,
            r##"<text x="{x}" y="{}" text-anchor="middle" fill="#333">"##,
            y + i as i32 * 18
        );
        write_text(svg, line);
        svg.push_str("</text>");
    }
}

fn edge_path(svg: &mut String, scene: &Scene, edge: &SceneEdge) {
    let mut points = edge.points.clone();
    if points.len() < 2 {
        return;
    }
    // Fan the outgoing connectors across a shared side, leaving the central port
    // for the straight connection. The native router also supplies detours for cycles.
    if points.len() == 4 && points[1].y == points[2].y {
        let siblings = scene
            .edges
            .iter()
            .filter(|e| e.source == edge.source)
            .count() as i32;
        let width = scene
            .nodes
            .iter()
            .find(|n| n.id == edge.source)
            .map_or(152, |n| n.bounds.width);
        let offset = (points[2].x - points[0].x).signum() * (width - 20) / (siblings + 1);
        points[0].x += offset;
        points[1].x += offset;
    }
    let last = points.len() - 1;
    let (start, end) = match edge.arrowheads {
        Arrowheads::Both => (true, true),
        Arrowheads::Start => (true, false),
        Arrowheads::End => (false, true),
        Arrowheads::None => (false, false),
    };
    if end {
        points[last] = towards(points[last], points[last - 1], 4);
    }
    if start {
        points[0] = towards(points[0], points[1], 4);
    }
    let _ = write!(
        svg,
        r#"<path fill="none" stroke="black" d="M{} {}"#,
        points[0].x, points[0].y
    );
    for trio in points.windows(3) {
        let [a, b, c] = [trio[0], trio[1], trio[2]];
        let before = towards(b, a, 7);
        let after = towards(b, c, 7);
        let _ = write!(
            svg,
            " L{} {} Q{} {} {} {}",
            before.x, before.y, b.x, b.y, after.x, after.y
        );
    }
    let _ = write!(svg, " L{} {}\"", points[last].x, points[last].y);
    if end {
        svg.push_str(r#" marker-end="url(#arrow)""#);
    }
    if start {
        svg.push_str(r#" marker-start="url(#arrow)""#);
    }
    if edge.style == EdgeStyle::Dashed {
        svg.push_str(r#" stroke-dasharray="4 3""#);
    }
    svg.push_str("/>");
}

fn towards(p: Point, q: Point, n: i32) -> Point {
    Point {
        x: p.x + (q.x - p.x).clamp(-n, n),
        y: p.y + (q.y - p.y).clamp(-n, n),
    }
}
