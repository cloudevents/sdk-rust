use super::{PREFIX, SPEC_VERSION_HEADER};
use crate::{
    binding::header_value,
    event::SpecVersion,
    message::{BinaryDeserializer, BinarySerializer, Error, MessageAttributeValue, Result},
    Event,
};

use nats_lib as nats;
use std::str::FromStr;

/// Helper struct containing text data bytes of JSON serialized [Event]
///
/// Implements [`AsRef`] so it can be directly passed to [`nats::Connection`](https://docs.rs/nats/0.21.0/nats/struct.Connection.html) methods as payload.
pub struct NatsCloudEvent {
    pub payload: Vec<u8>,
}

impl AsRef<[u8]> for NatsCloudEvent {
    fn as_ref(&self) -> &[u8] {
        self.payload.as_ref()
    }
}

impl NatsCloudEvent {
    pub fn from_event(event: Event) -> Result<Self> {
        match serde_json::to_vec(&event) {
            Ok(payload) => Ok(Self { payload }),
            Err(e) => Err(Error::SerdeJsonError { source: e }),
        }
    }
}

/// A CloudEvent in binary content mode: the attributes are carried in `ce-`
/// headers and the data in the payload. Binary mode needs NATS 2.2 or later.
///
/// Pass `headers` and `payload` to
/// [`publish_with_headers`](https://docs.rs/async-nats/latest/async_nats/client/struct.Client.html#method.publish_with_headers).
pub struct NatsBinaryCloudEvent {
    pub headers: nats::HeaderMap,
    pub payload: Vec<u8>,
}

impl NatsBinaryCloudEvent {
    pub fn from_event(event: Event) -> Result<Self> {
        BinaryDeserializer::deserialize_binary(
            event,
            NatsBinaryCloudEvent {
                headers: nats::HeaderMap::new(),
                payload: Vec::new(),
            },
        )
    }
}

impl BinarySerializer<NatsBinaryCloudEvent> for NatsBinaryCloudEvent {
    fn set_spec_version(mut self, spec_version: SpecVersion) -> Result<Self> {
        self.headers
            .insert(SPEC_VERSION_HEADER, spec_version.to_string());
        Ok(self)
    }

    fn set_attribute(mut self, name: &str, value: MessageAttributeValue) -> Result<Self> {
        // `HeaderMap::insert` doesn't check names. A space or a line break in an
        // extension name would corrupt the message or add another header.
        let name = nats::HeaderName::from_str(&[PREFIX, name].concat())
            .map_err(|e| Error::Other { source: e.into() })?;
        self.headers.insert(
            name,
            header_value::encode_nats(&value.to_string()).into_owned(),
        );
        Ok(self)
    }

    fn set_extension(self, name: &str, value: MessageAttributeValue) -> Result<Self> {
        self.set_attribute(name, value)
    }

    fn end_with_data(mut self, bytes: Vec<u8>) -> Result<Self> {
        self.payload = bytes;
        Ok(self)
    }

    fn end(self) -> Result<Self> {
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binding::nats::MessageExt;
    use crate::test::fixtures;
    use crate::{EventBuilder, EventBuilderV10};

    #[test]
    fn test_binary_serialize_headers_and_payload() {
        let event = EventBuilderV10::new()
            .id("0001")
            .ty("test_event.test_application")
            .source("http://localhost/")
            .subject("Euro € 😀")
            .extension("someint", "10")
            .data("text/plain", "hello")
            .build()
            .unwrap();

        let binary = NatsBinaryCloudEvent::from_event(event).unwrap();
        let header = |name: &str| binary.headers.get(name).unwrap().as_str().to_string();

        assert_eq!(header("ce-specversion"), "1.0");
        assert_eq!(header("ce-id"), "0001");
        assert_eq!(header("ce-type"), "test_event.test_application");
        assert_eq!(header("ce-source"), "http://localhost/");
        assert_eq!(header("ce-subject"), "Euro%20%E2%82%AC%20%F0%9F%98%80");
        assert_eq!(header("ce-someint"), "10");
        assert_eq!(header("ce-datacontenttype"), "text/plain");
        assert_eq!(binary.payload, b"hello");
    }

    #[test]
    fn test_binary_serialize_invalid_extension_name() {
        for name in ["my ext", "my:ext", "my\r\nce-id"] {
            let event = EventBuilderV10::new()
                .id("0001")
                .ty("test_event.test_application")
                .source("http://localhost/")
                .extension(name, "value")
                .build()
                .unwrap();

            assert!(NatsBinaryCloudEvent::from_event(event).is_err());
        }
    }

    #[test]
    fn test_binary_round_trip() {
        let with_special_characters = EventBuilderV10::new()
            .id("0001")
            .ty("test_event.test_application")
            .source("http://localhost/")
            .subject("Euro € 😀")
            .extension("quote", "say \"hi\" 100%")
            .build()
            .unwrap();

        for event in [
            fixtures::v10::minimal_string_extension(),
            fixtures::v10::full_binary_json_data_string_extension(),
            fixtures::v03::minimal(),
            with_special_characters,
        ] {
            let binary = NatsBinaryCloudEvent::from_event(event.clone()).unwrap();
            let nats_message = nats::Message {
                subject: "not_relevant".into(),
                payload: binary.payload.into(),
                reply: None,
                headers: Some(binary.headers),
                status: None,
                description: None,
                length: 0,
            };

            assert_eq!(event, nats_message.to_event().unwrap());
        }
    }
}
