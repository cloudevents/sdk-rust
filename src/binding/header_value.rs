//! Percent-encoding of CloudEvents attribute values carried in HTTP and NATS
//! headers, as described in section 3.1.3.2 of the HTTP and NATS protocol
//! bindings.
//!
//! For HTTP the behaviour mirrors the Go SDK (cloudevents/sdk-go#1356) so that
//! the two SDKs produce and accept the same header values.

use crate::message::{Error, Result};
use std::borrow::Cow;

const UPPER_HEX: &[u8; 16] = b"0123456789ABCDEF";

/// Percent-encodes an attribute value for use as an HTTP header value.
///
/// Bytes outside the printable ASCII range (U+0021-U+007E) are encoded, along
/// with `%` and `"`. Spaces are only encoded when leading or trailing, since
/// HTTP trims whitespace around a field value but preserves it inside.
pub(crate) fn encode(value: &str) -> Cow<'_, str> {
    let bytes = value.as_bytes();
    let first = bytes.iter().position(|&b| b != b' ').unwrap_or(bytes.len());
    let last = bytes
        .iter()
        .rposition(|&b| b != b' ')
        .map_or(first, |i| i + 1);
    let keep = |i: usize, b: u8| {
        (b == b' ' && i >= first && i < last) || (b > 0x20 && b < 0x7f && b != b'%' && b != b'"')
    };

    if bytes.iter().enumerate().all(|(i, &b)| keep(i, b)) {
        return Cow::Borrowed(value);
    }

    let mut out = String::with_capacity(bytes.len() + 8);
    for (i, &b) in bytes.iter().enumerate() {
        if keep(i, b) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(UPPER_HEX[(b >> 4) as usize] as char);
            out.push(UPPER_HEX[(b & 0x0f) as usize] as char);
        }
    }
    Cow::Owned(out)
}

/// Percent-encodes an attribute value for use as a NATS header value.
///
/// Unlike HTTP, section 3.1.3.2 of the NATS protocol binding requires every
/// space to be encoded, not only leading and trailing ones.
#[cfg(feature = "nats")]
pub(crate) fn encode_nats(value: &str) -> Cow<'_, str> {
    match encode(value) {
        Cow::Borrowed(v) if !v.contains(' ') => Cow::Borrowed(v),
        v => Cow::Owned(v.replace(' ', "%20")),
    }
}

/// Encodes the value of attribute `name` for its HTTP header.
///
/// `datacontenttype` is carried in `Content-Type` rather than in a `ce-` header,
/// so its value is passed through unchanged.
#[cfg(any(
    feature = "http-binding",
    feature = "http-0-2-binding",
    feature = "actix",
    feature = "reqwest",
    feature = "warp",
    feature = "axum",
    feature = "poem"
))]
pub(crate) fn encode_attribute<'a>(name: &str, value: &'a str) -> Cow<'a, str> {
    if name == "datacontenttype" {
        Cow::Borrowed(value)
    } else {
        encode(value)
    }
}

/// Decodes an HTTP header value into an attribute value.
///
/// Leading and trailing whitespace is trimmed, double quotes that group text
/// are removed (honouring backslash escapes inside them), and a single round of
/// percent-decoding is applied. A `%` that is not followed by two hex digits is
/// kept as is, so values from senders that do not percent-encode still decode.
/// The decoded value must be valid UTF-8.
pub(crate) fn decode(value: &[u8]) -> Result<String> {
    let value = trim(value);

    let unquoted: Cow<'_, [u8]> = if value.contains(&b'"') {
        let mut out = Vec::with_capacity(value.len());
        let mut in_quote = false;
        let mut i = 0;
        while i < value.len() {
            match value[i] {
                b'"' => in_quote = !in_quote,
                b'\\' if in_quote && i + 1 < value.len() => {
                    i += 1;
                    out.push(value[i]);
                }
                b => out.push(b),
            }
            i += 1;
        }
        Cow::Owned(out)
    } else {
        Cow::Borrowed(value)
    };

    let mut out = Vec::with_capacity(unquoted.len());
    let mut i = 0;
    while i < unquoted.len() {
        let b = unquoted[i];
        if b == b'%' && i + 2 < unquoted.len() {
            if let (Some(hi), Some(lo)) = (unhex(unquoted[i + 1]), unhex(unquoted[i + 2])) {
                out.push(hi << 4 | lo);
                i += 3;
                continue;
            }
        }
        out.push(b);
        i += 1;
    }

    String::from_utf8(out).map_err(|e| Error::Other {
        source: Box::new(e),
    })
}

fn trim(value: &[u8]) -> &[u8] {
    let is_ws = |b: &u8| *b == b' ' || *b == b'\t';
    let start = value.iter().position(|b| !is_ws(b)).unwrap_or(value.len());
    let end = value
        .iter()
        .rposition(|b| !is_ws(b))
        .map_or(start, |i| i + 1);
    &value[start..end]
}

fn unhex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{decode, encode};

    #[test]
    fn encode_leaves_printable_ascii_alone() {
        for v in [
            "0001",
            "http://localhost/",
            "test_event.test_application",
            "a b",
        ] {
            assert_eq!(encode(v), v);
        }
    }

    #[test]
    fn encode_escapes_required_characters() {
        let cases = [
            ("100%", "100%25"),
            ("say \"hi\"", "say %22hi%22"),
            (" padded ", "%20padded%20"),
            ("   ", "%20%20%20"),
            ("tab\there", "tab%09here"),
            ("Euro € 😀", "Euro %E2%82%AC %F0%9F%98%80"),
            ("caf\u{e9}", "caf%C3%A9"),
            ("del\u{7f}", "del%7F"),
        ];
        for (input, expected) in cases {
            assert_eq!(encode(input), expected, "encoding {:?}", input);
        }
    }

    #[test]
    fn decode_handles_percent_encoding() {
        let cases = [
            ("Euro%20%E2%82%AC%20%F0%9F%98%80", "Euro € 😀"),
            ("a%20b", "a b"),
            ("100%25", "100%"),
            ("caf%c3%a9", "café"),
            ("100%", "100%"),
            ("100%4", "100%4"),
            ("100%zz", "100%zz"),
            ("plain", "plain"),
        ];
        for (input, expected) in cases {
            assert_eq!(
                decode(input.as_bytes()).unwrap(),
                expected,
                "decoding {:?}",
                input
            );
        }
    }

    #[test]
    fn decode_handles_quoted_strings_and_whitespace() {
        let cases = [
            ("  value  ", "value"),
            ("\tvalue\t", "value"),
            ("\"word1    word2\"", "word1    word2"),
            ("\"say \\\"hi\\\"\"", "say \"hi\""),
            ("\"a%20b\"", "a b"),
        ];
        for (input, expected) in cases {
            assert_eq!(
                decode(input.as_bytes()).unwrap(),
                expected,
                "decoding {:?}",
                input
            );
        }
    }

    #[test]
    fn decode_rejects_invalid_utf8() {
        assert!(decode(b"a%FFb").is_err());
        assert!(decode(b"a\xffb").is_err());
    }

    #[test]
    fn decode_accepts_unencoded_utf8() {
        assert_eq!(decode("café".as_bytes()).unwrap(), "café");
    }

    #[test]
    fn round_trip() {
        for v in [
            "",
            "plain",
            "a b",
            " lead",
            "trail ",
            "100%",
            "100%41",
            "say \"hi\"",
            "Euro € 😀",
            "\u{1}\u{1f}\u{7f}\u{9f}",
        ] {
            assert_eq!(
                decode(encode(v).as_bytes()).unwrap(),
                v,
                "round trip of {:?}",
                v
            );
        }
    }
}
