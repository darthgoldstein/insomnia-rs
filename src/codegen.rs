//! Client code generation ("Generate Client Code" dialog).
use crate::http::{Prepared, PreparedBody};

pub const LANGS: &[&str] = &[
    "cURL",
    "Python (requests)",
    "JavaScript (fetch)",
    "Node.js (axios)",
    "Go (net/http)",
    "PHP (cURL)",
    "Ruby (net/http)",
    "Shell (wget)",
    "HTTPie",
];

fn q(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\""))
}
fn sq(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn generate(lang: usize, p: &Prepared) -> String {
    match lang {
        0 => crate::http::to_curl(p),
        1 => python(p),
        2 => fetch(p),
        3 => axios(p),
        4 => go(p),
        5 => php(p),
        6 => ruby(p),
        7 => wget(p),
        _ => httpie(p),
    }
}

fn body_str(p: &Prepared) -> Option<String> {
    match &p.body {
        PreparedBody::None => None,
        PreparedBody::Raw(s) => Some(s.clone()),
        PreparedBody::Form(f) => Some(
            f.iter()
                .map(|(k, v)| format!("{}={}", crate::http::pct_encode(k), crate::http::pct_encode(v)))
                .collect::<Vec<_>>()
                .join("&"),
        ),
        PreparedBody::Multipart(_) => None,
        // A file can only be written into generated code when it is text.
        PreparedBody::File(path) => std::fs::read_to_string(path).ok(),
    }
}

fn python(p: &Prepared) -> String {
    let mut s = String::from("import requests\n\n");
    s += &format!("url = {}\n", q(&p.url));
    if !p.headers.is_empty() {
        s += "headers = {\n";
        for (k, v) in &p.headers {
            s += &format!("    {}: {},\n", q(k), q(v));
        }
        s += "}\n";
    }
    let mut args = vec!["url".to_string()];
    if !p.headers.is_empty() {
        args.push("headers=headers".into());
    }
    match &p.body {
        PreparedBody::File(_) => {
            if let Some(b) = body_str(p) {
                s += &format!("payload = {}\n", q(&b));
                args.push("data=payload".into());
            }
        }
        PreparedBody::Raw(b) => {
            s += &format!("payload = {}\n", q(b));
            args.push("data=payload".into());
        }
        PreparedBody::Form(f) => {
            s += "payload = {\n";
            for (k, v) in f {
                s += &format!("    {}: {},\n", q(k), q(v));
            }
            s += "}\n";
            args.push("data=payload".into());
        }
        PreparedBody::Multipart(f) => {
            s += "files = {\n";
            for (k, v) in f {
                s += &format!("    {}: (None, {}),\n", q(k), q(v));
            }
            s += "}\n";
            args.push("files=files".into());
        }
        PreparedBody::None => {}
    }
    s += &format!(
        "\nresponse = requests.request({}, {})\n\nprint(response.text)\n",
        q(&p.method),
        args.join(", ")
    );
    s
}

fn fetch(p: &Prepared) -> String {
    let mut s = String::new();
    let mut opts = vec![format!("  method: {}", q(&p.method))];
    if !p.headers.is_empty() {
        let h = p
            .headers
            .iter()
            .map(|(k, v)| format!("    {}: {}", q(k), q(v)))
            .collect::<Vec<_>>()
            .join(",\n");
        opts.push(format!("  headers: {{\n{h}\n  }}"));
    }
    match &p.body {
        PreparedBody::Multipart(f) => {
            s += "const form = new FormData();\n";
            for (k, v) in f {
                s += &format!("form.append({}, {});\n", q(k), q(v));
            }
            s += "\n";
            opts.push("  body: form".into());
        }
        _ => {
            if let Some(b) = body_str(p) {
                opts.push(format!("  body: {}", q(&b)));
            }
        }
    }
    s += &format!(
        "const response = await fetch({}, {{\n{}\n}});\n\nconst data = await response.text();\nconsole.log(data);\n",
        q(&p.url),
        opts.join(",\n")
    );
    s
}

fn axios(p: &Prepared) -> String {
    let mut s = String::from("const axios = require('axios');\n\n");
    let mut opts = vec![
        format!("  method: {}", q(&p.method.to_lowercase())),
        format!("  url: {}", q(&p.url)),
    ];
    if !p.headers.is_empty() {
        let h = p
            .headers
            .iter()
            .map(|(k, v)| format!("    {}: {}", q(k), q(v)))
            .collect::<Vec<_>>()
            .join(",\n");
        opts.push(format!("  headers: {{\n{h}\n  }}"));
    }
    if let Some(b) = body_str(p) {
        opts.push(format!("  data: {}", q(&b)));
    }
    s += &format!(
        "axios.request({{\n{}\n}}).then((response) => {{\n  console.log(response.data);\n}}).catch((error) => {{\n  console.error(error);\n}});\n",
        opts.join(",\n")
    );
    s
}

fn go(p: &Prepared) -> String {
    let body = body_str(p);
    let mut s = String::from("package main\n\nimport (\n\t\"fmt\"\n\t\"io\"\n\t\"net/http\"\n");
    if body.is_some() {
        s += "\t\"strings\"\n";
    }
    s += ")\n\nfunc main() {\n";
    s += &format!("\turl := {}\n", q(&p.url));
    if let Some(b) = &body {
        s += &format!("\tpayload := strings.NewReader({})\n", q(b));
        s += &format!("\treq, _ := http.NewRequest({}, url, payload)\n", q(&p.method));
    } else {
        s += &format!("\treq, _ := http.NewRequest({}, url, nil)\n", q(&p.method));
    }
    for (k, v) in &p.headers {
        s += &format!("\treq.Header.Add({}, {})\n", q(k), q(v));
    }
    s += "\tres, _ := http.DefaultClient.Do(req)\n\tdefer res.Body.Close()\n\tbody, _ := io.ReadAll(res.Body)\n\tfmt.Println(string(body))\n}\n";
    s
}

fn php(p: &Prepared) -> String {
    let mut s = String::from("<?php\n$curl = curl_init();\n\ncurl_setopt_array($curl, [\n");
    s += &format!(
        "  CURLOPT_URL => {},\n  CURLOPT_RETURNTRANSFER => true,\n  CURLOPT_CUSTOMREQUEST => {},\n",
        q(&p.url),
        q(&p.method)
    );
    if let Some(b) = body_str(p) {
        s += &format!("  CURLOPT_POSTFIELDS => {},\n", q(&b));
    }
    if !p.headers.is_empty() {
        s += "  CURLOPT_HTTPHEADER => [\n";
        for (k, v) in &p.headers {
            s += &format!("    {},\n", q(&format!("{k}: {v}")));
        }
        s += "  ],\n";
    }
    s += "]);\n\n$response = curl_exec($curl);\ncurl_close($curl);\n\necho $response;\n";
    s
}

fn ruby(p: &Prepared) -> String {
    let mut s = String::from("require 'uri'\nrequire 'net/http'\n\n");
    s += &format!(
        "url = URI({})\n\nhttp = Net::HTTP.new(url.host, url.port)\nhttp.use_ssl = url.scheme == 'https'\n\n",
        q(&p.url)
    );
    // GET, and any method Net::HTTP has no class for, use Net::HTTP::Get.
    let class = match p.method.as_str() {
        "POST" => "Post",
        "PUT" => "Put",
        "PATCH" => "Patch",
        "DELETE" => "Delete",
        "HEAD" => "Head",
        "OPTIONS" => "Options",
        _ => "Get",
    };
    s += &format!("request = Net::HTTP::{class}.new(url)\n");
    for (k, v) in &p.headers {
        s += &format!("request[{}] = {}\n", sq(k), sq(v));
    }
    if let Some(b) = body_str(p) {
        s += &format!("request.body = {}\n", q(&b));
    }
    s += "\nresponse = http.request(request)\nputs response.read_body\n";
    s
}

fn wget(p: &Prepared) -> String {
    let mut parts = vec![format!("wget --quiet \\\n  --method {}", p.method)];
    for (k, v) in &p.headers {
        parts.push(format!("--header {}", sq(&format!("{k}: {v}"))));
    }
    if let Some(b) = body_str(p) {
        parts.push(format!("--body-data {}", sq(&b)));
    }
    parts.push(format!("--output-document - \\\n  {}", sq(&p.url)));
    parts.join(" \\\n  ")
}

fn httpie(p: &Prepared) -> String {
    let mut s = String::new();
    if let Some(b) = body_str(p) {
        s += &format!("echo {} | \\\n  ", sq(&b));
    }
    s += &format!("http {} {}", p.method, sq(&p.url));
    for (k, v) in &p.headers {
        s += &format!(" \\\n  {}", sq(&format!("{k}:{v}")));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_langs_render() {
        let p = Prepared {
            method: "POST".into(),
            url: "https://a.io/x?y=1".into(),
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: PreparedBody::Raw("{\"a\":1}".into()),
            digest: None,
            oauth: None,
        };
        for (i, lang) in LANGS.iter().enumerate() {
            let out = generate(i, &p);
            assert!(out.contains("a.io/x"), "{lang} missing url");
        }
        assert!(generate(1, &p).contains("requests.request(\"POST\""));
        assert!(generate(4, &p).contains("strings.NewReader"));
    }
}

#[cfg(test)]
mod matrix_tests {
    use super::*;

    fn prepared(url: &str, body: PreparedBody) -> Prepared {
        Prepared {
            method: "PUT".into(),
            url: url.into(),
            headers: vec![("X-Note".into(), "say \"hi\"".into())],
            body,
            digest: None,
            oauth: None,
        }
    }

    #[test]
    fn every_language_handles_every_body_kind() {
        let bodies = [
            PreparedBody::None,
            PreparedBody::Raw("{\"a\":1}".into()),
            PreparedBody::Form(vec![("k".into(), "v".into())]),
            PreparedBody::Multipart(vec![("file".into(), "x".into())]),
        ];
        for body in bodies {
            let p = prepared("https://a.io/items", body);
            for (i, lang) in LANGS.iter().enumerate() {
                let out = generate(i, &p);
                assert!(!out.is_empty(), "{lang} produced no output");
                assert!(out.contains("a.io/items"), "{lang} lost the URL");
            }
        }
    }

    #[test]
    fn a_text_file_body_is_written_into_every_language() {
        let file = std::env::temp_dir().join(format!("rustomnia-codegen-body-{}.txt", std::process::id()));
        std::fs::write(&file, "from a file").unwrap();
        let p = prepared("https://a.io/upload", PreparedBody::File(file.display().to_string()));
        for (i, lang) in LANGS.iter().enumerate() {
            let out = generate(i, &p);
            assert!(out.contains("a.io/upload"), "{lang} lost the URL");
        }
        assert!(
            generate(1, &p).contains("payload = \"from a file\""),
            "{}",
            generate(1, &p)
        );
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn out_of_range_language_falls_back_to_httpie() {
        let p = prepared("https://a.io", PreparedBody::None);
        assert_eq!(generate(999, &p), generate(LANGS.len() - 1, &p));
    }

    #[test]
    fn shell_output_escapes_single_quotes_in_the_url() {
        let p = prepared("https://a.io/it's", PreparedBody::None);
        // cURL and wget quote with single quotes; an embedded quote must be closed, escaped and reopened.
        assert!(generate(0, &p).contains("'\\''"), "{}", generate(0, &p));
        assert!(generate(7, &p).contains("'\\''"), "{}", generate(7, &p));
    }

    #[test]
    fn python_output_escapes_double_quotes_in_headers() {
        let p = prepared("https://a.io", PreparedBody::None);
        let py = generate(1, &p);
        assert!(py.contains("say \\\"hi\\\""), "{py}");
    }

    #[test]
    fn ruby_maps_every_method_to_its_net_http_class() {
        for (method, class) in [
            ("GET", "Get"),
            ("POST", "Post"),
            ("PUT", "Put"),
            ("PATCH", "Patch"),
            ("DELETE", "Delete"),
            ("HEAD", "Head"),
            ("OPTIONS", "Options"),
            ("TRACE", "Get"),
        ] {
            let mut p = prepared("https://a.io", PreparedBody::None);
            p.method = method.into();
            let out = generate(6, &p);
            assert!(out.contains(&format!("Net::HTTP::{class}.new")), "{method}: {out}");
        }
    }
}

#[cfg(test)]
mod golden;

#[cfg(test)]
mod generator_tests {
    use super::*;
    use crate::http::{Prepared, PreparedBody};

    fn prepared(headers: Vec<(String, String)>, body: PreparedBody) -> Prepared {
        Prepared {
            method: "PUT".into(),
            url: "https://api.test/items/1".into(),
            headers,
            body,
            digest: None,
            oauth: None,
        }
    }

    /// Every language with and without headers and with every body kind: each output names the URL and method.
    #[test]
    fn every_language_handles_headers_and_every_body_kind() {
        let bodies = || {
            vec![
                PreparedBody::None,
                PreparedBody::Raw("{\"a\":1}".into()),
                PreparedBody::Form(vec![("k".into(), "v w".into())]),
                PreparedBody::Multipart(vec![("f".into(), "text".into())]),
            ]
        };
        let headers = || vec![("X-Trace".to_string(), "1".to_string())];
        for lang in 0..9 {
            for body in bodies() {
                for hs in [vec![], headers()] {
                    let out = generate(lang, &prepared(hs.clone(), body.clone()));
                    assert!(out.contains("api.test/items/1"), "lang {lang}: {out}");
                    assert!(out.to_uppercase().contains("PUT"), "lang {lang}: {out}");
                    if !hs.is_empty() {
                        assert!(out.contains("X-Trace"), "lang {lang}: {out}");
                    }
                }
            }
        }
    }

    #[test]
    fn form_bodies_are_encoded_for_text_based_generators() {
        let p = prepared(vec![], PreparedBody::Form(vec![("a b".into(), "c&d".into())]));
        assert!(body_str(&p).as_deref() == Some("a%20b=c%26d"));
        assert!(body_str(&prepared(vec![], PreparedBody::Multipart(vec![]))).is_none());
        assert!(body_str(&prepared(vec![], PreparedBody::None)).is_none());
    }
}
