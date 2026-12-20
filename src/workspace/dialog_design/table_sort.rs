//! Sort-column cycles and typed comparison shared by desktop tables.

use iced_runtime::accessibility as native;

pub(crate) struct SortColumns<Column>(Vec<(Column, bool)>);

impl<Column: Copy + Eq> SortColumns<Column> {
    pub(crate) fn empty() -> Self {
        Self(Vec::new())
    }

    pub(crate) fn descending(column: Column) -> Self {
        Self(vec![(column, true)])
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn select(&mut self, column: Column, additive: bool) {
        let current = self.0.iter().position(|&(key, _)| key == column);
        match (current, additive) {
            (Some(index), true) if self.0[index].1 => {
                self.0.remove(index);
            }
            (Some(index), true) => self.0[index].1 = true,
            (None, true) => self.0.push((column, false)),
            (Some(index), false) => {
                let descending = self.0[index].1;
                let only_column = self.0.len() == 1;
                self.0.clear();
                if !descending || !only_column {
                    self.0.push((column, !descending));
                }
            }
            (None, false) => {
                self.0.clear();
                self.0.push((column, false));
            }
        }
    }

    pub(crate) fn compare(
        &self,
        compare_column: impl Fn(Column) -> std::cmp::Ordering,
    ) -> std::cmp::Ordering {
        for &(column, descending) in &self.0 {
            let order = compare_column(column);
            if !order.is_eq() {
                return if descending { order.reverse() } else { order };
            }
        }
        std::cmp::Ordering::Equal
    }

    pub(crate) fn indicator(
        &self,
        column: Column,
        node: Option<&mut native::Node>,
    ) -> Option<String> {
        let index = self.0.iter().position(|&(key, _)| key == column)?;
        let descending = self.0[index].1;
        let direction = if descending {
            "Descending"
        } else {
            "Ascending"
        };
        let arrow = if descending { '▾' } else { '▴' };
        Some(if self.0.len() == 1 {
            if let Some(node) = node {
                node.set_description(direction);
            }
            arrow.to_string()
        } else {
            if let Some(node) = node {
                node.set_description(format!("{direction}, priority {}", index + 1));
            }
            format!("{arrow}{}", index + 1)
        })
    }
}
