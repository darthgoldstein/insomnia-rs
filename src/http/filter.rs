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
