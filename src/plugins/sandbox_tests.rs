//! Plugin sandbox limits and string expansion: runaway plugins stop, built-in tags are never shadowed,
//! unterminated tags are left alone, and plugin failures are shown in place.

use super::*;
use crate::script::request_json;
use std::time::{Duration, Instant};

fn plugin(src: &str) -> Vec<(String, String)> {
    vec![("p.js".into(), src.into())]
}

#[test]
fn a_plugin_that_loops_forever_is_stopped_and_reported() {
    let p = plugin("module.exports.requestHooks = [ (c) => { while (true) {} } ];");
    let started = Instant::now();
    let o = request_hooks(&p, request_json("http://a/x", "GET", &[], ""), json!({}));
    assert!(o.error.is_some(), "the runaway hook is reported: {o:?}");
    assert!(
        started.elapsed() < Duration::from_secs(60),
        "it stops within the engine's loop budget"
    );
    assert_eq!(o.request["url"], "http://a/x", "the request is not left half-edited");
}

#[test]
fn an_unbounded_recursion_in_a_plugin_is_stopped() {
    let p = plugin("function f(n) { return f(n + 1); }\nmodule.exports.requestHooks = [ (c) => f(0) ];");
    let o = request_hooks(&p, request_json("u", "GET", &[], ""), json!({}));
    assert!(o.error.is_some(), "recursion is stopped: {o:?}");
}

#[test]
fn a_throwing_request_hook_is_reported_and_the_request_is_kept() {
    // Each hook is guarded on its own: the failure is logged and the request still goes out unchanged.
    let p = plugin("module.exports.requestHooks = [ (c) => { throw new Error('hook broke'); } ];");
    let o = request_hooks(&p, request_json("http://a/x", "GET", &[], ""), json!({}));
    assert!(o.logs.iter().any(|l| l.contains("hook broke")), "{:?}", o.logs);
    assert_eq!(o.request["url"], "http://a/x");
}

#[test]
fn a_plugin_cannot_replace_a_built_in_tag() {
    let p = plugin("module.exports.templateTags = [ {name:'uuid', run(){ return 'mine'; }} ];");
    assert_eq!(expand_tags("id={% uuid %}", &p, &json!({})), "id={% uuid %}");
    assert_eq!(expand_tags("t={% now %}", &p, &json!({})), "t={% now %}");
}

#[test]
fn an_unterminated_tag_is_left_as_written() {
    let p = plugin("module.exports.templateTags = [ {name:'up', run(c, s){ return 'U'; }} ];");
    assert_eq!(expand_tags("a {% up", &p, &json!({})), "a {% up");
    assert_eq!(expand_tags("{% up x %} and {% open", &p, &json!({})), "U and {% open");
}

#[test]
fn an_empty_tag_is_left_as_written() {
    let p = plugin("module.exports.templateTags = [ {name:'up', run(){ return 'U'; }} ];");
    assert_eq!(expand_tags("{%  %}", &p, &json!({})), "{%  %}");
}

#[test]
fn a_failing_tag_shows_its_error_in_place() {
    let p = plugin("module.exports.templateTags = [ {name:'bad', run(){ throw new Error('no key'); }} ];");
    let out = expand_tags("token={% bad %};", &p, &json!({}));
    assert!(out.starts_with("token=[plugin error: "), "{out}");
    assert!(out.contains("no key") && out.ends_with("];"), "{out}");
}

#[test]
fn tag_arguments_reach_the_plugin_in_order() {
    let p = plugin("module.exports.templateTags = [ {name:'join', run(c, a, b, d){ return [a, b, d].join('|'); }} ];");
    assert_eq!(expand_tags("{% join 'x', \"y z\", 3 %}", &p, &json!({})), "x|y z|3");
}

#[test]
fn environment_values_are_visible_to_tags() {
    let p = plugin(
        "module.exports.templateTags = [ {name:'host', run(c){ return c.context.getEnvironmentVariable('host'); }} ];",
    );
    assert_eq!(
        expand_tags("https://{% host %}/", &p, &json!({"host": "api.test"})),
        "https://api.test/"
    );
}
