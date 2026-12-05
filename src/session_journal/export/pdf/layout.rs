use std::io;

use crate::session_journal::export_branding::{PdfBranding, REPOSITORY_URL};

use super::document::{
    Color, Document, Font, Metadata, Orientation, PAGE_HEIGHT, PAGE_WIDTH, VectorStroke,
};
use super::layout_text::{fit, prose_lines, terminal_lines};

pub(crate) const MARGIN: f32 = 48.0;
pub(crate) const WIDTH: f32 = PAGE_WIDTH - 2.0 * MARGIN;
pub(super) const BODY_X: f32 = MARGIN + 52.0;
pub(super) const BODY_WIDTH: f32 = WIDTH - 52.0;
const TOP_INSET: f32 = 60.0;

const BOTTOM: f32 = 60.0;
const PARAGRAPH_LINE_GAP: f32 = 3.4;
const PANEL_SIZE: f32 = 8.6;
const PANEL_LEADING: f32 = PANEL_SIZE + 3.0;
const PANEL_PADDING: f32 = 6.0;

pub(super) const BLUE: Color = [0x0f, 0x62, 0xcc];
pub(crate) const MUTED: Color = [0x5e, 0x6e, 0x82];
pub(crate) const HEADING: Color = [0x1f, 0x29, 0x37];
pub(crate) const PROSE: Color = [0x37, 0x41, 0x51];
pub(super) const AMBER: Color = [0x9a, 0x67, 0x00];
pub(super) const WHITE: Color = [255; 3];

#[derive(Clone, Copy)]
pub(crate) struct Style {
    pub font: Font,
    pub size: f32,
    pub color: Color,
}

impl Style {
    pub(crate) const fn new(font: Font, size: f32, color: Color) -> Self {
        Self { font, size, color }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Panel {
    Input,
    Output,
}

impl Panel {
    fn colors(self) -> (Color, Color) {
        match self {
            Self::Input => ([0x11, 0x63, 0x29], [0xef, 0xf7, 0xef]),
            Self::Output => ([0x0a, 0x30, 0x69], [0xee, 0xf3, 0xfb]),
        }
    }

    fn text_style(self) -> Style {
        let (accent, _) = self.colors();
        let color = accent.map(|value| (f32::from(value) * 0.7) as u8);
        Style::new(Font::Mono, PANEL_SIZE, color)
    }
}

pub(crate) const REPORT_RULE: Color = [0xd4, 0xde, 0xea];

#[derive(Clone, Copy)]
pub(crate) enum PageStyle {
    Journal,
    Report,
    CompactChat,
    Activity,
}

impl PageStyle {
    fn insets(self) -> (f32, f32) {
        match self {
            Self::Journal => (TOP_INSET, BOTTOM),
            Self::Report | Self::CompactChat => (72.0, 62.0),
            Self::Activity => (48.0, 48.0),
        }
    }
}

pub(crate) struct Layout<'a> {
    pub(super) document: Document,
    pub(super) page: usize,
    pub(super) y: f32,
    cancelled: &'a dyn Fn() -> bool,
    style: PageStyle,
    headers: Vec<(usize, String, String)>,
    chapter_starts: Vec<usize>,
    chapter_bookmark: Option<usize>,
    batch_bookmark: Option<usize>,
    section_bookmark: Option<usize>,
    sections: Vec<(String, String, ContentsRow)>,
}

pub(crate) struct ContentsRow {
    page: usize,
    bottom: f32,
    height: f32,
    size: f32,
    leader: Option<f32>,
    margin: f32,
}

pub(crate) struct PageBlock<'a> {
    document: &'a mut Document,
    page: usize,
    top: f32,
}

impl PageBlock<'_> {
    pub(crate) fn text_width(&self, style: Style, value: &str) -> f32 {
        self.document.text_width(style.font, style.size, value)
    }

    pub(crate) fn icon(
        &mut self,
        [x, y]: [f32; 2],
        size: f32,
        path: &'static str,
        color: Color,
    ) -> io::Result<()> {
        self.document
            .icon(self.page, [MARGIN + x, self.top - y], size, path, color)
    }

    pub(crate) fn card(
        &mut self,
        bounds: [f32; 4],
        radius: f32,
        fill: Color,
        border: Color,
        width: f32,
    ) -> io::Result<()> {
        self.round_rect(
            bounds,
            radius,
            fill,
            VectorStroke {
                color: border,
                width,
                dash: None,
                round_caps: false,
            },
        )
    }

    pub(crate) fn rect(
        &mut self,
        [left, down, width, height]: [f32; 4],
        color: Color,
    ) -> io::Result<()> {
        self.document.fill_rect(
            self.page,
            [MARGIN + left, self.top - down - height, width, height],
            color,
        )
    }

    pub(crate) fn label(
        &mut self,
        [left, down]: [f32; 2],
        width: f32,
        style: Style,
        label: &str,
    ) -> io::Result<()> {
        let fitted = fit(self.document, style, width, label);
        self.document.draw_text(
            self.page,
            [MARGIN + left, self.top - down],
            style.font,
            style.size,
            style.color,
            &fitted,
        )
    }

    pub(crate) fn curve(&mut self, points: [[f32; 2]; 4], stroke: VectorStroke) -> io::Result<()> {
        self.document.curve(
            self.page,
            points.map(|[left, down]| [MARGIN + left, self.top - down]),
            stroke,
        )
    }

    pub(crate) fn round_rect(
        &mut self,
        [left, down, width, height]: [f32; 4],
        radius: f32,
        fill: Color,
        stroke: VectorStroke,
    ) -> io::Result<()> {
        self.document.round_rect(
            self.page,
            [MARGIN + left, self.top - down - height, width, height],
            radius,
            fill,
            stroke,
        )
    }

    pub(crate) fn clipped_card(
        &mut self,
        [x, y, w, h]: [f32; 4],
        radius: f32,
        draw: impl FnOnce(&mut Self) -> io::Result<()>,
    ) -> io::Result<()> {
        self.document.start_rounded_clip(
            self.page,
            [MARGIN + x, self.top - y - h, w, h],
            radius,
        )?;
        let result = draw(self);
        let restored = self.document.finish_clip(self.page);
        result.and(restored)
    }

    pub(crate) fn clipped(
        &mut self,
        [left, down, width, height]: [f32; 4],
        draw: impl FnOnce(&mut Self) -> io::Result<()>,
    ) -> io::Result<()> {
        self.document.start_clip(
            self.page,
            [MARGIN + left, self.top - down - height, width, height],
        )?;
        let result = draw(self);
        let restored = self.document.finish_clip(self.page);
        result.and(restored)
    }

    pub(crate) fn image(
        &mut self,
        image: usize,
        [left, down, width, height]: [f32; 4],
    ) -> io::Result<()> {
        self.document.draw_image(
            self.page,
            image,
            [MARGIN + left, self.top - down - height, width, height],
        )
    }
}

impl<'a> Layout<'a> {
    pub(crate) fn new(cancelled: &'a dyn Fn() -> bool) -> io::Result<Self> {
        Self::styled(cancelled, Orientation::Portrait, PageStyle::Journal)
    }

    pub(crate) fn styled(
        cancelled: &'a dyn Fn() -> bool,
        orientation: Orientation,
        style: PageStyle,
    ) -> io::Result<Self> {
        check_cancelled(cancelled)?;
        let mut document = Document::new()?;
        document.font_fallback = matches!(style, PageStyle::Report | PageStyle::CompactChat);
        let page = document.new_page(orientation)?;
        Ok(Self {
            document,
            page,
            y: orientation.size()[1] - style.insets().0,
            style,
            headers: Vec::new(),
            chapter_starts: Vec::new(),
            chapter_bookmark: None,
            batch_bookmark: None,
            section_bookmark: None,
            sections: Vec::new(),
            cancelled,
        })
    }

    pub(crate) fn new_page(&mut self) -> io::Result<()> {
        self.start_page(Orientation::Portrait)
    }

    pub(crate) fn start_page(&mut self, orientation: Orientation) -> io::Result<()> {
        self.check_cancelled()?;
        self.page = self.document.new_page(orientation)?;
        self.y = orientation.size()[1] - self.style.insets().0;
        Ok(())
    }

    pub(crate) fn ensure_portrait(&mut self) -> io::Result<()> {
        if matches!(self.document.orientation(self.page), Orientation::Landscape) {
            self.new_page()?;
        }
        Ok(())
    }

    pub(super) fn check_cancelled(&self) -> io::Result<()> {
        check_cancelled(self.cancelled)
    }

    pub(crate) fn advance(&mut self, distance: f32) {
        self.y -= distance;
    }

    pub(crate) fn at_page_top(&self) -> bool {
        self.y >= self.document.orientation(self.page).size()[1] - self.style.insets().0
    }

    pub(crate) fn available(&self) -> f32 {
        self.y - self.style.insets().1
    }

    pub(crate) fn continuation_header(&mut self, title: &str, date: &str) {
        self.headers
            .push((self.page, title.to_owned(), date.to_owned()));
    }

    pub(crate) fn ensure_space(&mut self, height: f32) -> io::Result<()> {
        if self.available() < height {
            self.new_page()?;
        }
        Ok(())
    }

    pub(crate) fn vector_block(&mut self, height: f32) -> io::Result<PageBlock<'_>> {
        self.check_cancelled()?;
        self.ensure_space(height)?;
        let top = self.y;
        self.y -= height;
        Ok(PageBlock {
            document: &mut self.document,
            page: self.page,
            top,
        })
    }

    pub(crate) fn page_block(&mut self) -> PageBlock<'_> {
        let top = self.document.orientation(self.page).size()[1];
        PageBlock {
            document: &mut self.document,
            page: self.page,
            top,
        }
    }

    pub(crate) fn embed_rgba(&mut self, image: &image::RgbaImage) -> io::Result<usize> {
        let mut rgb = Vec::with_capacity(image.as_raw().len() / 4 * 3);
        let mut alpha = Vec::with_capacity(image.as_raw().len() / 4);
        for &[r, g, b, a] in image.as_raw().as_chunks::<4>().0 {
            rgb.extend_from_slice(&[r, g, b]);
            alpha.push(a);
        }
        self.document
            .embed_image(image.width(), image.height(), &rgb, Some(&alpha))
    }

    pub(crate) fn wrap_code(&self, width: f32, style: Style, value: &str) -> Vec<String> {
        value
            .split('\n')
            .flat_map(|line| terminal_lines(&self.document, style, width, "", line))
            .collect()
    }

    pub(crate) fn wrap_text(&self, width: f32, style: Style, value: &str) -> Vec<String> {
        prose_lines(&self.document, style, width, value)
    }

    pub(super) fn text(&mut self, at: [f32; 2], style: Style, text: &str) -> io::Result<()> {
        self.document
            .draw_text(self.page, at, style.font, style.size, style.color, text)
    }

    pub(super) fn fitted(
        &mut self,
        at: [f32; 2],
        width: f32,
        style: Style,
        text: &str,
    ) -> io::Result<()> {
        let text = fit(&self.document, style, width, text);
        self.text(at, style, &text)
    }

    pub(crate) fn paragraph(
        &mut self,
        [x, width]: [f32; 2],
        style: Style,
        text: &str,
        trailing: f32,
    ) -> io::Result<()> {
        let leading = style.size + PARAGRAPH_LINE_GAP;
        for line in prose_lines(&self.document, style, width, text) {
            self.ensure_space(leading)?;
            self.text([x, self.y - style.size], style, &line)?;
            self.y -= leading;
        }
        self.y -= trailing;
        Ok(())
    }

    pub(super) fn divider(&mut self, label: &str) -> io::Result<()> {
        self.ensure_space(32.0)?;
        self.y -= 10.0;
        self.text(
            [MARGIN, self.y],
            Style::new(Font::Bold, 12.0, HEADING),
            label,
        )?;
        self.document.line(
            self.page,
            [MARGIN, self.y - 5.0],
            [MARGIN + WIDTH, self.y - 5.0],
            [0xd0, 0xd7, 0xde],
            0.8,
        )?;
        self.y -= 18.0;
        Ok(())
    }

    pub(super) fn excerpt_panel<'b>(
        &mut self,
        geometry: [f32; 2],
        panel: Panel,
        lines: impl Iterator<Item = (&'b str, &'b str)> + Clone,
    ) -> io::Result<()> {
        let style = panel.text_style();
        let width = geometry[1] - 2.0 * PANEL_PADDING - 4.0;
        let (top, bottom) = self.style.insets();
        let page_height = PAGE_HEIGHT - top - bottom;
        let mut rows = Vec::new();
        // Keep ordinary journal excerpts together. Large transcripts still stream over as many pages as needed.
        for (prefix, value) in lines.clone() {
            for (index, line) in value.split('\n').enumerate() {
                self.check_cancelled()?;
                let prefix = if index == 0 { prefix } else { "" };
                for text in terminal_lines(&self.document, style, width, prefix, line) {
                    rows.push((text, style));
                    if rows.len() as f32 * PANEL_LEADING + 2.0 * PANEL_PADDING + 4.0 > page_height {
                        return self.panel(geometry, panel, lines);
                    }
                }
            }
        }
        if !rows.is_empty() {
            self.ensure_space(rows.len() as f32 * PANEL_LEADING + 2.0 * PANEL_PADDING + 4.0)?;
            self.panel_chunk(geometry, panel, &rows)?;
        }
        Ok(())
    }

    pub(crate) fn panel<'b>(
        &mut self,
        geometry: [f32; 2],
        panel: Panel,
        lines: impl IntoIterator<Item = (&'b str, &'b str)>,
    ) -> io::Result<()> {
        let width = geometry[1] - 2.0 * PANEL_PADDING - 4.0;
        let mut chunk = Vec::new();
        let mut fit = 0;
        for (prefix, value) in lines {
            let style = panel.text_style();
            for (index, line) in value.split('\n').enumerate() {
                self.check_cancelled()?;
                let prefix = if index == 0 { prefix } else { "" };
                for line in terminal_lines(&self.document, style, width, prefix, line) {
                    if chunk.is_empty() {
                        self.ensure_space(2.0 * (PANEL_LEADING + PANEL_PADDING))?;
                        fit = ((self.available() - 2.0 * PANEL_PADDING) / PANEL_LEADING).floor()
                            as usize;
                    }
                    chunk.push((line, style));
                    if chunk.len() == fit {
                        self.panel_chunk(geometry, panel, &chunk)?;
                        chunk.clear();
                    }
                }
            }
        }
        if !chunk.is_empty() {
            self.panel_chunk(geometry, panel, &chunk)?;
        }
        Ok(())
    }

    fn panel_chunk(
        &mut self,
        [x, width]: [f32; 2],
        panel: Panel,
        lines: &[(String, Style)],
    ) -> io::Result<()> {
        let (accent, background) = panel.colors();
        let height = lines.len() as f32 * PANEL_LEADING + 2.0 * PANEL_PADDING;
        self.document
            .fill_rect(self.page, [x, self.y - height, width, height], background)?;
        self.document
            .fill_rect(self.page, [x, self.y - height, 3.0, height], accent)?;
        let mut baseline = self.y - PANEL_PADDING - PANEL_SIZE;
        for (line, style) in lines {
            self.text([x + PANEL_PADDING + 4.0, baseline], *style, line)?;
            baseline -= PANEL_LEADING;
        }
        self.y -= height + 4.0;
        Ok(())
    }

    pub(crate) fn begin_chapter(&mut self, title: &str) -> io::Result<()> {
        self.chapter_starts.push(self.page);
        let chapter = self
            .document
            .bookmark(self.page, PAGE_HEIGHT, title, self.batch_bookmark)?;
        self.chapter_bookmark = Some(chapter);
        if self.batch_bookmark.is_none() {
            self.document
                .bookmark(self.page, PAGE_HEIGHT, "Overview", Some(chapter))?;
        }
        Ok(())
    }

    pub(crate) fn card_bookmark(&mut self, title: &str) -> io::Result<()> {
        if let Some(parent) = self.section_bookmark {
            self.document
                .bookmark(self.page, self.y, title, Some(parent))?;
        }
        Ok(())
    }

    pub(crate) fn bookmark(&mut self, title: &str) -> io::Result<()> {
        self.document
            .bookmark(self.page, self.y, title, self.chapter_bookmark)
            .map(|_| ())
    }

    pub(crate) fn section_row(&mut self, key: &str, title: &str, height: f32) -> io::Result<()> {
        let row = self.index_row(title, height, 9.6, true)?;
        self.sections.push((key.to_owned(), title.to_owned(), row));
        Ok(())
    }

    pub(crate) fn enter_section(&mut self, title: &str) -> io::Result<()> {
        if let Some(index) = self.sections.iter().position(|(name, _, _)| name == title) {
            let (_, label, row) = self.sections.remove(index);
            self.link_contents_row(row)?;
            if self.batch_bookmark.is_none() {
                self.section_bookmark = Some(self.document.bookmark(
                    self.page,
                    self.y + 6.0,
                    &label,
                    self.chapter_bookmark,
                )?);
            }
        }
        Ok(())
    }

    pub(crate) fn begin_batch_index(&mut self, title: &str) -> io::Result<()> {
        self.batch_bookmark = Some(
            self.document
                .bookmark(self.page, PAGE_HEIGHT, title, None)?,
        );
        self.y = 622.0;
        Ok(())
    }

    pub(crate) fn batch_index_row(
        &mut self,
        title: &str,
        style: Style,
        indent: f32,
    ) -> io::Result<ContentsRow> {
        self.check_cancelled()?;
        if self.y < 80.0 {
            self.new_page()?;
            self.y = 770.0;
        }
        let margin = 56.0;
        let width = PAGE_WIDTH - 2.0 * margin;
        self.fitted([margin + indent, self.y], width - 50.0, style, title)?;
        let row = ContentsRow {
            page: self.page,
            bottom: self.y - 4.0,
            height: 18.0,
            size: style.size,
            margin,
            leader: None,
        };
        self.advance(18.0);
        Ok(row)
    }

    pub(crate) fn finish_batch_index(&mut self, rows: usize) -> io::Result<()> {
        // PDFBox reserves 30 rows on the first cover and 38 on each continuation.
        let pages = 1 + rows.saturating_sub(30).div_ceil(38);
        while self.page + 1 < pages {
            self.new_page()?;
        }
        Ok(())
    }

    fn index_row(
        &mut self,
        title: &str,
        height: f32,
        size: f32,
        dotted: bool,
    ) -> io::Result<ContentsRow> {
        self.check_cancelled()?;
        self.ensure_space(height)?;
        self.y -= height;
        let style = Style::new(Font::Regular, size, HEADING);
        let text = fit(&self.document, style, WIDTH - 70.0, title);
        self.text([MARGIN, self.y + 4.0], style, &text)?;
        Ok(ContentsRow {
            page: self.page,
            bottom: self.y,
            height,
            size,
            margin: MARGIN,
            leader: dotted
                .then(|| MARGIN + self.document.text_width(style.font, size, &text) + 6.0),
        })
    }

    pub(crate) fn link_contents_row(&mut self, row: ContentsRow) -> io::Result<()> {
        let start = self
            .chapter_starts
            .iter()
            .copied()
            .rev()
            .find(|start| *start <= row.page)
            .unwrap_or(0);
        let number = (self.page - start + 1).to_string();
        let width = self.document.text_width(Font::Regular, row.size, &number);
        self.document.draw_text(
            row.page,
            [PAGE_WIDTH - row.margin - width, row.bottom + 4.0],
            Font::Regular,
            row.size,
            MUTED,
            &number,
        )?;
        if let Some(left) = row.leader {
            let y = row.bottom + 5.0;
            let right = PAGE_WIDTH - row.margin - width - 6.0;
            self.document.curve(
                row.page,
                [[left, y], [left, y], [right, y], [right, y]],
                VectorStroke {
                    color: [0x94, 0xa3, 0xb8],
                    width: 0.9,
                    dash: Some([0.8, 2.6]),
                    round_caps: false,
                },
            )?;
        }
        self.document.link_page(
            row.page,
            [
                row.margin,
                row.bottom,
                PAGE_WIDTH - 2.0 * row.margin,
                row.height,
            ],
            self.page,
            if row.leader.is_none() {
                PAGE_HEIGHT
            } else {
                self.y + 6.0
            },
        )
    }

    /// Fit wide 2x rasters to a landscape page and continue tall ones on portrait pages.
    pub(crate) fn report_image(
        &mut self,
        image: &image::RgbImage,
        title: &str,
        notice: Option<&str>,
        style: Style,
    ) -> io::Result<()> {
        let (width, height) = image.dimensions();
        if width == 0 || height == 0 {
            return Ok(());
        }
        let heading_height = if notice.is_some() { 74.0 } else { 48.0 };
        let (top, bottom) = self.style.insets();
        let portrait_height = PAGE_HEIGHT - top - bottom - heading_height;
        // Report diagrams are rasterized at 2 pixels per diagram unit.
        let max_scale = 1.25 / 2.0_f32;
        let width_scale = max_scale.min(WIDTH / width as f32);
        let portrait_fit = width_scale.min(portrait_height / height as f32);
        let landscape_width = PAGE_HEIGHT - 2.0 * MARGIN;
        let landscape_height = PAGE_WIDTH - top - bottom - heading_height;
        let landscape_fit = max_scale
            .min(landscape_width / width as f32)
            .min(landscape_height / height as f32);
        let strip = (portrait_height / width_scale).floor().max(1.0) as u32;
        let landscape = landscape_fit > 1.15 * portrait_fit;
        let (scale, rows, content_width) = if landscape {
            (landscape_fit, height, landscape_width)
        } else if height as f32 > 1.6 * width as f32
            && portrait_fit < 0.25
            && height.div_ceil(strip) <= 8
        {
            (width_scale, strip, WIDTH)
        } else {
            (portrait_fit, height, WIDTH)
        };
        let draw_width = width as f32 * scale;
        let x = MARGIN + (content_width - draw_width) / 2.0;
        let stride = width as usize * 3;
        for start in (0..height).step_by(rows as usize) {
            self.check_cancelled()?;
            let end = start.saturating_add(rows).min(height);
            let slice_height = (end - start) as f32 * scale;
            self.start_page(if landscape {
                Orientation::Landscape
            } else {
                Orientation::Portrait
            })?;
            if start == 0 {
                self.enter_section("Diagram")?;
            }
            let pages = height.div_ceil(rows);
            let heading = if pages == 1 {
                title.to_owned()
            } else {
                format!("{title} (part {} of {pages})", start / rows + 1)
            };
            let mut section = self.vector_block(heading_height + 4.0)?;
            section.label([0.0, 15.0], content_width, style, &heading)?;
            section.rect([0.0, 23.0, content_width, 0.8], REPORT_RULE)?;
            section.label(
                [0.0, 42.0],
                content_width,
                Style::new(Font::Regular, 9.4, MUTED),
                "Logical structure",
            )?;
            if start == 0
                && let Some(text) = notice
            {
                section.label(
                    [0.0, 58.0],
                    content_width,
                    Style::new(Font::Regular, 8.6, [0x92, 0x40, 0x0e]),
                    text,
                )?;
            }
            let pixels = &image.as_raw()[start as usize * stride..end as usize * stride];
            let index = self
                .document
                .embed_image(width, end - start, pixels, None)?;
            self.document.draw_image(
                self.page,
                index,
                [x, self.y - slice_height, draw_width, slice_height],
            )?;
            self.y -= slice_height + 10.0;
        }
        Ok(())
    }

    pub(crate) fn finish(self, branding: &PdfBranding) -> io::Result<Vec<u8>> {
        self.finish_with_metadata(branding, None)
    }

    pub(crate) fn finish_with_metadata(
        mut self,
        branding: &PdfBranding,
        metadata: Option<Metadata<'_>>,
    ) -> io::Result<Vec<u8>> {
        let total = self.document.page_count();
        let (footer, rule) = match self.style {
            PageStyle::Activity => return self.document.finish_with_metadata(metadata),
            PageStyle::Journal => (
                Style::new(Font::Regular, 8.4, [0x9c, 0xa3, 0xaf]),
                [0xe5, 0xe7, 0xeb],
            ),
            PageStyle::Report => (Style::new(Font::Regular, 8.6, MUTED), REPORT_RULE),
            PageStyle::CompactChat => (
                Style::new(Font::Regular, 8.6, [0x60, 0x72, 0x89]),
                [0xd0, 0xd7, 0xde],
            ),
        };
        for page in 0..total {
            self.check_cancelled()?;
            self.page = page;
            let [page_width, page_height] = self.document.orientation(page).size();
            let margin = if self
                .chapter_starts
                .first()
                .is_some_and(|first| page < *first)
            {
                56.0
            } else {
                MARGIN
            };
            let content_width = page_width - 2.0 * margin;
            if let Some((start, title, date)) = self.headers.iter().rev().find(|h| h.0 <= page)
                && page > *start
            {
                let header = Style::new(Font::Regular, 8.8, footer.color);
                let date_width = self.document.text_width(header.font, header.size, date);
                let title = fit(
                    &self.document,
                    header,
                    content_width - date_width - 16.0,
                    title,
                );
                self.document.draw_text(
                    page,
                    [margin, page_height - 28.0],
                    header.font,
                    header.size,
                    header.color,
                    &title,
                )?;
                self.document.draw_text(
                    page,
                    [page_width - margin - date_width, page_height - 28.0],
                    header.font,
                    header.size,
                    header.color,
                    date,
                )?;
                self.document.line(
                    page,
                    [margin, page_height - 34.0],
                    [page_width - margin, page_height - 34.0],
                    rule,
                    0.7,
                )?;
            }
            self.watermark(branding)?;
            self.document.line(
                page,
                [margin, 42.0],
                [margin + content_width, 42.0],
                rule,
                0.7,
            )?;
            let label = if matches!(self.style, PageStyle::Journal) {
                format!("{} / {total}", page + 1)
            } else if self.chapter_starts.is_empty() {
                format!("Page {} of {total}", page + 1)
            } else {
                let index = self.chapter_starts.partition_point(|start| *start <= page);
                if index == 0 {
                    String::new()
                } else {
                    let start = self.chapter_starts[index - 1];
                    let end = self.chapter_starts.get(index).copied().unwrap_or(total);
                    format!("Page {} of {}", page - start + 1, end - start)
                }
            };
            let label_width = self.document.text_width(footer.font, footer.size, &label);
            let footer_width = content_width - label_width - 12.0;
            self.text([margin + content_width - label_width, 28.0], footer, &label)?;
            if let Some(brand) = &branding.footer {
                self.fitted([margin, 28.0], footer_width, footer, &brand.text)?;
                if brand.repository_link
                    && let Some(prefix) = brand.text.strip_suffix(REPOSITORY_URL)
                    && self
                        .document
                        .text_width(footer.font, footer.size, &brand.text)
                        <= footer_width
                {
                    let start = self.document.text_width(footer.font, footer.size, prefix);
                    let width = self
                        .document
                        .text_width(footer.font, footer.size, REPOSITORY_URL);
                    self.document
                        .footer_uri(page, [margin + start, 24.0, width, footer.size + 4.0])?;
                }
            }
        }
        self.check_cancelled()?;
        self.document.finish_with_metadata(metadata)
    }

    fn watermark(&mut self, branding: &PdfBranding) -> io::Result<()> {
        let Some(watermark) = &branding.watermark else {
            return Ok(());
        };
        const ANGLE: f32 = 38.0;
        const OPACITY: f32 = 0.08;
        let mut style = Style::new(Font::Bold, 26.0, watermark.color);
        let width = self.document.orientation(self.page).size()[0] - 120.0;
        while style.size > 14.0
            && self
                .document
                .text_width(style.font, style.size, &watermark.brand.text)
                > width
        {
            style.size -= 1.0;
        }
        let title = fit(&self.document, style, width, &watermark.brand.text);
        self.watermark_line(style, &title, 0.0, [ANGLE, OPACITY])?;
        if watermark.brand.repository_link {
            let url_style = Style::new(Font::Regular, style.size * 0.45, style.color);
            self.watermark_line(url_style, REPOSITORY_URL, -style.size, [ANGLE, OPACITY])?;
        }
        Ok(())
    }

    fn watermark_line(
        &mut self,
        style: Style,
        text: &str,
        y: f32,
        [angle, opacity]: [f32; 2],
    ) -> io::Result<()> {
        let (sin, cos) = angle.to_radians().sin_cos();
        let x = -self.document.text_width(style.font, style.size, text) / 2.0;
        let [width, height] = self.document.orientation(self.page).size();
        self.document.draw_rotated_text(
            self.page,
            [
                width / 2.0 + x * cos - y * sin,
                height / 2.0 + x * sin + y * cos,
            ],
            style.font,
            style.size,
            style.color,
            text,
            [angle, opacity],
        )
    }
}

pub(super) fn check_cancelled(cancelled: &dyn Fn() -> bool) -> io::Result<()> {
    if cancelled() {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Journal export cancelled",
        ))
    } else {
        Ok(())
    }
}
