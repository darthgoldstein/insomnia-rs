//! Suggestions in the body editor: environment variables and template tags inside `{{ }}` and `{% %}`, and fields
//! from the fetched schema in a GraphQL query.

use super::*;
use gpui_component::input::{CompletionProvider, Rope, RopeExt};
use lsp_types::{
    CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit, Documentation,
    TextEdit,
};
use std::cell::RefCell;
use std::rc::Rc;

/// What the body editor can suggest, refreshed each time the body tab is drawn.
#[derive(Clone, Debug, Default)]
pub struct BodyHints {
    pub env: serde_json::Value,
    /// The fetched schema, when the body is a GraphQL query.
    pub schema: Option<Rc<http::GqlSchema>>,
}

/// One suggestion: what is shown, the text that replaces `start..end`, and a line about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BodySuggestion {
    pub label: String,
    pub insert: String,
    pub detail: String,
    pub description: String,
    pub variable: bool,
}

/// The suggestions at byte `offset` of `text`, with the byte range they replace.
pub(crate) fn body_suggestions(hints: &BodyHints, text: &str, offset: usize) -> (usize, usize, Vec<BodySuggestion>) {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let before = &text[..offset];
    if let Some((start, tag, items)) = template_suggestions(before, &hints.env) {
        let (open, close) = if tag { ("{%", "%}") } else { ("{{", "}}") };
        // A closing brace already typed after the cursor is replaced rather than doubled.
        let end = offset
            + text[offset..].trim_start().strip_prefix(close).map_or(0, |_| {
                text[offset..].len() - text[offset..].trim_start().len() + close.len()
            });
        let items = items
            .into_iter()
            .map(|name| BodySuggestion {
                insert: format!("{open} {name} {close}"),
                detail: if tag {
                    "Template tag".into()
                } else {
                    interpolate(&format!("{{{{ {name} }}}}"), &hints.env)
                },
                label: name,
                description: String::new(),
                variable: !tag,
            })
            .collect();
        return (start, end, items);
    }
    let Some(schema) = &hints.schema else {
        return (offset, offset, vec![]);
    };
    let found = schema.completions(text, offset);
    let items = found
        .items
        .into_iter()
        .map(|s| BodySuggestion {
            insert: s.label.clone(),
            label: s.label,
            detail: s.detail,
            description: s.description,
            variable: false,
        })
        .collect();
    (found.start, offset, items)
}

/// The body editor's completion source. It reads the hints the body tab last stored.
pub(crate) struct BodyCompletions {
    pub hints: Rc<RefCell<BodyHints>>,
}

impl CompletionProvider for BodyCompletions {
    fn completions(
        &self,
        rope: &Rope,
        offset: usize,
        _: CompletionContext,
        _: &mut Window,
        _: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        let text = rope.to_string();
        let (start, end, items) = body_suggestions(&self.hints.borrow(), &text, offset);
        let range = lsp_types::Range {
            start: rope.offset_to_position(start),
            end: rope.offset_to_position(end),
        };
        let items = items
            .into_iter()
            .map(|s| CompletionItem {
                kind: Some(if s.variable {
                    CompletionItemKind::VARIABLE
                } else {
                    CompletionItemKind::FIELD
                }),
                filter_text: Some(text[start..offset.min(text.len()).max(start)].to_string()),
                detail: (!s.detail.is_empty()).then_some(s.detail),
                documentation: (!s.description.is_empty()).then_some(Documentation::String(s.description)),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                    range,
                    new_text: s.insert,
                })),
                label: s.label,
                ..Default::default()
            })
            .collect();
        Task::ready(Ok(CompletionResponse::Array(items)))
    }

    fn is_completion_trigger(&self, _offset: usize, new_text: &str, _: &mut App) -> bool {
        new_text
            .chars()
            .any(|c| c.is_alphanumeric() || matches!(c, '_' | '{' | '%' | '.' | ' ' | '('))
    }
}
