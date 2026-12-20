//! Category and wildcard filtering for the snippet library.

use std::{collections::BTreeMap, fmt};

use crate::{java_pattern::Pattern, snippets::Snippet};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) enum Category {
    #[default]
    All,
    Named(String),
}

impl fmt::Display for Category {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::All => "All categories",
            Self::Named(name) => name,
        })
    }
}

impl Category {
    pub(super) fn choices(entries: &[Snippet]) -> Vec<Self> {
        let mut categories = BTreeMap::new();
        for entry in entries.iter().filter(|entry| !entry.category().is_empty()) {
            categories
                .entry(entry.category().to_lowercase())
                .or_insert_with(|| entry.category().to_owned());
        }
        std::iter::once(Self::All)
            .chain(categories.into_values().map(Self::Named))
            .collect()
    }

    pub(super) fn reconcile(&mut self, entries: &[Snippet]) {
        if let Self::Named(name) = self {
            let folded = name.to_lowercase();
            *self = entries
                .iter()
                .find(|entry| entry.category().to_lowercase() == folded)
                .map_or(Self::All, |entry| Self::Named(entry.category().to_owned()));
        }
    }

    pub(super) fn matches(&self, category: &str) -> bool {
        match self {
            Self::All => true,
            Self::Named(name) => category.to_lowercase() == name.to_lowercase(),
        }
    }
}

pub(super) enum Query {
    Literal(String),
    Glob(Option<Pattern>),
}

impl Query {
    pub(super) fn new(query: &str) -> Self {
        let query = query.trim().to_lowercase();
        if !query.contains('*') {
            return Self::Literal(query);
        }

        // The Java library wraps its wildcard expression in a full-field match.
        // Use the existing bounded Java matcher for its escapes and line endings.
        let mut expression = String::from(r"\A.*");
        for character in query.chars() {
            match character {
                '*' => expression.push_str(".*"),
                '?' => expression.push('.'),
                '.' | '(' | ')' | '[' | ']' | '{' | '}' | '+' | '^' | '$' | '|' => {
                    expression.push('\\');
                    expression.push(character);
                }
                _ => expression.push(character),
            }
        }
        expression.push_str(r".*\z");
        Self::Glob(Pattern::java(&expression, false, 256 * 1024, 64).ok())
    }

    pub(super) fn matches(&self, value: &str) -> bool {
        match self {
            Self::Literal(query) => query.is_empty() || value.to_lowercase().contains(query),
            Self::Glob(pattern) => pattern
                .as_ref()
                .is_some_and(|pattern| pattern.is_match(&value.to_lowercase())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_search_matches_the_java_library_reference() {
        for (query, value, expected) in [
            ("BASH*back?p", "nightly bash DB backup task", true),
            ("BASH*back?p", "bash restore test", false),
            ("*[a+b].conf*", "copy [a+b].conf", true),
            ("*[a+b].conf*", "copy ab.conf", false),
            ("*部署?*", "Deploy 部署🧪 command", true),
            ("*line*", "first\nline", false),
            ("*line*", "first\rline", false),
            ("*line*", "first\u{85}line", false),
            ("*line*", "first\u{2028}line", false),
            ("*line*", "first\u{2029}line", false),
            ("plain?", "find plain? text", true),
            ("plain?", "find plainA text", false),
            ("*", "", true),
            (r"*\d*", "file1", true),
            (r"*\d*", r"file\d", false),
        ] {
            assert_eq!(
                Query::new(query).matches(value),
                expected,
                "{query:?} {value:?}"
            );
        }
    }
}
