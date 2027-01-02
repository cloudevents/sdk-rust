use super::{PREFIX, SPEC_VERSION_HEADER};
use crate::{
    binding::header_value,
    event::SpecVersion,
    message::{
        BinaryDeserializer, BinarySerializer, Encoding, Error, MessageAttributeValue,
        MessageDeserializer, Result, StructuredDeserializer,
    },
    Event,
};
use std::convert::TryFrom;

use nats_lib as nats;

/// Returns the first value of header `name`. NATS header names are
/// case-insensitive, so names are compared ignoring ASCII case.
fn header<'a>(message: &'a nats::Message, name: &str) -> Option<&'a str> {
    message
        .headers
        .iter()
        .flat_map(|headers| headers.iter())
        .find(|(key, _)| AsRef::<str>::as_ref(*key).eq_ignore_ascii_case(name))
        .and_then(|(_, values)| values.first())
        .map(|value| value.as_str())
}

/// Whether `content_type` is `application/cloudevents`, optionally with a
/// structured syntax suffix such as `+json`.
fn is_cloudevents_content_type(content_type: &str) -> bool {
    let media_type = content_type
        .split(';')
        .next()
        .unwrap_or(content_type)
        .trim()
        .to_ascii_lowercase();
    media_type == "application/cloudevents" || media_type.starts_with("application/cloudevents+")
}

impl StructuredDeserializer for nats::Message {
    fn deserialize_structured<R: Sized, V: crate::message::StructuredSerializer<R>>(
        self,
        serializer: V,
    ) -> crate::message::Result<R> {
        serializer.set_structured_event(self.payload.to_vec())
    }
}

impl BinaryDeserializer for nats::Message {
    fn deserialize_binary<R: Sized, V: BinarySerializer<R>>(self, mut visitor: V) -> Result<R> {
        if self.encoding() != Encoding::BINARY {
            return Err(Error::WrongEncoding {});
        }

        let spec_version = SpecVersion::try_from(
            header_value::decode(
                header(&self, SPEC_VERSION_HEADER)
                    .unwrap_or_default()
                    .as_bytes(),
            )?
            .as_str(),
        )?;
        let attributes = spec_version.attribute_names();
        visitor = visitor.set_spec_version(spec_version)?;

        let mut content_type = None;
        for (name, values) in self.headers.iter().flat_map(|headers| headers.iter()) {
            let value = match values.first() {
                Some(value) => value.as_str(),
                None => continue,
            };
            let name = AsRef::<str>::as_ref(name).to_ascii_lowercase();
            if name == "content-type" {
                content_type = Some(value.to_string());
                continue;
            }
            let attribute = match name.strip_prefix(PREFIX) {
                Some(attribute) if attribute != "specversion" => attribute,
                _ => continue,
            };
            let value = MessageAttributeValue::String(header_value::decode(value.as_bytes())?);
            visitor = if attributes.contains(&attribute) {
                visitor.set_attribute(attribute, value)?
            } else {
                visitor.set_extension(attribute, value)?
            };
        }

        // The binding maps datacontenttype to ce-datacontenttype, but accept
        // Content-Type too when that header is missing.
        if let Some(content_type) = content_type {
            if header(&self, "ce-datacontenttype").is_none() {
                visitor = visitor.set_attribute(
                    "datacontenttype",
                    MessageAttributeValue::String(content_type),
                )?;
            }
        }

        if self.payload.is_empty() {
            visitor.end()
        } else {
            visitor.end_with_data(self.payload.to_vec())
        }
    }
}

impl MessageDeserializer for nats::Message {
    fn encoding(&self) -> Encoding {
        if header(self, "content-type").is_some_and(is_cloudevents_content_type) {
            Encoding::STRUCTURED
        } else if header(self, SPEC_VERSION_HEADER).is_some() {
            Encoding::BINARY
        } else {
            // Messages without CloudEvents headers, including those from
            // servers older than NATS 2.2, are in structured mode.
            Encoding::STRUCTURED
        }
    }
}

/// Trait implemented by [`nats::Message`] to enable convenient deserialization to [`Event`]
///
/// Trait sealed <https://rust-lang.github.io/api-guidelines/future-proofing.html#sealed-traits-protect-against-downstream-implementations-c-sealed>
pub trait MessageExt: private::Sealed {
    fn to_event(&self) -> Result<Event>;
}

impl MessageExt for nats::Message {
    fn to_event(&self) -> Result<Event> {
        MessageDeserializer::into_event(self.to_owned())
    }
}

mod private {
    use nats_lib as nats;

    // Sealing the MessageExt
    pub trait Sealed {}
    impl Sealed for nats::Message {}
}

#[cfg(test)]
mod tests {
    use crate::test::fixtures;
    use crate::AttributesReader;
    use nats_lib as nats;
    use serde_json::json;

    use super::*;

    #[test]
    fn test_structured_deserialize_v10() {
        let expected = fixtures::v10::full_json_data_string_extension();

        let nats_message = nats::Message {
            subject: "not_relevant".into(),
            payload: json!(expected).to_string().into_bytes().into(),
            reply: None,
            headers: None,
            status: None,
            description: None,
            length: 0,
        };

        let actual = nats_message.to_event().unwrap();

        assert_eq!(expected, actual)
    }

    #[test]
    fn test_structured_deserialize_v03() {
        let expected = fixtures::v03::full_json_data();

        let nats_message = nats::Message {
            subject: "not_relevant".into(),
            payload: json!(expected).to_string().into_bytes().into(),
            reply: None,
            headers: None,
            status: None,
            description: None,
            length: 0,
        };

        let actual = nats_message.to_event().unwrap();

        assert_eq!(expected, actual)
    }

    fn message(headers: &[(&str, &str)], payload: Vec<u8>) -> nats::Message {
        let mut header_map = nats::HeaderMap::new();
        for (name, value) in headers {
            header_map.insert(*name, *value);
        }
        nats::Message {
            subject: "not_relevant".into(),
            payload: payload.into(),
            reply: None,
            headers: Some(header_map),
            status: None,
            description: None,
            length: 0,
        }
    }

    #[test]
    fn test_binary_deserialize_v10() {
        let expected = fixtures::v10::minimal_string_extension();

        let nats_message = message(
            &[
                ("ce-specversion", "1.0"),
                ("ce-id", &fixtures::id()),
                ("ce-type", &fixtures::ty()),
                ("ce-source", &fixtures::source()),
                ("ce-someint", "10"),
            ],
            Vec::new(),
        );

        assert_eq!(expected, nats_message.to_event().unwrap())
    }

    #[test]
    fn test_binary_deserialize_ignores_header_name_case() {
        let expected = fixtures::v10::minimal_string_extension();

        let nats_message = message(
            &[
                ("Ce-SpecVersion", "%31.0"),
                ("CE-ID", &fixtures::id()),
                ("Ce-Type", &fixtures::ty()),
                ("ce-Source", &fixtures::source()),
                ("CE-SOMEINT", "10"),
            ],
            Vec::new(),
        );

        assert_eq!(expected, nats_message.to_event().unwrap())
    }

    #[test]
    fn test_binary_deserialize_percent_decodes_values() {
        let nats_message = message(
            &[
                ("ce-specversion", "1.0"),
                ("ce-id", &fixtures::id()),
                ("ce-type", &fixtures::ty()),
                ("ce-source", &fixtures::source()),
                ("ce-subject", "Euro%20%E2%82%AC%20%F0%9F%98%80"),
            ],
            Vec::new(),
        );

        let event = nats_message.to_event().unwrap();

        assert_eq!(event.subject(), Some("Euro € 😀"));
    }

    #[test]
    fn test_binary_deserialize_content_type_fallback() {
        let headers = [
            ("ce-specversion", "1.0"),
            ("ce-id", "0001"),
            ("ce-type", "test_event.test_application"),
            ("ce-source", "http://localhost/"),
            ("content-type", "text/plain"),
        ];

        let event = message(&headers, b"hello".to_vec()).to_event().unwrap();
        assert_eq!(event.datacontenttype(), Some("text/plain"));

        let mut headers = headers.to_vec();
        headers.push(("ce-datacontenttype", "application/json"));
        let event = message(&headers, b"{}".to_vec()).to_event().unwrap();
        assert_eq!(event.datacontenttype(), Some("application/json"));
    }

    #[test]
    fn test_message_without_specversion_header_is_structured() {
        let expected = fixtures::v10::full_json_data_string_extension();

        let nats_message = message(
            &[("trace-id", "abc")],
            json!(expected).to_string().into_bytes(),
        );

        assert_eq!(expected, nats_message.to_event().unwrap())
    }

    #[test]
    fn test_cloudevents_content_type_is_structured() {
        let expected = fixtures::v10::full_json_data_string_extension();

        let nats_message = message(
            &[
                (
                    "Content-Type",
                    "Application/CloudEvents+JSON; charset=utf-8",
                ),
                ("ce-specversion", "1.0"),
            ],
            json!(expected).to_string().into_bytes(),
        );

        assert_eq!(expected, nats_message.to_event().unwrap())
    }
}
