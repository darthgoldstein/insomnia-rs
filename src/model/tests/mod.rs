use super::*;

#[test]
fn interpolates() {
    let env = merged_env(r#"{"host":"a.com","n":{"x":1}}"#, Some(r#"{"host":"b.com"}"#));
    assert_eq!(
        interpolate("https://{{ _.host }}/{{n.x}}/{{ missing }}", &env),
        "https://b.com/1/{{ missing }}"
    );
}

#[test]
fn iso() {
    assert_eq!(iso8601(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(iso8601(1_700_000_000), "2023-11-14T22:13:20.000Z");
}

#[cfg(test)]
mod path;

#[cfg(test)]
mod tree;

#[cfg(test)]
mod folders;

#[cfg(test)]
mod environments;

#[cfg(test)]
mod collections;

#[cfg(test)]
mod persistence;

#[cfg(test)]
mod security_default;

#[cfg(test)]
mod versioning;

#[cfg(test)]
mod gap;

#[cfg(test)]
mod migration;

#[cfg(test)]
mod mutants;
