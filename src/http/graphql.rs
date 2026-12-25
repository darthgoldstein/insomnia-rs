//! GraphQL schemas: the introspection query, reading its answer, and suggesting what to type next in a query.

use serde_json::Value;
use std::collections::BTreeMap;

/// The introspection query sent to fetch a schema. It asks only for what completion needs: the root types and each
/// type's fields, with their arguments and return types.
pub const INTROSPECTION_QUERY: &str = "query IntrospectionQuery {
  __schema {
    queryType { name }
    mutationType { name }
    subscriptionType { name }
    types {
      kind
      name
      description
      fields(includeDeprecated: true) {
        name
        description
        args { name type { ...TypeRef } }
        type { ...TypeRef }
      }
    }
  }
}

fragment TypeRef on __Type {
  kind
  name
  ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } }
}";

/// A field of an object or interface type.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GqlField {
    pub name: String,
    pub description: String,
    /// The return type as written in GraphQL, such as `[User!]!`.
    pub type_label: String,
    /// The named type under any list or non-null wrappers, such as `User`.
    pub base_type: String,
    pub args: Vec<(String, String)>,
}

/// A named type and its fields (empty for scalars, enums and inputs).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GqlType {
    pub kind: String,
    pub description: String,
    pub fields: Vec<GqlField>,
}

/// What completion needs to know about a schema.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GqlSchema {
    pub query: Option<String>,
    pub mutation: Option<String>,
    pub subscription: Option<String>,
    pub types: BTreeMap<String, GqlType>,
}

/// A suggestion at the cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GqlSuggestion {
    pub label: String,
    /// The field's type and arguments, or what a keyword does.
    pub detail: String,
    pub description: String,
}

/// The suggestions at a cursor, and where the word they replace starts (a byte offset).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GqlCompletions {
    pub start: usize,
    pub items: Vec<GqlSuggestion>,
}

fn name_of(v: &Value) -> Option<String> {
    v.get("name").and_then(Value::as_str).map(str::to_string)
}

/// `[User!]!` and `User` for an introspection type reference.
fn type_ref(v: &Value) -> (String, String) {
    match v.get("kind").and_then(Value::as_str) {
        Some("NON_NULL") => {
            let (label, base) = type_ref(&v["ofType"]);
            (format!("{label}!"), base)
        }
        Some("LIST") => {
            let (label, base) = type_ref(&v["ofType"]);
            (format!("[{label}]"), base)
        }
        _ => {
            let name = name_of(v).unwrap_or_default();
            (name.clone(), name)
        }
    }
}

impl GqlSchema {
    /// Read an introspection answer: the whole response (`{"data": {"__schema": …}}`) or the schema alone.
    pub fn from_introspection(v: &Value) -> Result<Self, String> {
        let schema = v
            .pointer("/data/__schema")
            .or_else(|| v.get("__schema"))
            .filter(|s| s.is_object())
            .ok_or_else(|| match v.pointer("/errors/0/message").and_then(Value::as_str) {
                Some(e) => format!("The server refused the introspection query: {e}"),
                None => "The answer has no schema (no data.__schema)".to_string(),
            })?;
        let mut types = BTreeMap::new();
        for t in schema.get("types").and_then(Value::as_array).into_iter().flatten() {
            let Some(name) = name_of(t) else { continue };
            let fields = t
                .get("fields")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|f| {
                    let (type_label, base_type) = type_ref(&f["type"]);
                    GqlField {
                        name: name_of(f).unwrap_or_default(),
                        description: f.get("description").and_then(Value::as_str).unwrap_or("").to_string(),
                        type_label,
                        base_type,
                        args: f
                            .get("args")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .map(|a| (name_of(a).unwrap_or_default(), type_ref(&a["type"]).0))
                            .collect(),
                    }
                })
                .collect();
            types.insert(
                name,
                GqlType {
                    kind: t.get("kind").and_then(Value::as_str).unwrap_or("").to_string(),
                    description: t.get("description").and_then(Value::as_str).unwrap_or("").to_string(),
                    fields,
                },
            );
        }
        Ok(Self {
            query: schema.get("queryType").and_then(name_of),
            mutation: schema.get("mutationType").and_then(name_of),
            subscription: schema.get("subscriptionType").and_then(name_of),
            types,
        })
    }

    fn field(&self, ty: &str, name: &str) -> Option<&GqlField> {
        self.types.get(ty)?.fields.iter().find(|f| f.name == name)
    }

    /// What can be typed at byte `offset` of `text`: fields of the selection the cursor is in, a field's arguments
    /// inside its parentheses, or an operation keyword outside any selection.
    pub fn completions(&self, text: &str, offset: usize) -> GqlCompletions {
        let offset = floor_char_boundary(text, offset);
        let before = &text[..offset];
        let word_len = before
            .chars()
            .rev()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .map(char::len_utf8)
            .sum::<usize>();
        let start = offset - word_len;
        let prefix = before[start..].to_lowercase();
        let Some(place) = scan(self, &before[..start]) else {
            return GqlCompletions { start, items: vec![] };
        };
        let mut items: Vec<GqlSuggestion> = match place {
            Place::TopLevel => [
                ("query", self.query.as_ref(), "Read data"),
                ("mutation", self.mutation.as_ref(), "Change data"),
                ("subscription", self.subscription.as_ref(), "Receive events"),
            ]
            .into_iter()
            .filter_map(|(kw, root, what)| {
                root.map(|r| GqlSuggestion {
                    label: kw.into(),
                    detail: format!("{what} ({r})"),
                    description: String::new(),
                })
            })
            .chain(std::iter::once(GqlSuggestion {
                label: "fragment".into(),
                detail: "A reusable selection".into(),
                description: String::new(),
            }))
            .collect(),
            Place::Selection(ty) => {
                let fields = self.types.get(&ty).map(|t| t.fields.as_slice()).unwrap_or_default();
                fields
                    .iter()
                    .map(|f| GqlSuggestion {
                        label: f.name.clone(),
                        detail: if f.args.is_empty() {
                            f.type_label.clone()
                        } else {
                            let args: Vec<String> = f.args.iter().map(|(n, t)| format!("{n}: {t}")).collect();
                            format!("({}): {}", args.join(", "), f.type_label)
                        },
                        description: f.description.clone(),
                    })
                    .chain(std::iter::once(GqlSuggestion {
                        label: "__typename".into(),
                        detail: "String!".into(),
                        description: "The name of the object's type".into(),
                    }))
                    .collect()
            }
            Place::Arguments(ty, field) => self
                .field(&ty, &field)
                .map(|f| {
                    f.args
                        .iter()
                        .map(|(n, t)| GqlSuggestion {
                            label: n.clone(),
                            detail: t.clone(),
                            description: String::new(),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        };
        items.retain(|s| s.label.to_lowercase().starts_with(&prefix));
        GqlCompletions { start, items }
    }
}

fn floor_char_boundary(text: &str, offset: usize) -> usize {
    let mut i = offset.min(text.len());
    while !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Where the cursor sits in a query.
#[derive(Debug, PartialEq, Eq)]
enum Place {
    TopLevel,
    /// Inside the selection set of this type.
    Selection(String),
    /// Inside the arguments of this field of this type.
    Arguments(String, String),
}

/// Walk the query up to the cursor, keeping the type of each open selection set. `None` when the cursor is in a
/// string or comment, or in a selection whose type the schema does not know.
fn scan(schema: &GqlSchema, text: &str) -> Option<Place> {
    // Each open `{` holds its type (None when unknown). `words` are the names since the last brace, which say what
    // the next `{` opens: an operation, a fragment, an inline fragment or a field.
    let mut stack: Vec<Option<String>> = vec![];
    let mut words: Vec<String> = vec![];
    let mut last_field: Option<String> = None;
    let mut args: Option<(Option<String>, Option<String>)> = None;
    let mut paren = 0usize;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '#' => {
                if !chars.by_ref().any(|c| c == '\n') {
                    return None;
                }
            }
            '"' => {
                let block = chars.peek() == Some(&'"') && {
                    chars.next();
                    chars.peek() == Some(&'"')
                };
                if block {
                    chars.next();
                    let mut quotes = 0;
                    loop {
                        match chars.next() {
                            None => return None,
                            Some('"') => {
                                quotes += 1;
                                if quotes == 3 {
                                    break;
                                }
                            }
                            Some(_) => quotes = 0,
                        }
                    }
                } else if text_has_closed_string(&mut chars).is_none() {
                    return None;
                }
            }
            '(' => {
                paren += 1;
                if paren == 1 {
                    args = Some((stack.last().cloned().flatten(), last_field.clone()));
                }
            }
            ')' => {
                paren = paren.saturating_sub(1);
                if paren == 0 {
                    args = None;
                }
            }
            _ if paren > 0 => {}
            '{' => {
                let ty = match stack.last() {
                    None => root_of(schema, &words),
                    Some(parent) => match (words.as_slice(), parent) {
                        ([.., on, ty], _) if on == "on" => Some(ty.clone()),
                        (_, Some(parent)) => last_field
                            .as_ref()
                            .and_then(|f| schema.field(parent, f))
                            .map(|f| f.base_type.clone()),
                        _ => None,
                    },
                };
                stack.push(ty);
                words.clear();
                last_field = None;
            }
            '}' => {
                stack.pop();
                words.clear();
                last_field = None;
            }
            c if c.is_alphabetic() || c == '_' => {
                let mut w = c.to_string();
                while let Some(&n) = chars.peek().filter(|n| n.is_alphanumeric() || **n == '_') {
                    w.push(n);
                    chars.next();
                }
                if !stack.is_empty() && w != "on" && words.last().is_none_or(|p| p != "on") {
                    last_field = Some(w.clone());
                }
                words.push(w);
            }
            _ => {}
        }
    }
    if paren > 0 {
        return match args {
            Some((Some(ty), Some(field))) => Some(Place::Arguments(ty, field)),
            _ => None,
        };
    }
    match stack.last() {
        None => Some(Place::TopLevel),
        Some(Some(ty)) => Some(Place::Selection(ty.clone())),
        Some(None) => None,
    }
}

/// Skip to the end of a one-line string; `None` when it is still open.
fn text_has_closed_string(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<()> {
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '"' => return Some(()),
            _ => {}
        }
    }
    None
}

/// The type of a top-level selection set: the type named after `on` in a fragment, or the root type of the operation.
fn root_of(schema: &GqlSchema, words: &[String]) -> Option<String> {
    if let Some(i) = words.iter().position(|w| w == "on") {
        return words.get(i + 1).cloned();
    }
    match words.first().map(String::as_str) {
        Some("mutation") => schema.mutation.clone(),
        Some("subscription") => schema.subscription.clone(),
        _ => schema.query.clone(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    fn named(name: &str) -> Value {
        json!({ "kind": "OBJECT", "name": name })
    }
    fn non_null(of: Value) -> Value {
        json!({ "kind": "NON_NULL", "name": null, "ofType": of })
    }
    fn list(of: Value) -> Value {
        json!({ "kind": "LIST", "name": null, "ofType": of })
    }
    fn field(name: &str, ty: Value, args: Vec<(&str, Value)>) -> Value {
        let args: Vec<Value> = args.into_iter().map(|(n, t)| json!({ "name": n, "type": t })).collect();
        json!({ "name": name, "description": format!("The {name}"), "type": ty, "args": args })
    }

    pub(crate) fn sample_introspection() -> Value {
        let scalar = |n: &str| json!({ "kind": "SCALAR", "name": n });
        json!({ "data": { "__schema": {
            "queryType": { "name": "Query" },
            "mutationType": { "name": "Mutation" },
            "subscriptionType": null,
            "types": [
                { "kind": "OBJECT", "name": "Query", "fields": [
                    field("user", named("User"), vec![("id", non_null(scalar("ID")))]),
                    field("users", non_null(list(non_null(named("User")))), vec![]),
                ]},
                { "kind": "OBJECT", "name": "Mutation", "fields": [
                    field("rename", named("User"), vec![("id", non_null(scalar("ID"))), ("name", scalar("String"))]),
                ]},
                { "kind": "OBJECT", "name": "User", "fields": [
                    field("id", non_null(scalar("ID")), vec![]),
                    field("name", scalar("String"), vec![]),
                    field("friends", non_null(list(non_null(named("User")))), vec![]),
                    field("posts", list(named("Post")), vec![]),
                ]},
                { "kind": "OBJECT", "name": "Post", "fields": [field("title", scalar("String"), vec![])] },
                { "kind": "SCALAR", "name": "String", "fields": null },
                { "name": null }
            ]
        }}})
    }

    fn schema() -> GqlSchema {
        GqlSchema::from_introspection(&sample_introspection()).expect("schema")
    }

    /// Labels offered where `|` stands in `query`.
    fn at(query: &str) -> Vec<String> {
        let offset = query.find('|').expect("cursor");
        let text = query.replace('|', "");
        schema()
            .completions(&text, offset)
            .items
            .into_iter()
            .map(|s| s.label)
            .collect()
    }

    #[test]
    fn an_introspection_answer_gives_roots_types_and_field_types() {
        let s = schema();
        assert_eq!(s.query.as_deref(), Some("Query"));
        assert_eq!(s.mutation.as_deref(), Some("Mutation"));
        assert_eq!(s.subscription, None);
        let users = s.field("Query", "users").unwrap();
        assert_eq!(
            (users.type_label.as_str(), users.base_type.as_str()),
            ("[User!]!", "User")
        );
        let rename = s.field("Mutation", "rename").unwrap();
        assert_eq!(
            rename.args,
            [("id".into(), "ID!".into()), ("name".into(), "String".into())]
        );
        assert!(s.types["String"].fields.is_empty());
        assert_eq!(s.types.len(), 5, "a type with no name is skipped");
        let bare = GqlSchema::from_introspection(&sample_introspection()["data"]).unwrap();
        assert_eq!(bare, s, "the schema without its data wrapper reads the same");
    }

    #[test]
    fn an_answer_without_a_schema_says_why() {
        let refused = json!({ "errors": [{ "message": "introspection is disabled" }] });
        let err = GqlSchema::from_introspection(&refused).unwrap_err();
        assert!(err.contains("introspection is disabled"), "{err}");
        let err = GqlSchema::from_introspection(&json!({ "data": null })).unwrap_err();
        assert!(err.contains("no schema"), "{err}");
    }

    #[test]
    fn fields_follow_the_selection_the_cursor_is_in() {
        assert_eq!(at("{ |"), ["user", "users", "__typename"]);
        assert_eq!(
            at("query Q { user(id: 1) { |"),
            ["id", "name", "friends", "posts", "__typename"]
        );
        assert_eq!(at("{ users { friends { po| } } }"), ["posts"]);
        assert_eq!(at("{ users { posts { | } } }"), ["title", "__typename"]);
        assert_eq!(
            at("{ users { posts { title } n| } }"),
            ["name"],
            "a closed selection returns to its parent"
        );
        assert_eq!(at("mutation { re|"), ["rename"]);
        assert_eq!(
            at("{ users { NA| } }"),
            ["name"],
            "the typed prefix matches in any case"
        );
    }

    #[test]
    fn aliases_and_fragments_keep_the_right_type() {
        assert_eq!(at("{ me: user(id: 1) { po| } }"), ["posts"]);
        assert_eq!(at("fragment F on User { fr| }"), ["friends"]);
        assert_eq!(at("{ users { ... on User { i| } } }"), ["id"]);
    }

    #[test]
    fn arguments_are_offered_inside_parentheses() {
        assert_eq!(at("mutation { rename(| }"), ["id", "name"]);
        assert_eq!(at("mutation { rename(id: 1, n| }"), ["name"]);
        assert!(
            at("{ nothing(| }").is_empty(),
            "an unknown field has no arguments to offer"
        );
    }

    #[test]
    fn a_subscription_selects_from_the_subscription_type() {
        let mut s = schema();
        s.subscription = Some("Post".into());
        let c = s.completions("subscription { t", 16);
        assert_eq!(c.items.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), ["title"]);
        let none = GqlSchema::default();
        assert!(
            none.completions("{ ", 2).items.is_empty(),
            "a schema without a query type suggests nothing"
        );
        assert!(
            at("{ users { nope { | } } }").is_empty(),
            "an unknown field opens an unknown selection"
        );
        assert!(at("{ users { nope(| } }").is_empty());
    }

    #[test]
    fn keywords_are_offered_outside_any_selection() {
        assert_eq!(
            at("|"),
            ["query", "mutation", "fragment"],
            "no subscription type, so no subscription"
        );
        assert_eq!(at("{ users { id } }\nm|"), ["mutation"]);
    }

    #[test]
    fn nothing_is_offered_in_strings_comments_or_unknown_selections() {
        assert!(at("{ user(id: \"ab|").is_empty());
        assert!(at("{ user(id: \"\"\"ab|").is_empty());
        assert!(at("# { |").is_empty());
        assert!(at("{ nope { | } }").is_empty());
        assert_eq!(
            at("{ user(id: \"a\\\"b\") { i| } }"),
            ["id"],
            "an escaped quote does not end the string"
        );
        assert_eq!(at("{ user(id: \"\"\"a\"b\"\"\") { i| } }"), ["id"]);
        assert_eq!(at("# note\n{ us|"), ["user", "users"]);
    }

    #[test]
    fn the_replaced_word_starts_where_the_identifier_does() {
        let s = schema();
        let c = s.completions("{ users { na", 12);
        assert_eq!(c.start, 10);
        assert_eq!(
            s.completions("{ é", 3).start,
            2,
            "an offset inside a character is moved back to its start"
        );
        assert_eq!(s.completions("{ ", 99).start, 2, "an offset past the end is clamped");
    }

    #[test]
    fn suggestions_carry_types_arguments_and_descriptions() {
        let s = schema();
        let c = s.completions("mutation { ", 11);
        let rename = c.items.iter().find(|i| i.label == "rename").unwrap();
        assert_eq!(rename.detail, "(id: ID!, name: String): User");
        assert_eq!(rename.description, "The rename");
        let top = s.completions("", 0);
        assert_eq!(top.items[0].detail, "Read data (Query)");
    }

    #[test]
    fn the_introspection_query_asks_for_what_completion_reads() {
        for part in [
            "queryType",
            "mutationType",
            "subscriptionType",
            "fields(includeDeprecated: true)",
            "args",
            "ofType",
        ] {
            assert!(INTROSPECTION_QUERY.contains(part), "{part}");
        }
    }
}
