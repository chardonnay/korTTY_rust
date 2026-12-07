//! Type arguments for same-document generic declarations.

use std::rc::Rc;

use super::{Token, after_group, comma_groups, identifier, same_identifier, skip_group};

const MAX_TYPE_PARAMETERS: usize = 64;

#[derive(Clone)]
pub(super) struct Type<'tokens, 'source> {
    pub(super) tokens: &'tokens [Token<'source>],
    bindings: Rc<Vec<Binding<'tokens, 'source>>>,
}

#[derive(Clone)]
struct Binding<'tokens, 'source> {
    name: &'source str,
    value: Option<Type<'tokens, 'source>>,
}

impl<'tokens, 'source> Type<'tokens, 'source> {
    pub(super) fn new(tokens: &'tokens [Token<'source>]) -> Self {
        Self {
            tokens,
            bindings: Rc::default(),
        }
    }

    pub(super) fn with_tokens(&self, tokens: &'tokens [Token<'source>]) -> Self {
        Self {
            tokens,
            bindings: Rc::clone(&self.bindings),
        }
    }

    pub(super) fn class_scope(
        parameters: &'tokens [Token<'source>],
        tokens: &'tokens [Token<'source>],
    ) -> Self {
        let parameters: Vec<_> = comma_groups(parameters, true)
            .take(MAX_TYPE_PARAMETERS)
            .filter(|parameter| {
                parameter
                    .first()
                    .is_some_and(|token| identifier(token.text))
            })
            .collect();
        let mut bindings: Vec<_> = parameters
            .iter()
            .map(|parameter| Binding {
                name: parameter[0].text,
                value: None,
            })
            .collect();
        for (index, parameter) in parameters.into_iter().enumerate() {
            if let Some(bound) = constraint(parameter) {
                bindings[index].value = Some(Self {
                    tokens: bound,
                    bindings: Rc::new(bindings.clone()),
                });
            }
        }
        Self {
            tokens,
            bindings: Rc::new(bindings),
        }
    }

    pub(super) fn parameter(&self, name: &str) -> Option<Option<Self>> {
        self.bindings
            .iter()
            .find(|binding| same_identifier(binding.name, name))
            .map(|binding| binding.value.clone())
    }

    pub(super) fn apply(
        &self,
        parameters: &'tokens [Token<'source>],
        arguments: &'tokens [Token<'source>],
        definition: &'tokens [Token<'source>],
    ) -> Self {
        let mut bindings = Vec::new();
        let mut arguments = comma_groups(arguments, true);
        for parameter in comma_groups(parameters, true).take(MAX_TYPE_PARAMETERS) {
            let Some(name) = parameter.first().filter(|token| identifier(token.text)) else {
                continue;
            };
            let value = arguments
                .next()
                .filter(|argument| !argument.is_empty())
                .map(|argument| self.with_tokens(argument))
                .or_else(|| {
                    let start = parameter.iter().position(|token| token.text == "=")? + 1;
                    Some(Self {
                        tokens: &parameter[start..],
                        bindings: Rc::new(bindings.clone()),
                    })
                });
            bindings.push(Binding {
                name: name.text,
                value,
            });
        }
        Self {
            tokens: definition,
            bindings: Rc::new(bindings),
        }
    }
}

fn constraint<'tokens, 'source>(
    parameter: &'tokens [Token<'source>],
) -> Option<&'tokens [Token<'source>]> {
    let [_, extends, bound @ ..] = parameter else {
        return None;
    };
    if extends.text != "extends" {
        return None;
    }
    let mut end = 0;
    while let Some(token) = bound.get(end).filter(|token| token.text != "=") {
        end += if token.text == "<" {
            after_group(&bound[end..], "<", ">")?
        } else {
            skip_group(&bound[end..])?
        };
    }
    (end != 0).then_some(&bound[..end])
}

pub(super) fn arguments<'tokens, 'source>(
    tokens: &'tokens [Token<'source>],
) -> Option<(&'tokens [Token<'source>], &'tokens [Token<'source>])> {
    if tokens.first().is_some_and(|token| token.text == "<") {
        let after = after_group(tokens, "<", ">")?;
        Some((&tokens[1..after - 1], &tokens[after..]))
    } else {
        Some((&[], tokens))
    }
}
