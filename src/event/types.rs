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
    if let Some(dot) = s.find('.') {
        let fraction = &s[dot + 1..];
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 9 {
            return [&s[..dot + 10], &fraction[digits..]].concat().parse();
        }
    }
    s.parse()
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
