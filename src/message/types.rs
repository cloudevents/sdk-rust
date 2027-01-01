use crate::event::{parse_time, time_to_rfc3339, ExtensionValue, UriReference};
use base64::prelude::*;
use jiff::Timestamp;
use std::convert::TryInto;
use std::fmt;
use url::Url;

/// Union type representing a [CloudEvent context attribute type](https://github.com/cloudevents/spec/blob/v1.0/spec.md#type-system).
#[derive(PartialEq, Eq, Debug, Clone)]
pub enum MessageAttributeValue {
    Boolean(bool),
    Integer(i64),
    String(String),
    Binary(Vec<u8>),
    Uri(Url),
    UriRef(UriReference),
    DateTime(Timestamp),
}

impl TryInto<Timestamp> for MessageAttributeValue {
    type Error = super::Error;

    fn try_into(self) -> Result<Timestamp, Self::Error> {
        match self {
            MessageAttributeValue::DateTime(d) => Ok(d),
            v => Ok(parse_time(&v.to_string())?),
        }
    }
}

impl TryInto<Url> for MessageAttributeValue {
    type Error = super::Error;

    fn try_into(self) -> Result<Url, Self::Error> {
        match self {
            MessageAttributeValue::Uri(u) => Ok(u),
            v => Ok(Url::parse(v.to_string().as_ref())?),
        }
    }
}

impl fmt::Display for MessageAttributeValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MessageAttributeValue::Boolean(b) => write!(f, "{}", b),
            MessageAttributeValue::Integer(i) => write!(f, "{}", i),
            MessageAttributeValue::String(s) => write!(f, "{}", s),
            MessageAttributeValue::Binary(v) => {
                write!(f, "{}", BASE64_STANDARD.encode(v))
            }
            MessageAttributeValue::Uri(u) => write!(f, "{}", u),
            MessageAttributeValue::UriRef(u) => write!(f, "{}", u),
            MessageAttributeValue::DateTime(d) => write!(f, "{}", time_to_rfc3339(d)),
        }
    }
}

impl From<ExtensionValue> for MessageAttributeValue {
    fn from(that: ExtensionValue) -> Self {
        match that {
            ExtensionValue::String(s) => MessageAttributeValue::String(s),
            ExtensionValue::Boolean(b) => MessageAttributeValue::Boolean(b),
            ExtensionValue::Integer(i) => MessageAttributeValue::Integer(i),
        }
    }
}

impl From<MessageAttributeValue> for ExtensionValue {
    fn from(that: MessageAttributeValue) -> Self {
        match that {
            MessageAttributeValue::Integer(i) => ExtensionValue::Integer(i),
            MessageAttributeValue::Boolean(b) => ExtensionValue::Boolean(b),
            v => ExtensionValue::String(v.to_string()),
        }
    }
}
