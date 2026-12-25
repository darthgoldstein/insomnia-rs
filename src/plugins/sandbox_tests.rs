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

/// Run one plugin's request hook and return what it logged.
fn logs_of(code: &str) -> Vec<String> {
    let p = vec![("t.js".to_string(), code.to_string())];
    request_hooks(&p, request_json("http://x", "GET", &[], ""), json!({})).logs
}

#[test]
fn path_joins_and_splits_like_node() {
    let logs = logs_of(
        "const path = require('path');
         module.exports.requestHooks = [() => console.log([
           path.join('a', 'b/../c', './d.js'), path.basename('/x/y/z.txt'), path.basename('z.txt', '.txt'),
           path.dirname('/x/y/z.txt'), path.extname('a.tar.gz'), path.normalize('a//b/./c/'), path.isAbsolute('/a'),
           path.join('a\\\\b', 'c'), path.dirname('top'), path.extname('.hidden'), require('node:path').sep,
         ].join('|'))];",
    );
    assert_eq!(
        logs,
        ["a/c/d.js|z.txt|z|/x/y|.gz|a/b/c/|true|a/b/c|.||/"],
        "a dot file has no extension"
    );
}

#[test]
fn crypto_hashes_macs_and_random_values() {
    let logs = logs_of(
        "const crypto = require('crypto');
         module.exports.requestHooks = [() => {
           console.log(crypto.createHash('md5').update('a').update('bc').digest('hex'));
           console.log(crypto.createHash('sha256').update('abc').digest('base64'));
           console.log(crypto.createHmac('sha256', 'Jefe').update('what do ya want for nothing?').digest('hex'));
           console.log(crypto.createHash('sha1').update(Buffer.from('616263', 'hex')).digest().toString('hex'));
           console.log(crypto.randomBytes(8).toString('hex').length, crypto.randomUUID().length);
           console.log(Buffer.from('aGk=', 'base64').toString(), Buffer.from('hi').toString('base64'));
           try { crypto.createHash('crc32'); crypto.createHash('crc32').digest('hex'); } catch (e) { console.log(e.message); }
         }];",
    );
    assert_eq!(logs[0], "900150983cd24fb0d6963f7d28e17f72");
    assert_eq!(logs[1], "ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=");
    assert_eq!(
        logs[2],
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
    assert_eq!(logs[3], "a9993e364706816aba3e25717850c26c9cd0d89d");
    assert_eq!(logs[4], "16 36");
    assert_eq!(logs[5], "hi aGk=");
    assert!(logs[6].contains("Digest method not supported: crc32"), "{logs:?}");
}

#[test]
fn fs_reads_only_inside_the_plugins_folder() {
    let root = dir();
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::write(root.join("data/greeting.txt"), "hello").unwrap();
    let logs = logs_of(
        "const fs = require('fs');
         module.exports.requestHooks = [async () => {
           console.log(fs.readFileSync('data/greeting.txt', 'utf8'), fs.readFileSync('data/greeting.txt').toString('hex'));
           console.log(fs.existsSync('data/greeting.txt'), fs.existsSync('data/nope.txt'), fs.readdirSync('data').join(','));
           console.log(fs.statSync('data').isDirectory(), fs.statSync('data/greeting.txt').size);
           for (const p of ['/etc/hostname', '../../outside.txt']) {
             try { fs.readFileSync(p, 'utf8'); console.log('read', p); } catch (e) { console.log('refused'); }
           }
           try { fs.writeFileSync('data/x', 'y'); } catch (e) { console.log(e.message); }
           try { fs.statSync('missing'); } catch (e) { console.log('no stat'); }
           console.log(await require('fs/promises').readFile('data/greeting.txt', 'utf8'));
         }];",
    );
    assert_eq!(logs[0], "hello 68656c6c6f");
    assert_eq!(logs[1], "true false greeting.txt");
    assert_eq!(logs[2], "true 5");
    assert_eq!(&logs[3..5], ["refused", "refused"]);
    assert!(logs[5].contains("plugins can only read files"), "{logs:?}");
    assert_eq!(logs[6], "no stat");
    assert_eq!(logs[7], "hello");
    assert!(!root.join("data/x").exists());
}

#[test]
fn a_plugin_can_require_another_plugin_file() {
    let p = vec![
        (
            "helper.js".to_string(),
            "module.exports.shout = (s) => s.toUpperCase();".to_string(),
        ),
        (
            "main.js".to_string(),
            "const { shout } = require('./helper');
             module.exports.requestHooks = [(c) => c.request.setHeader('X', shout('hi'))];"
                .to_string(),
        ),
    ];
    let o = request_hooks(&p, request_json("http://x", "GET", &[], ""), json!({}));
    assert_eq!(o.request["headers"][0], json!(["X", "HI"]));
}

#[test]
fn unsupported_choices_in_the_shim_say_what_is_wrong() {
    let root = dir();
    std::fs::create_dir_all(root.join("dir")).unwrap();
    std::fs::write(root.join("dir/file"), "x").unwrap();
    let logs = logs_of(
        "const crypto = require('crypto'); const fs = require('fs');
         const tryIt = (f) => { try { console.log(f()); } catch (e) { console.log('error: ' + e.message); } };
         module.exports.requestHooks = [() => {
           tryIt(() => crypto.createHmac('crc', 'k').update('d').digest('hex'));
           tryIt(() => crypto.randomBytes(-1));
           tryIt(() => Buffer.from('hi').toString('base64url'));
           tryIt(() => Buffer.from('é', 'utf8').toString('latin1').length);
           tryIt(() => Buffer.from('hi').toString('ebcdic'));
           tryIt(() => fs.readdirSync('dir/file'));
           tryIt(() => crypto.getHashes().length);
         }];",
    );
    assert!(logs[0].contains("Invalid digest: crc"), "{logs:?}");
    assert!(logs[1].contains("randomBytes takes a size"), "{logs:?}");
    assert_eq!(logs[2], "aGk");
    assert_eq!(logs[3], "2");
    assert!(logs[4].contains("Unknown encoding: ebcdic"), "{logs:?}");
    assert!(logs[5].contains("ENOTDIR"), "{logs:?}");
    assert_eq!(logs[6], "5");
}
