use jiff::{tz::Offset, Timestamp};
use url::Url;

/// Trait to define conversion to [`Url`]
pub trait TryIntoUrl {
    fn into_url(self) -> Result<Url, url::ParseError>;
}

impl TryIntoUrl for Url {
    fn into_url(self) -> Result<Url, url::ParseError> {
        Ok(self)
    }
}

impl TryIntoUrl for &str {
    fn into_url(self) -> Result<Url, url::ParseError> {
        Url::parse(self)
    }
}

impl TryIntoUrl for String {
    fn into_url(self) -> Result<Url, url::ParseError> {
        self.as_str().into_url()
    }
}

/// Trait to define conversion to [`Timestamp`]
///
/// Strings are parsed as RFC 3339. A [`Timestamp`] ends at
/// `9999-12-30T22:00:00.999999999Z`, later times are an error.
pub trait TryIntoTime {
    fn into_time(self) -> Result<Timestamp, jiff::Error>;
}

impl TryIntoTime for Timestamp {
    fn into_time(self) -> Result<Timestamp, jiff::Error> {
        Ok(self)
    }
}

impl TryIntoTime for &str {
    fn into_time(self) -> Result<Timestamp, jiff::Error> {
        parse_time(self)
    }
}

impl TryIntoTime for String {
    fn into_time(self) -> Result<Timestamp, jiff::Error> {
        self.as_str().into_time()
    }
}

/// Parses an RFC 3339 timestamp. Fractional second digits past the ninth are dropped, like
/// chrono did.
pub(crate) fn parse_time(s: &str) -> Result<Timestamp, jiff::Error> {
    if !is_rfc3339(s.as_bytes()) {
        return Err(jiff::Error::from_args(format_args!(
            "{:?} is not an RFC 3339 timestamp",
            s
        )));
    }
    if let Some(dot) = s.find('.') {
        let fraction = &s[dot + 1..];
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 9 {
            return [&s[..dot + 10], &fraction[digits..]].concat().parse();
        }
    }
    s.parse()
}

/// Whether `s` has the form of an RFC 3339 `date-time`. jiff also parses other ISO 8601 forms,
/// like `20200101T000000Z` or a time without seconds.
fn is_rfc3339(s: &[u8]) -> bool {
    if s.len() < 20 {
        return false;
    }
    let (date_time, rest) = s.split_at(19);
    let date_time_ok = date_time.iter().enumerate().all(|(i, b)| match i {
        4 | 7 => *b == b'-',
        10 => matches!(b, b'T' | b't' | b' '),
        13 | 16 => *b == b':',
        _ => b.is_ascii_digit(),
    });
    let offset = match rest.split_first() {
        Some((b'.', fraction)) => {
            let digits = fraction.iter().take_while(|b| b.is_ascii_digit()).count();
            if digits == 0 {
                return false;
            }
            &fraction[digits..]
        }
        _ => rest,
    };
    date_time_ok
        && match offset {
            [b'Z' | b'z'] => true,
            [b'+' | b'-', h @ .., b':', m1, m2] => {
                matches!(h, [b'0' | b'1', b'0'..=b'9'] | [b'2', b'0'..=b'3'])
                    && m1.is_ascii_digit()
                    && m2.is_ascii_digit()
            }
            _ => false,
        }
}

/// Number of fractional second digits to write for `time`: none, 3, 6 or 9, like chrono did.
pub(crate) fn subsec_digits(time: &Timestamp) -> usize {
    match time.subsec_nanosecond() {
        0 => 0,
        n if n % 1_000_000 == 0 => 3,
        n if n % 1_000 == 0 => 6,
        _ => 9,
    }
}

/// Formats `time` with a `+00:00` offset, like chrono's `to_rfc3339` did.
pub(crate) fn time_to_rfc3339(time: &Timestamp) -> String {
    format!(
        "{:.*}",
        subsec_digits(time),
        time.display_with_offset(Offset::UTC)
    )
}

/// The URI-reference type.
///
/// The URI reference can be a URI, or just a relative path.
///
/// As the [`url::Url`] type can only represent an absolute URL, we are falling back to a string
/// here.
///
/// Also see:
/// * <https://github.com/cloudevents/spec/blob/v1.0.1/spec.md#type-system>
/// * <https://tools.ietf.org/html/rfc3986#section-4.1>
pub type UriReference = String;
