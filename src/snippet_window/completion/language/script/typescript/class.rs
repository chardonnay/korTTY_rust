//! Public instance members for same-document class declarations.

use super::{
    Token, after_group, annotation, identifier, member_key, parameter_groups, skip_group,
    string_keys,
};
use string_keys::Key;

pub(super) struct Declaration<'tokens, 'source> {
    pub(super) body: &'tokens [Token<'source>],
    pub(super) base: Option<&'tokens [Token<'source>]>,
}

pub(super) fn declaration<'tokens, 'source>(
    header: &'tokens [Token<'source>],
) -> Option<Declaration<'tokens, 'source>> {
    let mut index = 0;
    let mut base = None;
    while let Some(token) = header.get(index) {
        match token.text {
            "{" => {
                let building = &header[index + 1..];
                let body = after_group(&header[index..], "{", "}")
                    .map_or(building, |end| &building[..end - 2]);
                return Some(Declaration { body, base });
            }
            ";" | "=" => return None,
            "<" => index += after_group(&header[index..], "<", ">")?,
            "extends" => {
                if let [_, name, operator, ..] = &header[index..]
                    && identifier(name.text)
                    && matches!(operator.text, "{" | "<" | "implements")
                {
                    let length = if operator.text == "<" {
                        1 + after_group(&header[index + 2..], "<", ">")?
                    } else {
                        1
                    };
                    base = Some(&header[index + 1..index + 1 + length]);
                }
                index += 1;
            }
            _ => index += skip_group(&header[index..])?,
        }
    }
    None
}

pub(super) struct Member<'tokens, 'source> {
    pub(super) name: Key<'source>,
    pub(super) annotation: Option<&'tokens [Token<'source>]>,
    pub(super) public: bool,
    pub(super) spreadable: bool,
}

pub(super) struct Scope<'tokens, 'source> {
    pub(super) area: &'tokens [Token<'source>],
    pub(super) parameters: &'tokens [Token<'source>],
    pub(super) instance: bool,
}

struct Entry<'tokens, 'source> {
    member: Option<Member<'tokens, 'source>>,
    constructor_parameters: &'tokens [Token<'source>],
    scope: Option<Scope<'tokens, 'source>>,
}

pub(super) fn members<'tokens, 'source>(
    source: &'source str,
    body: &'tokens [Token<'source>],
) -> impl Iterator<Item = Member<'tokens, 'source>> {
    entries(source, body).flat_map(|entry| {
        parameter_groups(entry.constructor_parameters)
            .filter_map(parameter_property)
            .chain(entry.member)
    })
}

pub(super) fn receiver_scope<'tokens, 'source>(
    source: &'source str,
    body: &'tokens [Token<'source>],
    offset: usize,
) -> Option<Scope<'tokens, 'source>> {
    entries(source, body)
        .filter_map(|entry| entry.scope)
        .find(|scope| {
            scope
                .area
                .first()
                .is_some_and(|first| first.start <= offset)
                && scope.area.last().is_some_and(|last| offset <= last.start)
        })
}

fn entries<'tokens, 'source>(
    source: &'source str,
    mut body: &'tokens [Token<'source>],
) -> impl Iterator<Item = Entry<'tokens, 'source>> {
    std::iter::from_fn(move || {
        loop {
            let first = body.first()?;
            if matches!(first.text, ";" | ",") {
                body = &body[1..];
                continue;
            }
            let mut public = true;
            let mut instance = true;
            let mut getter = false;
            let mut spreadable = true;
            while let [modifier, next, ..] = body
                && member_modifier(modifier.text)
                && (identifier(next.text)
                    || next.text.starts_with(['"', '\''])
                    || matches!(next.text, "#" | "{" | "["))
            {
                public &= !matches!(modifier.text, "private" | "protected");
                instance &= modifier.text != "static";
                getter |= modifier.text == "get";
                spreadable &= modifier.text != "accessor";
                body = &body[1..];
            }
            let private_name = body.first()?.text == "#";
            if private_name {
                body = &body[1..];
            }
            let (name, name_end) = match member_key(body) {
                Some((name, _, end)) => (Some(name), end),
                None if body.first()?.text == "[" => (None, after_group(body, "[", "]")?),
                None => {
                    body = &body[skip_group(body)?..];
                    continue;
                }
            };
            let constructor =
                body[0].text != "[" && name.as_ref().and_then(Key::as_str) == Some("constructor");
            let mut operator = name_end;
            if body
                .get(operator)
                .is_some_and(|token| matches!(token.text, "?" | "!"))
            {
                operator += 1;
            }
            if body.get(operator).is_some_and(|token| token.text == "<") {
                operator += after_group(&body[operator..], "<", ">").unwrap_or(0);
            }
            let mut constructor_parameters = &[][..];
            let (end, annotation, scope) =
                if body.get(operator).is_some_and(|token| token.text == "(") {
                    spreadable = false;
                    let after = operator + after_group(&body[operator..], "(", ")")?;
                    let parameters = &body[operator + 1..after - 1];
                    let method = method_tail(source, &body[after..]);
                    if constructor && instance && method.area.is_some() {
                        constructor_parameters = parameters;
                    }
                    let scope = method.area.map(|area| Scope {
                        area,
                        parameters,
                        instance,
                    });
                    (
                        after + method.length,
                        getter.then_some(method.annotation).flatten(),
                        scope,
                    )
                } else {
                    let end = member_end(source, body, name_end, false);
                    let annotation = body
                        .get(operator)
                        .filter(|token| token.text == ":")
                        .and_then(|_| body.get(operator + 1..end));
                    let scope = initializer(&body[operator.min(end)..end]).map(|area| Scope {
                        area,
                        parameters: &[],
                        instance,
                    });
                    (end, annotation, scope)
                };
            body = &body[end..];
            return Some(Entry {
                member: name
                    .filter(|_| instance && !constructor && !private_name)
                    .map(|name| Member {
                        name,
                        annotation,
                        public,
                        spreadable,
                    }),
                constructor_parameters,
                scope,
            });
        }
    })
}

fn parameter_property<'tokens, 'source>(
    mut tokens: &'tokens [Token<'source>],
) -> Option<Member<'tokens, 'source>> {
    let mut property = false;
    let mut public = true;
    while let [modifier, next, ..] = tokens
        && identifier(next.text)
        && matches!(
            modifier.text,
            "private" | "protected" | "public" | "readonly" | "override"
        )
    {
        property |= modifier.text != "override";
        public &= !matches!(modifier.text, "private" | "protected");
        tokens = &tokens[1..];
    }
    let [name, rest @ ..] = tokens else {
        return None;
    };
    if !property {
        return None;
    }
    Some(Member {
        name: Key::Text(string_keys::identifier(name.text)?),
        annotation: annotation(rest),
        public,
        spreadable: true,
    })
}

fn initializer<'tokens, 'source>(
    mut member: &'tokens [Token<'source>],
) -> Option<&'tokens [Token<'source>]> {
    while let Some(token) = member.first() {
        if token.text == "=" {
            return Some(member);
        }
        let length = if token.text == "<" {
            after_group(member, "<", ">").unwrap_or(1)
        } else {
            skip_group(member)?
        };
        member = &member[length..];
    }
    None
}

struct MethodTail<'tokens, 'source> {
    length: usize,
    annotation: Option<&'tokens [Token<'source>]>,
    area: Option<&'tokens [Token<'source>]>,
}

fn method_tail<'tokens, 'source>(
    source: &str,
    tail: &'tokens [Token<'source>],
) -> MethodTail<'tokens, 'source> {
    let (end, annotation) = if tail.first().is_some_and(|token| token.text == ":") {
        let first_type = if tail.get(1).is_some_and(|token| token.text == "{") {
            1 + after_group(&tail[1..], "{", "}").unwrap_or(tail.len() - 1)
        } else {
            1
        };
        let end = member_end(source, tail, first_type, true);
        (end, Some(&tail[1..end]))
    } else {
        (0, None)
    };
    let area = tail.get(end).filter(|token| token.text == "{").map(|_| {
        let body = &tail[end..];
        &body[..after_group(body, "{", "}").unwrap_or(body.len())]
    });
    MethodTail {
        length: end + area.map_or(0, <[_]>::len),
        annotation,
        area,
    }
}

fn member_end(source: &str, tokens: &[Token<'_>], mut index: usize, method: bool) -> usize {
    while let Some(token) = tokens.get(index) {
        if matches!(token.text, ";" | ",") || (method && token.text == "{") {
            break;
        }
        let previous = &tokens[index - 1];
        let computed_member = token.text == "["
            && member_key(&tokens[index..])
                .and_then(|(_, _, end)| tokens.get(index + end))
                .is_some_and(|next| matches!(next.text, ":" | "?" | "!" | "=" | "("));
        if (identifier(token.text)
            || token.text.starts_with(['"', '\''])
            || token.text == "#"
            || computed_member)
            && !matches!(previous.text, ":" | "=" | "." | "?" | "|" | "&")
            && source[previous.start + previous.text.len()..token.start].contains('\n')
            && (token.text == "#"
                || computed_member
                || member_modifier(token.text)
                || tokens.get(index + 1).is_none_or(|next| {
                    matches!(next.text, ":" | "?" | "!" | "=" | "(" | ";" | "<")
                }))
        {
            break;
        }
        index += if token.text == "<" {
            after_group(&tokens[index..], "<", ">")
        } else {
            skip_group(&tokens[index..])
        }
        .unwrap_or(1);
    }
    index
}

fn member_modifier(name: &str) -> bool {
    matches!(
        name,
        "abstract"
            | "accessor"
            | "async"
            | "declare"
            | "get"
            | "override"
            | "private"
            | "protected"
            | "public"
            | "readonly"
            | "set"
            | "static"
    )
}
