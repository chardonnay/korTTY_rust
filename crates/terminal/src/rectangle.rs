use vte::Params;

use crate::{Cell, CharacterSet, Model, Style, TerminalProfile};

#[derive(Clone, Copy)]
pub(crate) struct Rectangle {
    pub(crate) top: usize,
    pub(crate) left: usize,
    pub(crate) bottom: usize,
    pub(crate) right: usize,
}

impl Model {
    pub(crate) fn horizontal_bounds(&self, column: usize) -> (usize, usize) {
        if (self.scroll_left..=self.scroll_right).contains(&column) {
            (self.scroll_left, self.scroll_right)
        } else {
            (0, self.columns - 1)
        }
    }

    pub(crate) fn set_horizontal_margins(&mut self, enabled: bool) {
        self.horizontal_margins = enabled;
        if !enabled {
            self.scroll_left = 0;
            self.scroll_right = self.columns - 1;
        }
        self.screen_mut().wrap_pending = false;
    }

    pub(crate) fn set_horizontal_region(&mut self, left: usize, right: usize) {
        let left = left.min(self.columns - 1);
        let right = right.min(self.columns - 1);
        if left < right {
            self.scroll_left = left;
            self.scroll_right = right;
            self.address_cursor(0, 0);
        }
    }

    pub(crate) fn horizontal_index(&mut self, forward: bool) {
        let cursor = self.cursor();
        let edge = if forward {
            self.scroll_right
        } else {
            self.scroll_left
        };
        if cursor.column == edge {
            if (self.scroll_top..=self.scroll_bottom).contains(&cursor.row) {
                self.shift_columns_from(self.scroll_left, 1, forward);
            }
        } else if forward {
            self.move_columns(1);
        } else {
            let consume_wrap = self.auto_wrap
                && (self.reverse_wrap || self.extended_reverse_wrap)
                && self.screen().wrap_pending;
            let count = usize::from(!consume_wrap);
            if self.extended_reverse_wrap && self.auto_wrap {
                self.move_xterm_extended_reverse_wrap(count);
            } else {
                let left = if cursor.column < self.scroll_left {
                    0
                } else {
                    self.scroll_left
                };
                self.move_cursor_left_in_bounds(count, left, self.scroll_right);
            }
        }
    }

    pub(crate) fn edit_columns(&mut self, count: usize, delete: bool) {
        let cursor = self.cursor();
        if !(self.scroll_top..=self.scroll_bottom).contains(&cursor.row)
            || !(self.scroll_left..=self.scroll_right).contains(&cursor.column)
        {
            return;
        }
        self.shift_columns_from(cursor.column, count, delete);
    }

    fn shift_columns_from(&mut self, left: usize, count: usize, delete: bool) {
        let rectangle = Rectangle {
            top: self.scroll_top,
            left,
            bottom: self.scroll_bottom,
            right: self.scroll_right,
        };
        let style = Style {
            inverse: false,
            ..self.style.xterm_erase()
        };
        self.screen_mut()
            .edit_columns(rectangle, count, delete, style);
    }

    fn rectangular_position(&self, row: u16, column: u16) -> (usize, usize) {
        let (top, left) = if self.origin_mode {
            (self.scroll_top, self.scroll_left)
        } else {
            (0, 0)
        };
        (
            (top + usize::from(row.saturating_sub(1))).min(self.rows - 1),
            (left + usize::from(column.saturating_sub(1))).min(self.columns - 1),
        )
    }

    fn rectangle(&self, [top, left, bottom, right]: [u16; 4]) -> Option<Rectangle> {
        let (top, left) = self.rectangular_position(top, left);
        let (bottom, right) = self.rectangular_position(
            if bottom == 0 {
                self.rows as u16
            } else {
                bottom
            },
            if right == 0 {
                self.columns as u16
            } else {
                right
            },
        );
        (top <= bottom && left <= right).then_some(Rectangle {
            top,
            left,
            bottom,
            right,
        })
    }

    pub(crate) fn report_rectangular_rendition(&mut self, params: &Params) {
        let mut values = params.iter().map(|value| value[0]);
        let coordinates = std::array::from_fn(|_| values.next().unwrap_or(0));
        let mut shared = Style::default();
        if let Some(Rectangle {
            top,
            left,
            bottom,
            right,
        }) = self.xterm_rectangle_limits().xterm_rectangle(coordinates)
        {
            let mut styles = self
                .screen()
                .lines
                .range(top..=bottom)
                .flat_map(|line| &line.cells[left..=right])
                .map(|cell| cell.style.for_xterm_rendition_report());
            shared = styles.next().unwrap_or_default();
            for style in styles {
                shared.retain_common_rendition(style);
                if shared == Style::default() {
                    break;
                }
            }
        }
        let reply = format!("\x1b[{}", shared.sgr_status());
        self.reply(reply.as_bytes());
    }

    fn xterm_rectangle_limits(&self) -> Rectangle {
        if self.origin_mode {
            Rectangle {
                top: self.scroll_top,
                left: self.scroll_left,
                bottom: self.scroll_bottom,
                right: self.scroll_right,
            }
        } else {
            Rectangle {
                top: 0,
                left: 0,
                bottom: self.rows - 1,
                right: self.columns - 1,
            }
        }
    }

    pub(crate) fn edit_rectangle(&mut self, params: &Params, action: char, numeric_fields: u32) {
        let mut values = params.iter().map(|value| value[0]);
        let fill = if action == 'x' {
            values.next().unwrap_or(0)
        } else {
            0
        };
        let coordinates = std::array::from_fn(|_| values.next().unwrap_or(0));
        let xterm = self.profile == TerminalProfile::Xterm;
        let limits = xterm.then(|| self.xterm_rectangle_limits());
        let rectangle = match limits {
            Some(limits) => limits.xterm_rectangle(coordinates),
            None => self.rectangle(coordinates),
        };
        let Some(rectangle) = rectangle else {
            return;
        };
        match action {
            'x' => {
                let byte = match fill {
                    0 if xterm => b' ',
                    32..=126 | 160..=255 => fill as u8,
                    _ => return,
                };
                let slot = if byte >= 0x80 {
                    self.right_charset
                } else {
                    self.charset
                };
                let charset = self.charsets[slot];
                let ch = if xterm && matches!(charset, CharacterSet::Ascii) {
                    char::from(byte)
                } else {
                    charset.map(char::from(byte & 0x7f))
                };
                let cell = Cell {
                    text: ch.to_string(),
                    width: 1,
                    style: self.style,
                    hyperlink: None,
                    protected: self.protected,
                };
                self.screen_mut().fill_rectangle(rectangle, &cell);
            }
            'z' | '{' if xterm => {
                let style = self.style;
                self.screen_mut()
                    .erase_xterm_rectangle(rectangle, style, action == '{');
            }
            'z' | '{' => {
                for row in rectangle.top..=rectangle.bottom {
                    self.screen_mut().erase_line(
                        row,
                        rectangle.left,
                        rectangle.right + 1,
                        Style::default(),
                        action == '{',
                    );
                }
            }
            'v' => {
                let source_page = values.next().unwrap_or(0);
                let row = values.next().unwrap_or(0);
                let column = values.next().unwrap_or(0);
                let target_page = values.next().unwrap_or(0);
                if let Some(limits) = limits {
                    let (row, column) = limits.xterm_start(row, column);
                    let clipped = Rectangle {
                        right: rectangle.right.min(rectangle.left + limits.right - column),
                        bottom: rectangle.bottom.min(rectangle.top + limits.bottom - row),
                        ..rectangle
                    };
                    self.screen_mut().copy_rectangle(clipped, row, column, true);
                } else if source_page <= 1 && target_page <= 1 {
                    let (row, column) = self.rectangular_position(row, column);
                    self.screen_mut()
                        .copy_rectangle(rectangle, row, column, false);
                }
            }
            'r' | 't' => {
                let reverse = action == 't';
                let rectangle_only = self.rectangle_extent == 2;
                let columns = self.columns;
                // In Xterm, omitted attributes leave the rendition unchanged.
                let attributes = values
                    .enumerate()
                    .filter_map(|(index, value)| {
                        (!xterm || numeric_fields & (1 << (index + 4)) != 0).then_some(value)
                    })
                    .collect::<Vec<_>>();
                for row in rectangle.top..=rectangle.bottom {
                    let left = if rectangle_only || row == rectangle.top {
                        rectangle.left
                    } else {
                        0
                    };
                    let right = if rectangle_only || row == rectangle.bottom {
                        rectangle.right
                    } else {
                        columns - 1
                    };
                    let line = &mut self.screen_mut().lines[row];
                    let (left, right) = if xterm {
                        (left, right)
                    } else {
                        line.glyph_bounds(left, right)
                    };
                    for cell in &mut line.cells[left..=right] {
                        if xterm && cell.width == 1 && cell.text.is_empty() {
                            if !rectangle_only {
                                continue;
                            }
                            cell.text.push(' ');
                        }
                        apply_attributes(&mut cell.style, &attributes, reverse, xterm);
                    }
                }
            }
            _ => {}
        }
    }
}

impl Rectangle {
    fn xterm_start(self, row: u16, column: u16) -> (usize, usize) {
        (
            xterm_coordinate(row, self.top, self.top, self.bottom),
            xterm_coordinate(column, self.left, self.left, self.right),
        )
    }

    fn xterm_rectangle(self, [top, left, bottom, right]: [u16; 4]) -> Option<Self> {
        let (top, left) = self.xterm_start(top, left);
        let bottom = xterm_coordinate(bottom, self.bottom, self.top, self.bottom);
        let right = xterm_coordinate(right, self.right, self.left, self.right);
        (top <= bottom && left <= right).then_some(Self {
            top,
            left,
            bottom,
            right,
        })
    }
}

fn xterm_coordinate(value: u16, fallback: usize, first: usize, last: usize) -> usize {
    // Xterm adds the origin offset to the default coordinates as well.
    let position = if value == 0 {
        fallback
    } else {
        usize::from(value) - 1
    };
    (first + position).min(last)
}

fn apply_attributes(style: &mut Style, attributes: &[u16], reverse: bool, xterm: bool) {
    let before = style.bold;
    let attributes = if attributes.is_empty() && !xterm {
        &[0]
    } else {
        attributes
    };
    for &value in attributes {
        match value {
            0 => {
                style.bold = reverse && !style.bold;
                style.underline = reverse && !style.underline;
                style.blink = reverse && !style.blink;
                style.inverse = reverse && !style.inverse;
            }
            1 => style.bold = !reverse || !style.bold,
            4 => style.underline = !reverse || !style.underline,
            5 => style.blink = !reverse || !style.blink,
            7 => style.inverse = !reverse || !style.inverse,
            8 if xterm => style.hidden = !reverse || !style.hidden,
            22 if !reverse => style.bold = false,
            24 if !reverse => style.underline = false,
            25 if !reverse => style.blink = false,
            27 if !reverse => style.inverse = false,
            28 if xterm && !reverse => style.hidden = false,
            _ => {}
        }
    }
    if xterm && before != style.bold {
        // Xterm changes the bold bit without recomputing the color written with the cell.
        style.bold_foreground.get_or_insert(before);
    }
}
