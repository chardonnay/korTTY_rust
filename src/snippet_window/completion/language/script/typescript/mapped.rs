//! Finite property sets for utility types and mapped object declarations.

use std::collections::HashSet;

use super::{
    Join, KeyDomain, MAX_LOOKUPS, Resolved, Token, Type, after_group, body_members, comma_groups,
    fields, identifier, index_signature, same_identifier, string_keys, tokenize,
};
use string_keys::Key;

#[derive(Clone, Eq, Hash, PartialEq)]
pub(super) struct PropertyKey<'source> {
    pub(super) name: Key<'source>,
    domain: KeyDomain,
}

impl<'source> PropertyKey<'source> {
    pub(super) fn string(name: Key<'source>) -> Self {
        Self {
            name,
            domain: KeyDomain::String,
        }
    }
}

pub(super) enum Filter<'source> {
    Pick(Vec<Key<'source>>),
    Omit(Vec<Key<'source>>),
}

impl Filter<'_> {
    pub(super) fn keeps(&self, field: &Key<'_>) -> bool {
        match self {
            Self::Pick(keys) => keys.iter().any(|key| key == field),
            Self::Omit(keys) => keys.iter().all(|key| key != field),
        }
    }
}

pub(super) fn supports(name: &str) -> bool {
    matches!(
        name,
        "Partial" | "Required" | "Readonly" | "Pick" | "Omit" | "Record"
    )
}

pub(super) fn utility<'tokens, 'source>(
    name: &str,
    arguments: Type<'tokens, 'source>,
    mut resolve: impl FnMut(Type<'tokens, 'source>) -> Option<Resolved<'tokens, 'source>>,
) -> Option<Resolved<'tokens, 'source>> {
    let mut parts = comma_groups(arguments.tokens, true);
    let first = arguments.with_tokens(parts.next()?);
    let second = parts.next();
    if matches!(name, "Partial" | "Required" | "Readonly") && second.is_none() {
        let base = resolve(first)?;
        return if name == "Readonly" {
            Some(with_readonly(base, true))
        } else {
            Some(base)
        };
    }
    if !matches!(name, "Pick" | "Omit" | "Record") {
        return None;
    }
    let second = arguments.with_tokens(second?);
    if parts.next().is_some() {
        return None;
    }
    if name == "Record" {
        return indexed_value(resolve(first)?, second);
    }
    let base = resolve(first)?;
    let keys = key_values(resolve(second)?)?
        .into_iter()
        .map(|key| key.name)
        .collect();
    let filter = match name {
        "Pick" => Filter::Pick(keys),
        _ => Filter::Omit(keys),
    };
    Some(Resolved::Filtered(Box::new(base), filter))
}

fn with_readonly<'tokens, 'source>(
    value: Resolved<'tokens, 'source>,
    readonly: bool,
) -> Resolved<'tokens, 'source> {
    match value {
        Resolved::Joined(join, parts) => Resolved::Joined(
            join,
            parts
                .into_iter()
                .map(|part| with_readonly(part, readonly))
                .collect(),
        ),
        Resolved::Sequence(sequence) => Resolved::Sequence(sequence.with_readonly(readonly)),
        value => value,
    }
}

pub(super) struct Declaration<'tokens, 'source> {
    domain: Type<'tokens, 'source>,
    item: Option<Type<'tokens, 'source>>,
    readonly: Option<bool>,
    remap: Remap<'source>,
}

enum Remap<'source> {
    Identity,
    Empty,
    Rename(Rename<'source>),
}

enum Rename<'source> {
    Literal(Key<'source>),
    Template {
        parts: Vec<(Key<'source>, KeyExpression)>,
        suffix: Key<'source>,
    },
    Expression(KeyExpression),
}

struct KeyExpression {
    domain: Option<KeyDomain>,
    transforms: Vec<Intrinsic>,
}

enum Intrinsic {
    Uppercase,
    Lowercase,
    Capitalize,
    Uncapitalize,
}

impl<'source> Remap<'source> {
    fn parse(
        key: &str,
        tokens: &[Token<'source>],
        shadowed: &impl Fn(&str) -> bool,
    ) -> Option<Self> {
        if let [expression] = tokens {
            if same_identifier(expression.text, key) {
                return Some(Self::Identity);
            }
            if expression.text == "never" {
                return Some(Self::Empty);
            }
            if let Some(literal) = string_keys::quoted(expression.text) {
                return Some(Self::Rename(Rename::Literal(literal)));
            }
            if let Some(literal) = expression.text.strip_prefix('`')?.strip_suffix('`') {
                return Rename::template(key, literal, shadowed).map(Self::Rename);
            }
        }
        let expression = KeyExpression::parse(key, tokens, shadowed)?;
        (!expression.transforms.is_empty()).then_some(Self::Rename(Rename::Expression(expression)))
    }
}

impl<'source> Rename<'source> {
    fn template(
        key: &str,
        mut literal: &'source str,
        shadowed: &impl Fn(&str) -> bool,
    ) -> Option<Self> {
        let mut parts = Vec::new();
        while let Some(start) = string_keys::interpolation(literal) {
            if parts.len() == MAX_LOOKUPS {
                return None;
            }
            let prefix = string_keys::template_fragment(&literal[..start])?;
            let (expression, rest) = literal[start + 2..].split_once('}')?;
            parts.push((
                prefix,
                KeyExpression::parse(key, &tokenize(expression), shadowed)?,
            ));
            literal = rest;
        }
        let suffix = string_keys::template_fragment(literal)?;
        Some(if parts.is_empty() {
            Self::Literal(suffix)
        } else {
            Self::Template { parts, suffix }
        })
    }

    fn name(&self, original: &PropertyKey<'source>) -> Option<Key<'source>> {
        const MAX_KEY_BYTES: usize = 4096;
        match self {
            Self::Literal(name) => Some(name.clone()),
            Self::Expression(expression) => {
                let name = expression.name(original)?;
                (name.storage_len() <= MAX_KEY_BYTES).then_some(name)
            }
            Self::Template { parts, suffix } => {
                let mut units = Vec::new();
                let mut size = suffix.storage_len();
                for (prefix, expression) in parts {
                    let value = expression.name(original)?;
                    size += prefix.storage_len() + value.storage_len();
                    if size > MAX_KEY_BYTES {
                        return None;
                    }
                    prefix.append_utf16(&mut units);
                    value.append_utf16(&mut units);
                }
                suffix.append_utf16(&mut units);
                Some(Key::from_utf16(units))
            }
        }
    }
}

impl KeyExpression {
    fn parse(
        key: &str,
        mut tokens: &[Token<'_>],
        shadowed: &impl Fn(&str) -> bool,
    ) -> Option<Self> {
        let mut transforms = Vec::new();
        while let [name, open, inner @ .., close] = tokens {
            if open.text != "<" || close.text != ">" {
                break;
            }
            let name = string_keys::identifier(name.text)?;
            let transform = match name.as_ref() {
                "Uppercase" => Intrinsic::Uppercase,
                "Lowercase" => Intrinsic::Lowercase,
                "Capitalize" => Intrinsic::Capitalize,
                "Uncapitalize" => Intrinsic::Uncapitalize,
                _ => return None,
            };
            if transforms.len() == MAX_LOOKUPS || same_identifier(&name, key) || shadowed(&name) {
                return None;
            }
            transforms.push(transform);
            tokens = inner;
        }
        let domain = if matches!(tokens, [token] if same_identifier(token.text, key)) {
            None
        } else {
            let is_key = |token: &Token<'_>| same_identifier(token.text, key);
            let constraint = match tokens {
                [parameter, operator, domain @ ..] if is_key(parameter) && operator.text == "&" => {
                    domain
                }
                [domain @ .., operator, parameter] if is_key(parameter) && operator.text == "&" => {
                    domain
                }
                _ => return None,
            };
            match constraint
                .iter()
                .map(|token| token.text)
                .collect::<Vec<_>>()
                .as_slice()
            {
                ["string"] => Some(KeyDomain::String),
                ["number"] => Some(KeyDomain::Number),
                ["(", "string", "|", "number", ")"] | ["(", "number", "|", "string", ")"] => None,
                _ => return None,
            }
        };
        Some(Self { domain, transforms })
    }

    fn name<'source>(&self, original: &PropertyKey<'source>) -> Option<Key<'source>> {
        if self.domain.is_some_and(|domain| domain != original.domain)
            || (!self.transforms.is_empty() && original.domain != KeyDomain::String)
        {
            return None;
        }
        let mut name = original.name.clone();
        for transform in self.transforms.iter().rev() {
            let first_only = matches!(transform, Intrinsic::Capitalize | Intrinsic::Uncapitalize);
            name = name.transform_text(first_only, |text| transform.apply(text));
        }
        Some(name)
    }
}

impl Intrinsic {
    fn apply(&self, name: &str) -> String {
        match self {
            Self::Uppercase => name.to_uppercase(),
            Self::Lowercase => name.to_lowercase(),
            Self::Capitalize | Self::Uncapitalize => {
                let Some(first) = name.chars().next() else {
                    return name.into();
                };
                let mut mapped = match self {
                    Self::Capitalize => first.to_uppercase().collect::<String>(),
                    _ => first.to_lowercase().collect(),
                };
                mapped.push_str(&name[first.len_utf8()..]);
                mapped
            }
        }
    }
}

pub(super) struct RenamedKey<'source> {
    pub(super) name: Key<'source>,
    pub(super) original: Key<'source>,
}

pub(super) fn declaration<'tokens, 'source>(
    body: &Type<'tokens, 'source>,
    shadowed: impl Fn(&str) -> bool,
) -> Option<Declaration<'tokens, 'source>> {
    let tokens = body.tokens;
    let (tokens, readonly) = match tokens {
        [sign, modifier, rest @ ..]
            if matches!(sign.text, "+" | "-") && modifier.text == "readonly" =>
        {
            (rest, Some(sign.text == "+"))
        }
        [modifier, rest @ ..] if modifier.text == "readonly" => (rest, Some(true)),
        _ => (tokens, None),
    };
    if tokens.first()?.text != "[" {
        return None;
    }
    let end = after_group(tokens, "[", "]")?;
    let [key, operator, domain @ ..] = &tokens[1..end - 1] else {
        return None;
    };
    if !identifier(key.text) || operator.text != "in" {
        return None;
    }
    let (domain, remap) = match domain.iter().skip(1).position(|token| token.text == "as") {
        Some(position) => {
            let (domain, clause) = domain.split_at(position + 1);
            (domain, Remap::parse(key.text, &clause[1..], &shadowed)?)
        }
        None => (domain, Remap::Identity),
    };
    let after = match &tokens[end..] {
        [sign, optional, rest @ ..] if matches!(sign.text, "+" | "-") && optional.text == "?" => {
            rest
        }
        [optional, rest @ ..] if optional.text == "?" => rest,
        rest => rest,
    };
    let [colon, item @ ..] = after else {
        return None;
    };
    if colon.text != ":" || item.is_empty() {
        return None;
    }
    let item = match item {
        [rest @ .., last] if matches!(last.text, ";" | ",") => rest,
        item => item,
    };
    if let [prefix, base @ ..] = domain
        && prefix.text == "keyof"
        && let [target @ .., open, index, close] = item
        && open.text == "["
        && same_identifier(index.text, key.text)
        && close.text == "]"
        && target.len() == base.len()
        && target
            .iter()
            .zip(base)
            .all(|(left, right)| same_identifier(left.text, right.text))
    {
        return Some(Declaration {
            domain: body.with_tokens(base),
            item: None,
            readonly,
            remap,
        });
    }
    if item
        .iter()
        .any(|token| same_identifier(token.text, key.text))
    {
        return None;
    }
    Some(Declaration {
        domain: body.with_tokens(domain),
        item: Some(body.with_tokens(item)),
        readonly,
        remap,
    })
}

pub(super) fn resolve_declaration<'tokens, 'source>(
    source: &'source str,
    declaration: Declaration<'tokens, 'source>,
    mut resolve: impl FnMut(Type<'tokens, 'source>) -> Option<Resolved<'tokens, 'source>>,
) -> Option<Resolved<'tokens, 'source>> {
    if matches!(declaration.remap, Remap::Empty) {
        return Some(Resolved::Remapped(Vec::new(), declaration.domain));
    }
    let domain = resolve(declaration.domain.clone())?;
    if let Remap::Rename(rename) = declaration.remap {
        return match declaration.item {
            Some(item) => {
                let keys = key_values(domain)?
                    .into_iter()
                    .filter_map(|key| rename.name(&key).map(PropertyKey::string))
                    .collect();
                Some(Resolved::Mapped(keys, item))
            }
            None => {
                let keys = shape_keys(source, domain)?
                    .into_iter()
                    .filter_map(|original| {
                        let name = rename.name(&original)?;
                        Some(RenamedKey {
                            name,
                            original: original.name,
                        })
                    })
                    .collect();
                Some(Resolved::Remapped(keys, declaration.domain))
            }
        };
    }
    match declaration.item {
        Some(item) => indexed_value(domain, item),
        None => Some(match declaration.readonly {
            Some(readonly) => with_readonly(domain, readonly),
            None => domain,
        }),
    }
}

fn indexed_value<'tokens, 'source>(
    domain: Resolved<'tokens, 'source>,
    item: Type<'tokens, 'source>,
) -> Option<Resolved<'tokens, 'source>> {
    if let Resolved::Primitive(domain) = domain {
        return Some(Resolved::Indexed(domain, item));
    }
    Some(Resolved::Mapped(key_values(domain)?, item))
}

fn key_values<'source>(value: Resolved<'_, 'source>) -> Option<Vec<PropertyKey<'source>>> {
    match value {
        Resolved::KeySet(keys) => Some(keys),
        Resolved::Joined(Join::Union, parts) => {
            let parts = parts
                .into_iter()
                .map(key_values)
                .collect::<Option<Vec<_>>>()?;
            Some(Join::Intersection.combine_names(parts.into_iter()))
        }
        _ => None,
    }
}

pub(super) fn shape_keys<'source>(
    source: &'source str,
    value: Resolved<'_, 'source>,
) -> Option<Vec<PropertyKey<'source>>> {
    match value {
        Resolved::Fields(body) => {
            if body_members(source, body.tokens).any(|member| index_signature(member).is_some()) {
                return None;
            }
            Some(
                fields(source, body.tokens)
                    .map(|(name, domain, _)| PropertyKey { name, domain })
                    .collect(),
            )
        }
        Resolved::Mapped(keys, _) => Some(keys),
        Resolved::Remapped(keys, _) => {
            let mut seen = HashSet::new();
            Some(
                keys.into_iter()
                    .filter_map(|key| {
                        seen.insert(key.name.clone())
                            .then_some(PropertyKey::string(key.name))
                    })
                    .collect(),
            )
        }
        Resolved::Filtered(base, filter) => {
            let mut keys = shape_keys(source, *base)?;
            keys.retain(|key| filter.keeps(&key.name));
            Some(keys)
        }
        Resolved::Joined(join, parts) => {
            let parts = parts
                .into_iter()
                .map(|part| shape_keys(source, part))
                .collect::<Option<Vec<_>>>()?;
            Some(join.combine_names(parts.into_iter()))
        }
        _ => None,
    }
}
