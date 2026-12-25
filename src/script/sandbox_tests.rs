//! Sandbox and API-surface tests for the script engine: what a script can reach, how async code behaves,
//! and every `expect` matcher in both its passing and failing form.

use super::*;

fn input() -> Value {
    json!({
        "request": request_json("https://a.test/x", "GET", &[], ""),
        "environment": {},
        "response": {
            "code": 200, "status": "OK", "time": 5, "size": 2,
            "headers": [["Content-Type", "application/json"]],
            "body": "{\"n\":3,\"list\":[1,2],\"name\":\"abc\"}"
        }
    })
}

#[test]
fn require_and_process_are_not_reachable() {
    let out = run(
        "insomnia.test('no require', () => insomnia.expect(typeof require).to.equal('undefined'));",
        &input(),
    );
    assert_eq!(out.error, None);
    assert!(out.tests[0].1, "require is undefined: {:?}", out.tests);

    let out = run("require('fs');", &input());
    assert!(out.error.unwrap_or_default().contains("require"), "require() fails");

    let out = run(
        "insomnia.test('no process', () => insomnia.expect(typeof process).to.equal('undefined'));",
        &input(),
    );
    assert!(out.tests[0].1, "process is undefined: {:?}", out.tests);
}

#[test]
fn network_and_timer_globals_are_not_reachable() {
    for name in ["fetch", "XMLHttpRequest", "setTimeout", "setInterval"] {
        let code = format!("insomnia.test('{name}', () => insomnia.expect(typeof {name}).to.equal('undefined'));");
        let out = run(&code, &input());
        assert_eq!(out.error, None, "{name}");
        assert!(out.tests[0].1, "{name} is undefined: {:?}", out.tests);
    }
}

#[test]
fn a_script_cannot_change_the_stored_response() {
    let out = run(
        "insomnia.response.code = 500; insomnia.request.url = 'https://b.test/';",
        &input(),
    );
    assert_eq!(out.error, None);
    assert_eq!(
        out.request["url"], "https://b.test/",
        "the request is the part a script may change"
    );
}

#[test]
fn changes_made_before_a_script_error_are_kept() {
    // The script runs to the throw, so the edits it made first stand; the error is reported alongside them.
    let mut inp = input();
    inp["environment"] = json!({"k": "v"});
    let out = run(
        "insomnia.environment.set('k', 'changed'); throw new Error('stop');",
        &inp,
    );
    assert!(out.error.unwrap_or_default().contains("stop"));
    assert_eq!(out.request["url"], "https://a.test/x");
    assert_eq!(out.env["k"], "changed");
}

#[test]
fn async_code_without_await_runs_synchronously() {
    // The script body is a plain function, so an async function runs up to its first await right away
    // and its synchronous tests are reported. Top-level await is not available.
    let out = run("(async () => { insomnia.test('late', () => {}); })();", &input());
    assert_eq!(out.error, None);
    assert_eq!(out.tests, vec![("late".to_string(), true, String::new())]);
}

#[test]
fn top_level_await_is_a_syntax_error() {
    let out = run("await Promise.resolve(1);", &input());
    assert!(out.error.is_some(), "top-level await is rejected");
}

/// Each matcher, with a value that passes it and one that fails it.
#[test]
fn every_expect_matcher_passes_and_fails_as_documented() {
    let cases: &[(&str, bool)] = &[
        ("expect(1).to.be.ok", true),
        ("expect(0).to.be.ok", false),
        ("expect(true).to.be.true", true),
        ("expect(1).to.be.true", false),
        ("expect(false).to.be.false", true),
        ("expect(null).to.be.null", true),
        ("expect(0).to.be.null", false),
        ("expect(undefined).to.be.undefined", true),
        ("expect(0).to.exist", true),
        ("expect(null).to.exist", false),
        ("expect('').to.be.empty", true),
        ("expect([1]).to.be.empty", false),
        ("expect({}).to.be.empty", true),
        ("expect(2).to.equal(2)", true),
        ("expect(2).to.equal(3)", false),
        ("expect({a:[1]}).to.eql({a:[1]})", true),
        ("expect({a:[1]}).to.eql({a:[2]})", false),
        ("expect(5).to.be.above(4)", true),
        ("expect(4).to.be.above(4)", false),
        ("expect(4).to.be.below(5)", true),
        ("expect(5).to.be.below(5)", false),
        ("expect(5).to.be.at.least(5)", true),
        ("expect(4).to.be.at.least(5)", false),
        ("expect(5).to.be.at.most(5)", true),
        ("expect(6).to.be.at.most(5)", false),
        ("expect('abc').to.be.a('string')", true),
        ("expect([]).to.be.an('array')", true),
        ("expect(null).to.be.a('null')", true),
        ("expect('abc').to.be.a('number')", false),
        ("expect('abc').to.include('b')", true),
        ("expect([1,2]).to.include(2)", true),
        ("expect({x:1}).to.include('x')", true),
        ("expect('abc').to.not.include('z')", true),
        ("expect({x:1}).to.have.property('x', 1)", true),
        ("expect({x:1}).to.have.property('y')", false),
        ("expect('abc').to.have.lengthOf(3)", true),
        ("expect('abc').to.have.lengthOf(2)", false),
        ("expect('abc').to.match(/^a/)", true),
        ("expect('abc').to.match(/^b/)", false),
        ("expect(2).to.be.oneOf([1,2])", true),
        ("expect(3).to.be.oneOf([1,2])", false),
        ("expect(1).to.not.equal(2)", true),
        ("expect(1).to.not.equal(1)", false),
    ];
    for (assertion, should_pass) in cases {
        let code = format!("insomnia.test('case', () => insomnia.{assertion});");
        let out = run(&code, &input());
        assert_eq!(out.error, None, "{assertion}");
        assert_eq!(out.tests.len(), 1, "{assertion}");
        assert_eq!(out.tests[0].1, *should_pass, "{assertion}: {}", out.tests[0].2);
    }
}

#[test]
fn response_status_matchers_read_the_stored_response() {
    let code = "insomnia.test('ok', () => insomnia.expect(insomnia.response).to.have.status(200));\n\
                insomnia.test('bad', () => insomnia.expect(insomnia.response).to.have.status(404));";
    let out = run(code, &input());
    assert!(out.tests[0].1);
    assert!(!out.tests[1].1);
}

#[test]
fn failure_messages_say_what_was_expected() {
    let out = run(
        "insomnia.test('m', () => insomnia.expect('x').to.equal('y'));",
        &input(),
    );
    assert_eq!(out.tests[0].2, "expected x to equal y");
}

/// The globals a script can reach, as `docs/architecture/script-engine-review.md` lists them. A change here is a
/// change to the sandbox and belongs in that review.
#[test]
fn the_reachable_globals_match_the_review() {
    let out = run(
        "console.log([typeof eval, typeof Function, typeof Date.now(), typeof Math.random(), typeof Intl,
          typeof WebAssembly, typeof SharedArrayBuffer, typeof Atomics, typeof setTimeout, typeof fetch,
          typeof XMLHttpRequest, typeof process, typeof globalThis.require].join(','));",
        &input(),
    );
    assert_eq!(
        out.logs,
        [
            "function,function,number,number,undefined,undefined,function,object,undefined,undefined,undefined,undefined,undefined"
        ]
    );
}
