//! Percent-encoding, base64 and hex helpers.

pub fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn base64(input: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in input.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

pub(crate) fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = vec![];
    let (mut buf, mut bits) = (0u32, 0);
    for c in s.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'\n' | b'\r' | b' ' => continue,
            _ => return None,
        } as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Some(out)
}

pub(crate) fn pct_decode(s: &str) -> String {
    fn hex_digit(c: u8) -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    }
    // Work on bytes: slicing the string here could split a multibyte character. An iterator rather than an
    // index keeps every path moving forward, so a broken escape can never loop.
    let mut out = Vec::with_capacity(s.len());
    let mut bytes = s.as_bytes().iter();
    while let Some(&c) = bytes.next() {
        match c {
            b'%' => {
                let escape = match bytes.as_slice() {
                    [h, l, ..] => hex_digit(*h).zip(hex_digit(*l)),
                    _ => None,
                };
                if let Some((hi, lo)) = escape {
                    out.push(hi << 4 | lo);
                    bytes.nth(1);
                } else {
                    out.push(b'%');
                }
            }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod pct_tests {
    use super::pct_decode;

    #[test]
    fn decodes_escapes_and_plus_and_keeps_bad_escapes() {
        assert_eq!(pct_decode("a%20b+c"), "a b c");
        assert_eq!(pct_decode("%41%7e"), "A~");
        assert_eq!(pct_decode("100%"), "100%");
        assert_eq!(pct_decode("%4"), "%4");
        assert_eq!(pct_decode("%zz"), "%zz");
        assert_eq!(pct_decode("%4z%41"), "%4zA");
        assert_eq!(pct_decode("x%41"), "xA");
        assert_eq!(pct_decode("%+1"), "% 1", "a plus is a space, never a sign");
    }

    #[test]
    fn a_percent_before_a_multibyte_character_does_not_panic() {
        assert_eq!(pct_decode("%aé"), "%aé");
        assert_eq!(pct_decode("%é"), "%é");
        assert_eq!(pct_decode("🙂%2🙂"), "🙂%2🙂");
    }
}

#[cfg(test)]
mod base64_tests {
    use super::base64_decode;

    #[test]
    fn url_safe_characters_and_line_breaks_decode_like_standard_base64() {
        assert_eq!(base64_decode("+/8="), base64_decode("-_8="));
        assert_eq!(base64_decode("aGk=").as_deref(), Some(&b"hi"[..]));
        assert_eq!(base64_decode("aG\nk\r").as_deref(), Some(&b"hi"[..]));
        assert_eq!(base64_decode("aG k=").as_deref(), Some(&b"hi"[..]));
        assert!(
            base64_decode("a!b=").is_none(),
            "characters outside the alphabet are refused"
        );
    }
}
