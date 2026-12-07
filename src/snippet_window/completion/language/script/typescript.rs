//! Same-document completion for typed TypeScript bindings.

use std::{borrow::Cow, collections::HashSet};
use std::{ops::Range, sync::LazyLock};

use regex::Regex;

use super::instance_members;

mod class;
mod composition;
mod destructure;
mod generics;
mod index_keys;
mod mapped;
mod numeric_keys;
mod string_keys;

use composition::Join;
use destructure::{Selection, Sequence};
use generics::Type;
use string_keys::Key;

const MAX_LOOKUPS: usize = 12;
const MAX_TYPE_RESOLUTIONS: usize = 128;
const MAX_RETURN_TYPE_TOKENS: usize = 256;
const MAX_ARROW_EXPRESSION_TOKENS: usize = 1024;

pub(super) fn members(source: &str, cursor: usize) -> Option<Vec<Cow<'_, str>>> {
    let lead = source.get(..cursor)?;
    let tokens = tokenize(if lead.contains("this") { source } else { lead });
    let end = tokens.partition_point(|token| token.start < cursor);
    let (name, path, start) = receiver(&tokens[..end])?;
    let visible = visible_indices(&tokens[..start]);
    let (binding, _) = binding(source, &tokens, start, &visible, &name, MAX_LOOKUPS)?;
    if binding.subject.untyped() {
        // An untyped parameter can shadow a typed binding in an outer scope.
        return Some(Vec::new());
    }
    let resolved_binding = !binding.selections.is_empty()
        || path.iter().any(|step| {
            matches!(
                step,
                Selection::Index(_)
                    | Selection::NumericKey(_)
                    | Selection::Variable(..)
                    | Selection::Field(Key::Text(Cow::Owned(_)) | Key::Utf16(_))
                    | Selection::Unsupported
            )
        });
    let path = path.into_iter().map(|step| match step {
        Selection::Variable(name, stringify) => {
            index_keys::resolve(source, &tokens, start, name, stringify)
                .unwrap_or(Selection::Unsupported)
        }
        step => step,
    });
    let type_scope = binding
        .type_scope
        .map(|index| visible_indices(&tokens[..index]));
    let steps = binding.selections.into_iter().chain(path);
    let candidates = member_candidates(
        source,
        &tokens,
        type_scope.as_deref().unwrap_or(&visible),
        binding.subject,
        steps,
    );
    if resolved_binding {
        return Some(candidates.unwrap_or_default());
    }
    candidates
}

fn tokenize(source: &str) -> Vec<Token<'_>> {
    static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r#"(?s:/\*.*?(?:\*/|\z))|//[^\r\n]*|"([^"\\\r\n]|\\(?:\r\n|(?s:.)))*"|'([^'\\\r\n]|\\(?:\r\n|(?s:.)))*'|`([^`\\]|\\(?s:.))*`|\?\.|=>|{}|[0-9]+|[^\s]"#,
            string_keys::IDENTIFIER_TOKEN,
        ))
        .expect("static TypeScript token pattern")
    });
    TOKEN
        .find_iter(source)
        .filter(|token| {
            let text = token.as_str();
            !text.starts_with("//") && !text.starts_with("/*")
        })
        .map(|token| Token {
            text: token.as_str(),
            start: token.start(),
        })
        .collect()
}

pub(in crate::snippet_window::completion::language) fn member_token(
    line: &str,
    column: usize,
) -> Option<Range<usize>> {
    if line.is_ascii() && !line.contains('\\') {
        return None;
    }
    tokenize(line).windows(2).find_map(|pair| {
        let [dot, name] = pair else {
            return None;
        };
        let end = name.start + name.text.len();
        (matches!(dot.text, "." | "?.")
            && (name.start..=end).contains(&column)
            && (identifier(name.text) || name.text.starts_with(r"\u")))
        .then_some(name.start..end)
    })
}

pub(in crate::snippet_window::completion::language) fn cooked_member(raw: &str) -> Cow<'_, str> {
    if raw.contains('\\') {
        return string_keys::identifier(raw).unwrap_or(Cow::Borrowed(raw));
    }
    Cow::Borrowed(raw)
}

fn member_candidates<'tokens, 'source>(
    source: &'source str,
    tokens: &'tokens [Token<'source>],
    visible: &[usize],
    subject: Subject<'tokens, 'source>,
    steps: impl Iterator<Item = Selection<'source>>,
) -> Option<Vec<Cow<'source, str>>> {
    let mut budget = MAX_TYPE_RESOLUTIONS;
    let mut value = match subject {
        Subject::Annotation(annotation) => resolve_type(
            source,
            Type::new(annotation),
            tokens,
            visible,
            MAX_LOOKUPS,
            &mut budget,
        )?,
        Subject::Instance(index, subject) => Resolved::Class(index, subject),
    };
    for selection in steps {
        let Some(next) = project(source, tokens, visible, value, &selection, &mut budget) else {
            return Some(Vec::new());
        };
        value = next;
    }
    Some(resolved_names(source, tokens, value))
}

fn project<'tokens, 'source>(
    source: &'source str,
    tokens: &'tokens [Token<'source>],
    visible: &[usize],
    value: Resolved<'tokens, 'source>,
    selection: &Selection<'source>,
    budget: &mut usize,
) -> Option<Resolved<'tokens, 'source>> {
    let subject = match (value, selection) {
        (Resolved::Joined(join, parts), _) => {
            let projected = parts
                .into_iter()
                .map(|part| project(source, tokens, visible, part, selection, budget));
            let parts: Vec<_> = match join {
                Join::Union => projected.collect::<Option<_>>()?,
                Join::Intersection => projected.flatten().collect(),
            };
            return (!parts.is_empty()).then_some(Resolved::Joined(join, parts));
        }
        (
            Resolved::Fields(body),
            Selection::Field(_) | Selection::Index(_) | Selection::NumericKey(_),
        ) => field_type(source, &body, selection)?,
        (Resolved::Filtered(base, filter), _)
            if selection
                .property_name()
                .is_some_and(|key| filter.keeps(&key)) =>
        {
            return project(source, tokens, visible, *base, selection, budget);
        }
        (Resolved::Mapped(keys, item), _)
            if selection
                .property_name()
                .is_some_and(|key| keys.iter().any(|property| property.name == key)) =>
        {
            item
        }
        (Resolved::Remapped(keys, base), _) if let Some(field) = selection.property_name() => {
            let mut parts = keys
                .into_iter()
                .filter(|key| key.name == field)
                .map(|key| {
                    let value =
                        resolve_type(source, base.clone(), tokens, visible, MAX_LOOKUPS, budget)?;
                    let original = Selection::Field(key.original);
                    project(source, tokens, visible, value, &original, budget)
                })
                .collect::<Option<Vec<_>>>()?;
            return match parts.len() {
                0 => None,
                1 => parts.pop(),
                _ => Some(Resolved::Joined(Join::Union, parts)),
            };
        }
        (Resolved::Indexed(domain, item), _) if domain.matches(selection) => item,
        (Resolved::Class(index, class), Selection::ObjectRest(excluded)) => {
            let mut members = class_members(source, tokens, index, class);
            members.retain(|member| member.spreadable && !excluded.contains(&member.name));
            return Some(Resolved::ClassRest(members));
        }
        (Resolved::Class(index, class), _) => {
            let field = selection.property_name()?;
            class_members(source, tokens, index, class)
                .into_iter()
                .find(|member| member.name == field)?
                .annotation?
        }
        (Resolved::ClassRest(members), _) if let Some(field) = selection.property_name() => {
            members
                .into_iter()
                .find(|member| member.name == field)?
                .annotation?
        }
        (Resolved::Sequence(sequence), Selection::Index(index)) => {
            sequence.at(*index, source, tokens, visible)?
        }
        (Resolved::Sequence(sequence), Selection::Field(_)) => {
            let key = selection.property_name()?;
            let key = key.as_str()?;
            if !destructure::decimal_key(key) {
                return None;
            }
            let index: u32 = key.parse().ok()?;
            if index == u32::MAX {
                return None;
            }
            sequence.at(index as usize, source, tokens, visible)?
        }
        (Resolved::Sequence(sequence), Selection::ArrayRest(index)) => {
            return Some(Resolved::Sequence(sequence.rest(*index)?));
        }
        (
            value @ (Resolved::Fields(_)
            | Resolved::ClassRest(_)
            | Resolved::Filtered(..)
            | Resolved::Mapped(..)
            | Resolved::Remapped(..)
            | Resolved::Indexed(..)),
            Selection::ObjectRest(excluded),
        ) => {
            return Some(Resolved::Filtered(
                Box::new(value),
                mapped::Filter::Omit(excluded.clone()),
            ));
        }
        _ => return None,
    };
    resolve_type(source, subject, tokens, visible, MAX_LOOKUPS, budget)
}

fn resolved_names<'tokens, 'source>(
    source: &'source str,
    tokens: &'tokens [Token<'source>],
    value: Resolved<'tokens, 'source>,
) -> Vec<Cow<'source, str>> {
    let borrowed = Cow::Borrowed;
    match value {
        Resolved::Joined(join, parts) => join.combine_names(
            parts
                .into_iter()
                .map(|part| resolved_names(source, tokens, part)),
        ),
        Resolved::Fields(body) => fields(source, body.tokens)
            .filter_map(|(name, _, _)| name.into_identifier())
            .collect(),
        Resolved::Filtered(base, filter) => {
            let mut names = resolved_names(source, tokens, *base);
            names.retain(|name| filter.keeps(&Key::Text(Cow::Borrowed(name))));
            names
        }
        Resolved::Mapped(keys, _) => keys
            .into_iter()
            .filter_map(|key| key.name.into_identifier())
            .collect(),
        Resolved::Remapped(keys, _) => keys
            .into_iter()
            .filter_map(|key| key.name.into_identifier())
            .collect(),
        Resolved::Class(index, class) => class_members(source, tokens, index, class)
            .into_iter()
            .filter_map(|member| member.name.into_identifier())
            .collect(),
        Resolved::ClassRest(members) => members
            .into_iter()
            .filter_map(|member| member.name.into_identifier())
            .collect(),
        Resolved::Sequence(sequence) => sequence.members().into_iter().map(borrowed).collect(),
        Resolved::Builtin(members) => members.iter().copied().map(borrowed).collect(),
        Resolved::Primitive(domain) => instance_members(domain.name(), "")
            .iter()
            .copied()
            .map(borrowed)
            .collect(),
        Resolved::KeySet(keys) if !keys.is_empty() => instance_members("string", "")
            .iter()
            .copied()
            .map(borrowed)
            .collect(),
        Resolved::Unknown | Resolved::KeySet(_) | Resolved::Indexed(..) => Vec::new(),
    }
}

fn field_type<'tokens, 'source>(
    source: &'source str,
    body: &Type<'tokens, 'source>,
    selection: &Selection<'_>,
) -> Option<Type<'tokens, 'source>> {
    let name = selection.property_name()?;
    if let Some((_, _, annotation)) =
        fields(source, body.tokens).find(|(field, _, _)| *field == name)
    {
        return Some(body.with_tokens(annotation?));
    }
    if let Some(name) = name.as_str()
        && numeric_keys::is_numeric_name(name)
        && let Some(annotation) = body_members(source, body.tokens).find_map(|member| {
            let separator = member
                .iter()
                .position(|token| matches!(token.text, ":" | "?"))?;
            let value = numeric_keys::literal(&member[..separator])?;
            if numeric_keys::property_name(value) != name {
                return None;
            }
            let colon = separator + usize::from(member[separator].text == "?");
            (member.get(colon)?.text == ":").then(|| &member[colon + 1..])
        })
    {
        return Some(body.with_tokens(annotation));
    }
    let (_, annotation) = body_members(source, body.tokens)
        .filter_map(index_signature)
        .filter(|(domain, _)| domain.matches(selection))
        .min_by_key(|(domain, _)| *domain)?;
    Some(body.with_tokens(annotation))
}

enum Subject<'tokens, 'source> {
    Annotation(&'tokens [Token<'source>]),
    Instance(usize, Type<'tokens, 'source>),
}

impl Subject<'_, '_> {
    fn untyped(&self) -> bool {
        matches!(self, Self::Annotation(annotation) if annotation.is_empty())
    }
}

struct Binding<'tokens, 'source> {
    subject: Subject<'tokens, 'source>,
    selections: Vec<Selection<'source>>,
    type_scope: Option<usize>,
}

impl<'tokens, 'source> Binding<'tokens, 'source> {
    fn plain(annotation: &'tokens [Token<'source>]) -> Self {
        Self {
            subject: Subject::Annotation(annotation),
            selections: Vec::new(),
            type_scope: None,
        }
    }
}

fn destructured_binding<'tokens, 'source>(
    tokens: &'tokens [Token<'source>],
    receiver: &str,
) -> Option<(Binding<'tokens, 'source>, &'tokens [Token<'source>])> {
    let opener = tokens.first()?.text;
    let closer = match opener {
        "{" => "}",
        "[" => "]",
        _ => return None,
    };
    let end = after_group(tokens, opener, closer)?;
    let selections = destructure::path(&tokens[..end], receiver)?;
    let tail = &tokens[end..];
    Some((
        Binding {
            subject: Subject::Annotation(annotation(tail).unwrap_or_default()),
            selections,
            type_scope: None,
        },
        tail,
    ))
}

fn binding<'tokens, 'source>(
    source: &'source str,
    tokens: &'tokens [Token<'source>],
    receiver_index: usize,
    visible: &[usize],
    receiver: &str,
    remaining: usize,
) -> Option<(Binding<'tokens, 'source>, usize)> {
    if receiver == "this" {
        return this_binding(source, tokens, receiver_index, visible);
    }
    for &index in visible {
        if let [keyword, name, rest @ ..] = &tokens[index..receiver_index]
            && matches!(keyword.text, "const" | "let" | "var")
        {
            if same_identifier(name.text, receiver) {
                if let [equals, value, tail @ ..] = rest
                    && equals.text == "="
                    && value.text == "this"
                    && initializer_ends(source, *value, tail.first())
                {
                    let initializer = index + 3;
                    let visible = visible_indices(&tokens[..index]);
                    return this_binding(source, tokens, initializer, &visible);
                }
                return annotation(rest)
                    .or_else(|| {
                        let [equals, new, name, ..] = rest else {
                            return None;
                        };
                        (equals.text == "=" && new.text == "new" && identifier(name.text))
                            .then_some(&rest[2..])
                    })
                    .map(|annotation| (Binding::plain(annotation), index));
            }
            if let Some((mut found, tail)) =
                destructured_binding(&tokens[index + 1..receiver_index], receiver)
            {
                if found.subject.untyped()
                    && let Some(mut initializer) =
                        destructuring_initializer(source, tokens, index, tail, remaining)
                {
                    initializer.selections.extend(found.selections);
                    found = initializer;
                }
                return Some((found, index));
            }
        }
        let header_end = match tokens[index].text {
            "{" => index,
            "=>" if within_arrow_expression(source, &tokens[index + 1..=receiver_index]) => {
                index + 1
            }
            _ => continue,
        };
        if let Some(parameters) = parameters(&tokens[..header_end])
            && let Some(parameter) = parameter(parameters, receiver)
        {
            return Some((parameter, index));
        }
    }
    None
}

struct EnclosingClass<'tokens, 'source> {
    index: usize,
    definition: Type<'tokens, 'source>,
    scope: Option<class::Scope<'tokens, 'source>>,
}

fn enclosing_class<'tokens, 'source>(
    source: &'source str,
    tokens: &'tokens [Token<'source>],
    visible: &[usize],
    offset: usize,
) -> Option<EnclosingClass<'tokens, 'source>> {
    visible.iter().find_map(|&index| {
        let [keyword, tail @ ..] = &tokens[index..] else {
            return None;
        };
        if keyword.text != "class" {
            return None;
        }
        let named = tail.first().is_some_and(|name| {
            identifier(name.text) && !matches!(name.text, "extends" | "implements")
        });
        let (parameters, definition) = generics::arguments(&tail[usize::from(named)..])?;
        if !matches!(definition.first()?.text, "{" | "extends" | "implements") {
            return None;
        }
        let class = class::declaration(definition)?;
        if class.body.first()?.start > offset || class.body.last()?.start < offset {
            return None;
        }
        Some(EnclosingClass {
            index,
            definition: Type::class_scope(parameters, definition),
            scope: class::receiver_scope(source, class.body, offset),
        })
    })
}

fn this_binding<'tokens, 'source>(
    source: &'source str,
    tokens: &'tokens [Token<'source>],
    receiver_index: usize,
    visible: &[usize],
) -> Option<(Binding<'tokens, 'source>, usize)> {
    let class = enclosing_class(source, tokens, visible, tokens[receiver_index].start);
    let inside = class.as_ref().map(|class| {
        class
            .scope
            .as_ref()
            .map_or(tokens[class.index].start, |scope| scope.area[0].start)
    });
    for &index in visible {
        if inside.is_some_and(|start| tokens[index].start <= start) {
            break;
        }
        if tokens[index].text == "{"
            && let Some(parameters) = own_this_parameters(&tokens[..index])
        {
            let binding = parameter(parameters, "this").unwrap_or_else(|| Binding::plain(&[]));
            return Some((binding, index));
        }
    }
    let class = class?;
    let scope = class.scope?;
    if let Some(binding) = parameter(scope.parameters, "this") {
        return Some((binding, class.index));
    }
    scope.instance.then_some((
        Binding {
            subject: Subject::Instance(class.index, class.definition),
            selections: Vec::new(),
            type_scope: Some(class.index),
        },
        class.index,
    ))
}

fn destructuring_initializer<'tokens, 'source>(
    source: &'source str,
    tokens: &'tokens [Token<'source>],
    declaration: usize,
    tail: &'tokens [Token<'source>],
    remaining: usize,
) -> Option<Binding<'tokens, 'source>> {
    let [equals, value, rest @ ..] = tail else {
        return None;
    };
    if equals.text != "=" {
        return None;
    }
    if value.text == "new" {
        let [name, arguments @ ..] = rest else {
            return None;
        };
        if !identifier(name.text) {
            return None;
        }
        let (_, after_type) = generics::arguments(arguments)?;
        let type_len = rest.len() - after_type.len();
        let after_call = if after_type.first().is_some_and(|token| token.text == "(") {
            type_len + after_group(after_type, "(", ")")?
        } else {
            type_len
        };
        return initializer_ends(source, rest[after_call - 1], rest.get(after_call)).then(|| {
            let mut found = Binding::plain(&rest[..type_len]);
            found.type_scope = Some(declaration);
            found
        });
    }
    if !identifier(value.text) || !initializer_ends(source, *value, rest.first()) {
        return None;
    }
    let visible = visible_indices(&tokens[..declaration]);
    let (mut found, original) = binding(
        source,
        tokens,
        declaration,
        &visible,
        value.text,
        remaining.checked_sub(1)?,
    )?;
    found.type_scope.get_or_insert(original);
    Some(found)
}

fn initializer_ends(source: &str, previous: Token<'_>, next: Option<&Token<'_>>) -> bool {
    next.is_none_or(|next| {
        matches!(next.text, ";" | "," | "}")
            || (!continues_expression(next.text)
                && source[previous.start + previous.text.len()..next.start].contains(['\n', '\r']))
    })
}

fn within_arrow_expression(source: &str, expression: &[Token<'_>]) -> bool {
    if expression.len() > MAX_ARROW_EXPRESSION_TOKENS
        || expression.first().is_none_or(|token| token.text == "{")
    {
        return false;
    }
    let mut index = 0;
    let mut conditional_depth = 0usize;
    while let Some(token) = expression.get(index) {
        let text = token.text;
        match text {
            ";" | "," | ")" | "]" | "}" => return false,
            ":" if conditional_depth == 0 => return false,
            ":" => conditional_depth -= 1,
            "?" => conditional_depth += 1,
            _ => {}
        }
        if index > 0 {
            let previous = expression[index - 1];
            let line_break =
                source[previous.start + previous.text.len()..token.start].contains(['\r', '\n']);
            if line_break && ends_expression(previous.text) && !continues_expression(text) {
                return false;
            }
        }
        let Some(length) = skip_group(&expression[index..]) else {
            // The receiver is inside an unfinished nested group in this expression.
            return true;
        };
        index += length;
    }
    true
}

fn ends_expression(token: &str) -> bool {
    matches!(token, ")" | "]" | "}")
        || (token.starts_with(|ch: char| ch.is_alphanumeric() || "_$\"'`".contains(ch))
            || identifier(token))
            && !matches!(
                token,
                "await"
                    | "new"
                    | "typeof"
                    | "void"
                    | "delete"
                    | "yield"
                    | "as"
                    | "satisfies"
                    | "in"
                    | "instanceof"
            )
}

fn continues_expression(token: &str) -> bool {
    matches!(
        token,
        "." | "?."
            | "["
            | "("
            | "?"
            | ":"
            | "+"
            | "-"
            | "*"
            | "/"
            | "%"
            | ">"
            | "<"
            | "="
            | "!"
            | "&"
            | "|"
            | "^"
            | "as"
            | "satisfies"
            | "in"
            | "instanceof"
    ) || token.starts_with('`')
}

fn parameters<'tokens, 'source>(
    header: &'tokens [Token<'source>],
) -> Option<&'tokens [Token<'source>]> {
    let arrow = header.last()?.text == "=>";
    let end = header.len() - usize::from(arrow);
    if arrow
        && let Some(last) = header[..end].last()
        && identifier(last.text)
        && header[..end - 1].last().is_none_or(|previous| {
            matches!(
                previous.text,
                "=" | "(" | "," | "return" | "=>" | "?" | "async"
            )
        })
    {
        return Some(&header[end - 1..end]);
    }
    let range = parameter_range(&header[..end])?;
    let head = &header[..range.start - 1];
    if (arrow && function_type_head(head)) || (!arrow && !function_keyword(head)) {
        return None;
    }
    Some(&header[range])
}

fn parameter_range(header: &[Token<'_>]) -> Option<Range<usize>> {
    let end = header.len();
    let mut index = end;
    let close = loop {
        index = index.checked_sub(1)?;
        if end - index > MAX_RETURN_TYPE_TOKENS {
            return None;
        }
        match header[index].text {
            ")" if index + 1 == end || header[index + 1].text == ":" => break index,
            "}" => index = before_group(&header[..=index], "{", "}")?,
            ";" | "{" | "=" | "=>" => return None,
            _ => {}
        }
    };
    let open = before_group(&header[..=close], "(", ")")?;
    Some(open + 1..close)
}

fn own_this_parameters<'tokens, 'source>(
    header: &'tokens [Token<'source>],
) -> Option<&'tokens [Token<'source>]> {
    let range = parameter_range(header)?;
    let head = &header[..range.start - 1];
    (function_keyword(head) || object_method_head(head)).then(|| &header[range])
}

fn object_method_head(mut head: &[Token<'_>]) -> bool {
    if head.last().is_some_and(|token| token.text == ">") {
        let Some(open) = before_group(head, "<", ">") else {
            return false;
        };
        head = &head[..open];
    }
    let Some((name, prefix)) = head.split_last() else {
        return false;
    };
    let mut prefix = match name.text {
        "]" => {
            let Some(open) = before_group(head, "[", "]") else {
                return false;
            };
            &head[..open]
        }
        key if identifier(key) || key.starts_with(['"', '\'']) => prefix,
        _ => return false,
    };
    while let Some((modifier, before)) = prefix.split_last() {
        if !matches!(modifier.text, "get" | "set" | "async" | "*") {
            break;
        }
        prefix = before;
    }
    let control = matches!(
        name.text,
        "if" | "while" | "for" | "switch" | "with" | "catch"
    );
    match prefix {
        [.., comma] if comma.text == "," => true,
        [before @ .., open] if open.text == "{" => {
            !control
                || before.last().is_some_and(|token| {
                    matches!(token.text, "=" | "return" | "(" | "[" | ":" | "?" | ",")
                })
        }
        _ => false,
    }
}

fn function_type_head(mut head: &[Token<'_>]) -> bool {
    if head.last().is_some_and(|last| last.text == ">")
        && let Some(open) = before_group(head, "<", ">")
    {
        head = &head[..open];
    }
    matches!(head, [.., kind, name, operator] if identifier(name.text)
        && matches!((kind.text, operator.text), ("type", "=") | ("const" | "let" | "var", ":")))
}

fn function_keyword(mut head: &[Token<'_>]) -> bool {
    if head.last().is_some_and(|last| last.text == ">") {
        let Some(open) = before_group(head, "<", ">") else {
            return false;
        };
        head = &head[..open];
    }
    if head
        .last()
        .is_some_and(|last| last.text != "function" && identifier(last.text))
    {
        head = &head[..head.len() - 1];
    }
    if head.last().is_some_and(|last| last.text == "*") {
        head = &head[..head.len() - 1];
    }
    head.last().is_some_and(|last| last.text == "function")
}

fn parameter<'tokens, 'source>(
    parameters: &'tokens [Token<'source>],
    receiver: &str,
) -> Option<Binding<'tokens, 'source>> {
    parameter_groups(parameters).find_map(|item| {
        let name = item.iter().position(|token| token.text != ".")?;
        if same_identifier(item[name].text, receiver) {
            Some(Binding::plain(
                annotation(&item[name + 1..]).unwrap_or_default(),
            ))
        } else {
            destructured_binding(item, receiver).map(|(binding, _)| binding)
        }
    })
}

fn parameter_groups<'tokens, 'source>(
    parameters: &'tokens [Token<'source>],
) -> impl Iterator<Item = &'tokens [Token<'source>]> {
    comma_groups(parameters, false)
}

fn comma_groups<'tokens, 'source>(
    mut parameters: &'tokens [Token<'source>],
    types_only: bool,
) -> impl Iterator<Item = &'tokens [Token<'source>]> {
    std::iter::from_fn(move || {
        if parameters.is_empty() {
            return None;
        }
        let mut end = 0;
        let mut default_value = false;
        while let Some(token) = parameters.get(end) {
            if token.text == "," {
                break;
            }
            default_value |= token.text == "=";
            end += if token.text == "<" && (types_only || !default_value) {
                after_group(&parameters[end..], "<", ">")
            } else {
                skip_group(&parameters[end..])
            }
            .unwrap_or(parameters.len() - end);
        }
        let item = &parameters[..end];
        parameters = parameters.get(end + 1..).unwrap_or_default();
        Some(item)
    })
}

fn annotation<'tokens, 'source>(
    tokens: &'tokens [Token<'source>],
) -> Option<&'tokens [Token<'source>]> {
    let start = usize::from(tokens.first()?.text == "?");
    (tokens.get(start)?.text == ":").then(|| &tokens[start + 1..])
}

#[derive(Clone, Copy)]
struct Token<'a> {
    text: &'a str,
    start: usize,
}

fn receiver<'source>(
    tokens: &[Token<'source>],
) -> Option<(Cow<'source, str>, Vec<Selection<'source>>, usize)> {
    let (last, preceding) = tokens.split_last()?;
    if !matches!(last.text, "." | "?.") {
        return None;
    }
    let mut end = preceding.len();
    let mut path = Vec::new();
    while path.len() < MAX_LOOKUPS {
        let start = end.checked_sub(1)?;
        let name = tokens[start].text;
        if name == "]" {
            let open = before_group(&tokens[..end], "[", "]")?;
            path.push(destructure::subscript(&tokens[open + 1..start]));
            end = open;
            if end > 0 && tokens[end - 1].text == "?." {
                end -= 1;
            }
        } else {
            let name = string_keys::identifier(name)?;
            if start == 0 || !matches!(tokens[start - 1].text, "." | "?.") {
                path.reverse();
                return Some((name, path, start));
            }
            path.push(Selection::Field(Key::Text(name)));
            end = start - 1;
        }
    }
    None
}

fn visible_indices(tokens: &[Token<'_>]) -> Vec<usize> {
    let mut closed_scopes = 0usize;
    let mut visible = Vec::new();
    for (index, token) in tokens.iter().enumerate().rev() {
        match token.text {
            "}" => closed_scopes += 1,
            "{" if closed_scopes == 0 => visible.push(index),
            "{" => closed_scopes = closed_scopes.saturating_sub(1),
            _ if closed_scopes == 0 => visible.push(index),
            _ => {}
        }
    }
    visible
}

fn before_group(tokens: &[Token<'_>], open: &str, close: &str) -> Option<usize> {
    let mut depth = 0;
    for (index, token) in tokens.iter().enumerate().rev() {
        if token.text == close {
            depth += 1;
        } else if token.text == open {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

enum Resolved<'tokens, 'source> {
    Joined(Join, Vec<Resolved<'tokens, 'source>>),
    Fields(Type<'tokens, 'source>),
    Filtered(Box<Resolved<'tokens, 'source>>, mapped::Filter<'source>),
    Mapped(Vec<mapped::PropertyKey<'source>>, Type<'tokens, 'source>),
    Remapped(Vec<mapped::RenamedKey<'source>>, Type<'tokens, 'source>),
    Indexed(KeyDomain, Type<'tokens, 'source>),
    Primitive(KeyDomain),
    KeySet(Vec<mapped::PropertyKey<'source>>),
    Class(usize, Type<'tokens, 'source>),
    ClassRest(Vec<TypedMember<'tokens, 'source>>),
    Sequence(Sequence<'tokens, 'source>),
    Builtin(&'static [&'static str]),
    Unknown,
}

fn resolve<'tokens, 'source>(
    source: &'source str,
    subject: Type<'tokens, 'source>,
    tokens: &'tokens [Token<'source>],
    visible: &[usize],
    remaining: usize,
) -> Option<Resolved<'tokens, 'source>> {
    let mut budget = MAX_TYPE_RESOLUTIONS;
    resolve_type(source, subject, tokens, visible, remaining, &mut budget)
}

fn resolve_type<'tokens, 'source>(
    source: &'source str,
    mut subject: Type<'tokens, 'source>,
    tokens: &'tokens [Token<'source>],
    visible: &[usize],
    mut remaining: usize,
    budget: &mut usize,
) -> Option<Resolved<'tokens, 'source>> {
    loop {
        remaining = remaining.checked_sub(1)?;
        *budget = budget.checked_sub(1)?;
        let annotation = subject.tokens;
        let [first, rest @ ..] = annotation else {
            return None;
        };
        let Ok(joined) = composition::read(annotation) else {
            return Some(Resolved::Unknown);
        };
        if let Some(joined) = joined {
            let parts = joined
                .parts
                .into_iter()
                .map(|part| {
                    resolve_type(
                        source,
                        subject.with_tokens(part),
                        tokens,
                        visible,
                        remaining,
                        budget,
                    )
                })
                .collect::<Option<_>>();
            return Some(parts.map_or(Resolved::Unknown, |parts| {
                Resolved::Joined(joined.join, parts)
            }));
        }
        if first.text == "(" {
            let after = after_group(annotation, "(", ")")?;
            if annotation
                .get(after)
                .is_some_and(|token| matches!(token.text, "=>" | "["))
            {
                return None;
            }
            subject = subject.with_tokens(&annotation[1..after - 1]);
            continue;
        }
        if let Some(sequence) = destructure::sequence(&subject) {
            return Some(Resolved::Sequence(sequence));
        }
        if first.text == "{" {
            let after = after_group(annotation, "{", "}")?;
            let body = subject.with_tokens(&annotation[1..after - 1]);
            if let Some(mapped) = mapped::declaration(&body, |name| {
                body.parameter(name).is_some() || named_type(tokens, visible, name).is_some()
            }) {
                return Some(
                    mapped::resolve_declaration(source, mapped, |ty| {
                        resolve_type(source, ty, tokens, visible, remaining, budget)
                    })
                    .unwrap_or(Resolved::Unknown),
                );
            }
            return Some(Resolved::Fields(body));
        }
        if first.text == "keyof" {
            let base = resolve_type(
                source,
                subject.with_tokens(rest),
                tokens,
                visible,
                remaining,
                budget,
            )?;
            let keys = mapped::shape_keys(source, base)?;
            return Some(Resolved::KeySet(keys));
        }
        if let Some(key) = string_keys::literal(first.text) {
            return Some(Resolved::KeySet(vec![mapped::PropertyKey::string(key)]));
        }
        let (arguments, suffix) = generics::arguments(rest)?;
        if composed(suffix.first()) {
            return None;
        }
        if arguments.is_empty()
            && let Some(bound) = subject.parameter(first.text)
        {
            subject = bound?;
            continue;
        }
        if let Some(domain) = KeyDomain::parse(first.text) {
            return Some(Resolved::Primitive(domain));
        }
        let builtin_name = match first.text {
            literal if literal.starts_with(['"', '\'']) => Cow::Borrowed("string"),
            literal if literal.starts_with(|ch: char| ch.is_ascii_digit()) => {
                Cow::Borrowed("number")
            }
            "true" | "false" => Cow::Borrowed("boolean"),
            name => string_keys::identifier(name).unwrap_or(Cow::Borrowed(name)),
        };
        let builtin = instance_members(&builtin_name, "");
        if !builtin.is_empty() {
            return Some(Resolved::Builtin(builtin));
        }
        let named = named_type(tokens, visible, first.text);
        let Some((kind, index)) = named else {
            return mapped::supports(&builtin_name).then(|| {
                mapped::utility(&builtin_name, subject.with_tokens(arguments), |ty| {
                    resolve_type(source, ty, tokens, visible, remaining, budget)
                })
                .unwrap_or(Resolved::Unknown)
            });
        };
        let (parameters, definition) = generics::arguments(&tokens[index + 2..])?;
        if kind == "class" {
            return Some(Resolved::Class(
                index,
                subject.apply(parameters, arguments, definition),
            ));
        }
        if kind == "interface" {
            if definition.first()?.text != "{" {
                return None;
            }
            let after = after_group(definition, "{", "}")?;
            return Some(Resolved::Fields(subject.apply(
                parameters,
                arguments,
                &definition[1..after - 1],
            )));
        }
        let [equals, alias @ ..] = definition else {
            return None;
        };
        if equals.text != "=" {
            return None;
        }
        subject = subject.apply(parameters, arguments, alias);
    }
}

fn named_type<'source>(
    tokens: &[Token<'source>],
    visible: &[usize],
    name: &str,
) -> Option<(&'source str, usize)> {
    visible.iter().find_map(|&index| {
        let [kind, candidate, operator, ..] = &tokens[index..] else {
            return None;
        };
        if !same_identifier(candidate.text, name) {
            return None;
        }
        match (kind.text, operator.text) {
            ("type", "=" | "<")
            | ("interface", "{" | "<")
            | ("class", "{" | "<" | "extends" | "implements") => Some((kind.text, index)),
            _ => None,
        }
    })
}

struct TypedMember<'tokens, 'source> {
    name: Key<'source>,
    annotation: Option<Type<'tokens, 'source>>,
    spreadable: bool,
}

fn class_members<'tokens, 'source>(
    source: &'source str,
    tokens: &'tokens [Token<'source>],
    mut index: usize,
    mut subject: Type<'tokens, 'source>,
) -> Vec<TypedMember<'tokens, 'source>> {
    let mut seen = HashSet::new();
    let mut members = Vec::new();
    for _ in 0..MAX_LOOKUPS {
        let Some(declaration) = class::declaration(subject.tokens) else {
            break;
        };
        members.extend(
            class::members(source, declaration.body)
                .filter(|member| seen.insert(member.name.clone()) && member.public)
                .map(|member| TypedMember {
                    name: member.name,
                    annotation: member
                        .annotation
                        .map(|annotation| subject.with_tokens(annotation)),
                    spreadable: member.spreadable,
                }),
        );
        let Some(base) = declaration.base else {
            break;
        };
        let Some(base_index) = base_class(tokens, index, base[0].text) else {
            break;
        };
        let Some((arguments, _)) = generics::arguments(&base[1..]) else {
            break;
        };
        let Some((parameters, definition)) = generics::arguments(&tokens[base_index + 2..]) else {
            break;
        };
        subject = subject.apply(parameters, arguments, definition);
        index = base_index;
    }
    members
}

fn base_class(tokens: &[Token<'_>], declaration_index: usize, base: &str) -> Option<usize> {
    // A base is a value evaluated at the derived class declaration.
    for index in visible_indices(&tokens[..declaration_index]) {
        let [kind, name, operator, ..] = &tokens[index..declaration_index] else {
            continue;
        };
        if !same_identifier(name.text, base) {
            continue;
        }
        match (kind.text, operator.text) {
            ("class", "{" | "<" | "extends" | "implements") => return Some(index),
            ("const" | "let" | "var" | "function", _) => return None,
            _ => {}
        }
    }
    None
}

fn composed(next: Option<&Token<'_>>) -> bool {
    next.is_some_and(|token| matches!(token.text, "|" | "&" | "."))
}

fn fields<'tokens, 'source>(
    source: &'source str,
    body: &'tokens [Token<'source>],
) -> impl Iterator<Item = (Key<'source>, KeyDomain, Option<&'tokens [Token<'source>]>)> {
    body_members(source, body).filter_map(|member| {
        let (name, domain, end) = member_key(member)?;
        let operator = end + usize::from(member.get(end)?.text == "?");
        match member.get(operator)?.text {
            ":" => Some((name, domain, member.get(operator + 1..))),
            "(" => Some((name, domain, None)),
            _ => None,
        }
    })
}

fn member_key<'source>(tokens: &[Token<'source>]) -> Option<(Key<'source>, KeyDomain, usize)> {
    let token = tokens.first()?.text;
    if token == "[" {
        let [_, name, close, ..] = tokens else {
            return None;
        };
        return (close.text == "]")
            .then(|| string_keys::literal(name.text))
            .flatten()
            .map(|name| (name, KeyDomain::String, 3));
    }
    let name = destructure::field_name(token)?;
    let domain = if destructure::decimal_key(token) {
        KeyDomain::Number
    } else {
        KeyDomain::String
    };
    Some((name, domain, 1))
}

#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
enum KeyDomain {
    Number,
    String,
}

impl KeyDomain {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "number" => Some(Self::Number),
            "string" => Some(Self::String),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::String => "string",
        }
    }

    fn matches(self, selection: &Selection<'_>) -> bool {
        match selection {
            Selection::Index(_) | Selection::NumericKey(_) => true,
            _ => selection.property_name().is_some_and(|key| {
                self == Self::String || key.as_str().is_some_and(numeric_keys::is_numeric_name)
            }),
        }
    }
}

fn body_members<'tokens, 'source>(
    source: &'source str,
    mut body: &'tokens [Token<'source>],
) -> impl Iterator<Item = &'tokens [Token<'source>]> {
    std::iter::from_fn(move || {
        while body
            .first()
            .is_some_and(|token| matches!(token.text, ";" | ","))
        {
            body = &body[1..];
        }
        if body.first()?.text == "readonly" && !matches!(body.get(1)?.text, ":" | "?" | "(") {
            body = &body[1..];
        }
        let end = field_end(source, body);
        let member = body.get(..end)?;
        body = &body[end..];
        Some(member)
    })
}

fn index_signature<'tokens, 'source>(
    member: &'tokens [Token<'source>],
) -> Option<(KeyDomain, &'tokens [Token<'source>])> {
    let [open, name, colon, domain, close, value, annotation @ ..] = member else {
        return None;
    };
    if open.text != "["
        || !identifier(name.text)
        || colon.text != ":"
        || close.text != "]"
        || value.text != ":"
        || annotation.is_empty()
    {
        return None;
    }
    Some((KeyDomain::parse(domain.text)?, annotation))
}

fn new_member(tokens: &[Token<'_>]) -> bool {
    let tokens = match tokens {
        [modifier, rest @ ..]
            if modifier.text == "readonly"
                && rest
                    .first()
                    .is_some_and(|next| !matches!(next.text, ":" | "?" | "(")) =>
        {
            rest
        }
        _ => tokens,
    };
    index_signature(tokens).is_some()
        || member_key(tokens)
            .and_then(|(_, _, end)| tokens.get(end))
            .is_some_and(|next| matches!(next.text, ":" | "?" | "("))
}

fn field_end(source: &str, field: &[Token<'_>]) -> usize {
    let mut index = 0;
    while let Some(token) = field.get(index) {
        if matches!(token.text, "," | ";")
            || index > 1
                && source[field[index - 1].start..token.start].contains(['\r', '\n'])
                && new_member(&field[index..])
        {
            break;
        }
        index += if token.text == "<" {
            after_group(&field[index..], "<", ">")
        } else {
            skip_group(&field[index..])
        }
        .unwrap_or(field.len() - index);
    }
    index.max(1)
}

fn skip_group(tokens: &[Token<'_>]) -> Option<usize> {
    match tokens.first()?.text {
        "{" => after_group(tokens, "{", "}"),
        "(" => after_group(tokens, "(", ")"),
        "[" => after_group(tokens, "[", "]"),
        _ => Some(1),
    }
}

fn after_group(tokens: &[Token<'_>], open: &str, close: &str) -> Option<usize> {
    let mut depth = 0;
    for (index, token) in tokens.iter().enumerate() {
        if token.text == open {
            depth += 1;
        } else if token.text == close {
            depth -= 1;
            if depth == 0 {
                return Some(index + 1);
            }
        }
    }
    None
}

fn identifier(name: &str) -> bool {
    string_keys::identifier(name).is_some()
}

fn same_identifier(left: &str, right: &str) -> bool {
    left == right
        || (left.contains('\\') || right.contains('\\'))
            && string_keys::identifier(left)
                .zip(string_keys::identifier(right))
                .is_some_and(|(left, right)| left == right)
}
