//! The native half of the plugins' `require` shim: hashing, HMAC, random bytes and encodings for `crypto`, and
//! read-only file access for `fs`, limited to the plugins folder. The JavaScript half is in the prelude.

use boa_engine::{Context, JsNativeError, JsResult, JsString, JsValue, NativeFunction, js_string};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

thread_local! {
    /// The folder `fs` may read from on this worker thread: the plugins folder of the run in progress.
    static ROOT: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Byte strings cross from JavaScript as text: plain text is its UTF-8 bytes, and text that starts with this
/// marker is hex, as the shim's `Buffer` stands for bytes.
const HEX: &str = "\u{0}hex:";

/// Give `ctx` the native functions, with `fs` limited to `root`.
pub(super) fn install(ctx: &mut Context, root: &Path) -> JsResult<()> {
    ROOT.with(|r| *r.borrow_mut() = root.canonicalize().ok());
    let fns: [(&str, usize, boa_engine::native_function::NativeFunctionPointer); 8] = [
        ("__hex", 1, utf8_hex),
        ("__hash", 2, hash),
        ("__hmac", 3, hmac),
        ("__random", 1, random),
        ("__encode", 2, encode),
        ("__read", 1, read),
        ("__list", 1, list),
        ("__stat", 1, stat),
    ];
    for (name, len, f) in fns {
        ctx.register_global_callable(JsString::from(name), len, NativeFunction::from_fn_ptr(f))?;
    }
    Ok(())
}

fn arg(args: &[JsValue], i: usize, ctx: &mut Context) -> JsResult<String> {
    Ok(args
        .get(i)
        .cloned()
        .unwrap_or_default()
        .to_string(ctx)?
        .to_std_string_escaped())
}

fn error(msg: impl Into<String>) -> boa_engine::JsError {
    JsNativeError::error().with_message(msg.into()).into()
}

fn text(s: String) -> JsValue {
    JsValue::from(JsString::from(s))
}

/// The bytes a JavaScript value stands for: hex after the marker, otherwise UTF-8.
fn bytes_of(s: &str) -> Vec<u8> {
    match s.strip_prefix(HEX) {
        Some(h) => hex_decode(h).unwrap_or_default(),
        None => s.as_bytes().to_vec(),
    }
}

fn hex_encode(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hex_decode(h: &str) -> Option<Vec<u8>> {
    if h.len() % 2 != 0 {
        return None;
    }
    (0..h.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(h.get(i..i + 2)?, 16).ok())
        .collect()
}

/// `__hex(text)`: the text's UTF-8 bytes as hex.
fn utf8_hex(_: &JsValue, args: &[JsValue], ctx: &mut Context) -> JsResult<JsValue> {
    Ok(text(hex_encode(arg(args, 0, ctx)?.as_bytes())))
}

/// `__hash(algorithm, data)`: the digest as hex.
fn hash(_: &JsValue, args: &[JsValue], ctx: &mut Context) -> JsResult<JsValue> {
    let alg = arg(args, 0, ctx)?.to_ascii_lowercase();
    let data = bytes_of(&arg(args, 1, ctx)?);
    digest(&alg, &data)
        .map(text)
        .ok_or_else(|| error(format!("Digest method not supported: {alg}")))
}

fn digest(alg: &str, data: &[u8]) -> Option<String> {
    use sha2::Digest as _;
    Some(hex_encode(&match alg {
        "md5" => md5::Md5::digest(data).to_vec(),
        "sha1" => sha1::Sha1::digest(data).to_vec(),
        "sha256" => sha2::Sha256::digest(data).to_vec(),
        "sha384" => sha2::Sha384::digest(data).to_vec(),
        "sha512" => sha2::Sha512::digest(data).to_vec(),
        _ => return None,
    }))
}

/// `__hmac(algorithm, key, data)`: the MAC as hex.
fn hmac(_: &JsValue, args: &[JsValue], ctx: &mut Context) -> JsResult<JsValue> {
    let alg = arg(args, 0, ctx)?.to_ascii_lowercase();
    let key = bytes_of(&arg(args, 1, ctx)?);
    let data = bytes_of(&arg(args, 2, ctx)?);
    mac(&alg, &key, &data)
        .map(text)
        .ok_or_else(|| error(format!("Invalid digest: {alg}")))
}

fn mac(alg: &str, key: &[u8], data: &[u8]) -> Option<String> {
    use hmac::{KeyInit, Mac};
    macro_rules! run {
        ($h:ty) => {{
            let mut m = <hmac::Hmac<$h>>::new_from_slice(key).ok()?;
            m.update(data);
            m.finalize().into_bytes().to_vec()
        }};
    }
    Some(hex_encode(&match alg {
        "md5" => run!(md5::Md5),
        "sha1" => run!(sha1::Sha1),
        "sha256" => run!(sha2::Sha256),
        "sha384" => run!(sha2::Sha384),
        "sha512" => run!(sha2::Sha512),
        _ => return None,
    }))
}

/// `__random(n)`: `n` random bytes (at most 64 KiB) as hex.
fn random(_: &JsValue, args: &[JsValue], ctx: &mut Context) -> JsResult<JsValue> {
    let n = args.first().cloned().unwrap_or_default().to_number(ctx)?;
    if !(0.0..=65536.0).contains(&n) {
        return Err(error("randomBytes takes a size from 0 to 65536"));
    }
    let n = n as usize;
    let mut out = Vec::with_capacity(n + 16);
    while out.len() < n {
        out.extend_from_slice(uuid::Uuid::new_v4().as_bytes());
    }
    out.truncate(n);
    Ok(text(hex_encode(&out)))
}

/// `__encode(hex, encoding)`: bytes in hex, written as `hex`, `base64`, `base64url`, `latin1` or `utf8`.
fn encode(_: &JsValue, args: &[JsValue], ctx: &mut Context) -> JsResult<JsValue> {
    use base64::Engine as _;
    let bytes = hex_decode(&arg(args, 0, ctx)?).ok_or_else(|| error("not hex"))?;
    let enc = arg(args, 1, ctx)?.to_ascii_lowercase();
    Ok(text(match enc.as_str() {
        "hex" => hex_encode(&bytes),
        "base64" => base64::engine::general_purpose::STANDARD.encode(&bytes),
        "base64url" => base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&bytes),
        "latin1" | "binary" => bytes.iter().map(|b| char::from(*b)).collect(),
        "utf8" | "utf-8" | "undefined" | "" => String::from_utf8_lossy(&bytes).into_owned(),
        other => return Err(error(format!("Unknown encoding: {other}"))),
    }))
}

/// A path inside the plugins folder, or why it may not be read.
fn inside(path: &str) -> Result<PathBuf, String> {
    let root = ROOT
        .with(|r| r.borrow().clone())
        .ok_or("the plugins folder is not available")?;
    let p = Path::new(path);
    let full = if p.is_absolute() { p.to_path_buf() } else { root.join(p) };
    let real = full.canonicalize().map_err(|e| format!("ENOENT: {path}: {e}"))?;
    if real.starts_with(&root) {
        Ok(real)
    } else {
        Err(format!(
            "EACCES: plugins may only read files in the plugins folder, not {path}"
        ))
    }
}

/// `__read(path)`: a file's bytes as hex.
fn read(_: &JsValue, args: &[JsValue], ctx: &mut Context) -> JsResult<JsValue> {
    let path = arg(args, 0, ctx)?;
    let real = inside(&path).map_err(error)?;
    let bytes = std::fs::read(&real).map_err(|e| error(format!("EISDIR or EACCES: {path}: {e}")))?;
    Ok(text(hex_encode(&bytes)))
}

/// `__list(path)`: a folder's entry names as a JSON array.
fn list(_: &JsValue, args: &[JsValue], ctx: &mut Context) -> JsResult<JsValue> {
    let path = arg(args, 0, ctx)?;
    let real = inside(&path).map_err(error)?;
    let mut names: Vec<String> = std::fs::read_dir(&real)
        .map_err(|e| error(format!("ENOTDIR: {path}: {e}")))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(text(serde_json::to_string(&names).unwrap_or_else(|_| "[]".into())))
}

/// `__stat(path)`: `{"file": bool, "dir": bool, "size": n}` as JSON, or `null` when the path is missing or
/// outside the plugins folder.
fn stat(_: &JsValue, args: &[JsValue], ctx: &mut Context) -> JsResult<JsValue> {
    let path = arg(args, 0, ctx)?;
    let Ok(real) = inside(&path) else {
        return Ok(js_string!("null").into());
    };
    let m = std::fs::metadata(&real).map_err(|e| error(e.to_string()))?;
    Ok(text(
        serde_json::json!({"file": m.is_file(), "dir": m.is_dir(), "size": m.len()}).to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digests_and_macs_match_known_values() {
        assert_eq!(digest("md5", b"abc").unwrap(), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            digest("sha1", b"abc").unwrap(),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert!(digest("sha256", b"").unwrap().starts_with("e3b0c442"));
        assert_eq!(digest("sha384", b"").unwrap().len(), 96);
        assert_eq!(digest("sha512", b"").unwrap().len(), 128);
        assert!(digest("whirlpool", b"").is_none());
        // RFC 4231 test case 2.
        assert_eq!(
            mac("sha256", b"Jefe", b"what do ya want for nothing?").unwrap(),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        for alg in ["md5", "sha1", "sha384", "sha512"] {
            assert!(mac(alg, b"k", b"d").is_some());
        }
        assert!(mac("crc", b"k", b"d").is_none());
    }

    #[test]
    fn hex_round_trips_and_marks_bytes() {
        assert_eq!(hex_decode(&hex_encode(&[0, 255, 16])), Some(vec![0, 255, 16]));
        assert_eq!(hex_decode("abc"), None);
        assert_eq!(hex_decode("zz"), None);
        assert_eq!(bytes_of(&format!("{HEX}00ff")), vec![0, 255]);
        assert_eq!(bytes_of("hi"), b"hi");
    }
}
