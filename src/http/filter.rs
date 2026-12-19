//! JSON path filter for response previews.

pub fn json_filter(text: &str, path: &str) -> Result<String, String> {
    use serde_json::Value;
    let root: Value = serde_json::from_str(text).map_err(|e| format!("Response is not JSON: {e}"))?;
    let path = path.trim();
    if path.is_empty() {
        return Ok(serde_json::to_string_pretty(&root).unwrap_or_default());
    }
    let chars: Vec<char> = path.chars().collect();
    let mut i = 0;
    if chars.first() == Some(&'$') {
        i = 1;
    }
    let mut cur: Vec<Value> = vec![root];
    fn descend(v: &Value, out: &mut Vec<Value>) {
        out.push(v.clone());
        match v {
            Value::Object(m) => m.values().for_each(|c| descend(c, out)),
            Value::Array(a) => a.iter().for_each(|c| descend(c, out)),
            _ => {}
        }
    }
    while i < chars.len() {
        match chars[i] {
            '.' => {
                let recursive = chars.get(i + 1) == Some(&'.');
                i += if recursive { 2 } else { 1 };
                let start = i;
                while i < chars.len() && chars[i] != '.' && chars[i] != '[' {
                    i += 1;
                }
                let key: String = chars[start..i].iter().collect();
                let mut next = vec![];
                for v in &cur {
                    let pool: Vec<Value> = if recursive {
                        let mut o = vec![];
                        descend(v, &mut o);
                        o
                    } else {
                        vec![v.clone()]
                    };
                    for p in pool {
                        match (&p, key.as_str()) {
                            (Value::Object(m), "*") => next.extend(m.values().cloned()),
                            (Value::Array(a), "*") => next.extend(a.iter().cloned()),
                            (Value::Object(m), k) => {
                                if let Some(x) = m.get(k) {
                                    next.push(x.clone())
                                }
                            }
                            _ => {}
                        }
                    }
                }
                cur = next;
            }
            '[' => {
                let end = chars[i..]
                    .iter()
                    .position(|c| *c == ']')
                    .map(|p| p + i)
                    .ok_or("Unclosed [")?;
                let inner: String = chars[i + 1..end].iter().collect();
                let inner = inner.trim().to_string();
                i = end + 1;
                let mut next = vec![];
                for v in &cur {
                    if inner == "*" {
                        match v {
                            Value::Array(a) => next.extend(a.iter().cloned()),
                            Value::Object(m) => next.extend(m.values().cloned()),
                            _ => {}
                        }
                    } else if let Ok(n) = inner.parse::<i64>() {
                        if let Value::Array(a) = v {
                            let idx = if n < 0 { a.len() as i64 + n } else { n };
                            if idx >= 0
                                && let Some(x) = a.get(idx as usize)
                            {
                                next.push(x.clone());
                            }
                        }
                    } else {
                        let k = inner.trim_matches(|c| c == '\'' || c == '"');
                        if let Value::Object(m) = v
                            && let Some(x) = m.get(k)
                        {
                            next.push(x.clone());
                        }
                    }
                }
                cur = next;
            }
            c => return Err(format!("Unexpected '{c}' in path")),
        }
    }
    let out = Value::Array(cur);
    serde_json::to_string_pretty(&out).map_err(|e| e.to_string())
}

#[cfg(test)]
pub(crate) mod jp {
    use super::*;
    #[test]
    fn filters() {
        let t = r#"{"a":{"b":[{"c":1},{"c":2}]}}"#;
        assert_eq!(json_filter(t, "$.a.b[*].c").unwrap().replace(['\n', ' '], ""), "[1,2]");
        assert_eq!(json_filter(t, "$..c").unwrap().replace(['\n', ' '], ""), "[1,2]");
        assert_eq!(json_filter(t, "$.a.b[1].c").unwrap().replace(['\n', ' '], ""), "[2]");
    }
}

#[cfg(test)]
mod filter_tests {
    use super::json_filter;

    #[test]
    fn a_wildcard_over_a_scalar_yields_nothing_to_collect() {
        assert!(json_filter("5", "$[*]").is_ok());
    }

    fn compact(text: &str) -> String {
        text.replace(['\n', ' '], "")
    }

    #[test]
    fn an_empty_path_pretty_prints_the_whole_document() {
        let out = json_filter(r#"{"a":1}"#, "  ").unwrap();
        assert!(out.contains('\n'));
        assert_eq!(compact(&out), r#"{"a":1}"#);
    }

    #[test]
    fn a_response_that_is_not_json_is_refused() {
        assert!(
            json_filter("<html>", "$.a")
                .unwrap_err()
                .starts_with("Response is not JSON")
        );
    }

    #[test]
    fn wildcard_keys_and_indexes_select_every_child() {
        let t = r#"{"a":{"x":1,"y":2},"b":[10,20,30]}"#;
        assert_eq!(compact(&json_filter(t, "$.a.*").unwrap()), "[1,2]");
        assert_eq!(compact(&json_filter(t, "$.b.*").unwrap()), "[10,20,30]");
        assert_eq!(compact(&json_filter(t, "$.b[*]").unwrap()), "[10,20,30]");
        assert_eq!(compact(&json_filter(t, "$.a[*]").unwrap()), "[1,2]");
    }

    #[test]
    fn negative_indexes_count_from_the_end() {
        let t = r#"{"b":[10,20,30]}"#;
        assert_eq!(compact(&json_filter(t, "$.b[-1]").unwrap()), "[30]");
        assert_eq!(compact(&json_filter(t, "$.b[-3]").unwrap()), "[10]");
        assert_eq!(compact(&json_filter(t, "$.b[-4]").unwrap()), "[]");
        assert_eq!(compact(&json_filter(t, "$.b[9]").unwrap()), "[]");
    }

    #[test]
    fn bracketed_names_are_looked_up_with_or_without_quotes() {
        let t = r#"{"first name":{"k":5},"n":1}"#;
        assert_eq!(compact(&json_filter(t, "$['first name'].k").unwrap()), "[5]");
        assert_eq!(compact(&json_filter(t, "$[\"first name\"].k").unwrap()), "[5]");
        assert_eq!(
            compact(&json_filter(t, "$[ n ]").unwrap()),
            "[1]",
            "unquoted names work"
        );
        assert_eq!(compact(&json_filter(t, "$[missing]").unwrap()), "[]");
    }

    #[test]
    fn a_name_that_does_not_fit_the_value_selects_nothing() {
        let t = r#"{"a":[1],"s":"text"}"#;
        assert_eq!(compact(&json_filter(t, "$.s.x").unwrap()), "[]");
        assert_eq!(compact(&json_filter(t, "$.a.x").unwrap()), "[]");
        assert_eq!(compact(&json_filter(t, "$.s[0]").unwrap()), "[]");
        assert_eq!(compact(&json_filter(t, "$.a['k']").unwrap()), "[]");
        assert_eq!(compact(&json_filter(t, "$.a[*].x").unwrap()), "[]");
        assert_eq!(compact(&json_filter(t, "$.a..x").unwrap()), "[]");
    }

    #[test]
    fn an_unclosed_bracket_or_a_stray_character_is_an_error() {
        assert_eq!(json_filter("{}", "$.a[0").unwrap_err(), "Unclosed [");
        assert!(json_filter("{}", "!a").unwrap_err().contains("Unexpected '!'"));
    }
}
