//! Data files for the Collection Runner: each row is one iteration's variables. A CSV file's first line names
//! the variables; a JSON file is an array of objects.

use serde_json::{Map, Value};

/// One iteration's variables.
pub type Row = Map<String, Value>;

/// The rows of a data file. `name` picks the format by its extension; text that starts with `[` is read as
/// JSON whatever the name.
pub fn iteration_rows(text: &str, name: &str) -> Result<Vec<Row>, String> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".json") || text.trim_start().starts_with('[') {
        return json_rows(text);
    }
    csv_rows(text)
}

fn json_rows(text: &str) -> Result<Vec<Row>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("The data file is not valid JSON: {e}"))?;
    let Value::Array(items) = v else {
        return Err("A JSON data file must be an array of objects, one per iteration.".into());
    };
    items
        .into_iter()
        .enumerate()
        .map(|(i, item)| match item {
            Value::Object(m) => Ok(m),
            _ => Err(format!("Item {} of the data file is not an object.", i + 1)),
        })
        .collect()
}

fn csv_rows(text: &str) -> Result<Vec<Row>, String> {
    let records = parse_csv(text.strip_prefix('\u{feff}').unwrap_or(text))?;
    let mut lines = records.into_iter().filter(|r| !(r.len() == 1 && r[0].is_empty()));
    let header: Vec<String> = lines
        .next()
        .ok_or("The data file is empty.")?
        .into_iter()
        .map(|h| h.trim().to_string())
        .collect();
    if header.iter().any(String::is_empty) {
        return Err("Every column of the data file's first line needs a variable name.".into());
    }
    lines
        .enumerate()
        .map(|(i, record)| {
            if record.len() > header.len() {
                return Err(format!(
                    "Line {} of the data file has {} values but the first line names {}.",
                    i + 2,
                    record.len(),
                    header.len()
                ));
            }
            Ok(header
                .iter()
                .cloned()
                .zip(
                    record
                        .into_iter()
                        .map(Value::String)
                        .chain(std::iter::repeat(Value::String(String::new()))),
                )
                .collect())
        })
        .collect()
}

/// RFC 4180 records: commas between fields, double quotes around fields that hold commas, quotes or line breaks,
/// and `""` for a quote inside one.
fn parse_csv(text: &str) -> Result<Vec<Vec<String>>, String> {
    let mut records = vec![];
    let mut record = vec![];
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            (true, '"') => quoted = false,
            (true, c) => field.push(c),
            (false, '"') if field.is_empty() => quoted = true,
            (false, ',') => record.push(std::mem::take(&mut field)),
            (false, '\r') if chars.peek() == Some(&'\n') => {}
            (false, '\n') => {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            (false, c) => field.push(c),
        }
    }
    if quoted {
        return Err("The data file has a quoted value that is never closed.".into());
    }
    if !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_csv_file_names_its_variables_on_the_first_line() {
        let rows = iteration_rows("user,id\r\nann,1\n\"Bo, Jr\",\"say \"\"hi\"\"\"\nshort\n", "d.csv").unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["user"], json!("ann"));
        assert_eq!(rows[1]["user"], json!("Bo, Jr"));
        assert_eq!(rows[1]["id"], json!("say \"hi\""));
        assert_eq!(rows[2]["id"], json!(""), "a short line leaves the rest empty");
        let quoted_break = iteration_rows("note\n\"two\nlines\"\n", "d.csv").unwrap();
        assert_eq!(quoted_break[0]["note"], json!("two\nlines"));
        assert_eq!(iteration_rows("\u{feff}a\n1", "x.txt").unwrap()[0]["a"], json!("1"));
    }

    #[test]
    fn broken_csv_files_say_what_is_wrong() {
        assert_eq!(iteration_rows("", "d.csv").unwrap_err(), "The data file is empty.");
        assert!(
            iteration_rows("a,,b\n1,2,3", "d.csv")
                .unwrap_err()
                .contains("needs a variable name")
        );
        assert!(iteration_rows("a\n1,2", "d.csv").unwrap_err().contains("Line 2"));
        assert!(
            iteration_rows("a\n\"open", "d.csv")
                .unwrap_err()
                .contains("never closed")
        );
    }

    #[test]
    fn a_json_file_is_an_array_of_objects() {
        let rows = iteration_rows(r#"[{"n": 1, "ok": true}, {"n": 2}]"#, "d.json").unwrap();
        assert_eq!(rows[0]["n"], json!(1));
        assert_eq!(rows[1]["n"], json!(2));
        assert!(iteration_rows("{}", "d.json").unwrap_err().contains("array of objects"));
        assert!(iteration_rows("[1]", "d.json").unwrap_err().contains("Item 1"));
        assert!(iteration_rows("[", "d.json").unwrap_err().contains("not valid JSON"));
    }
}
