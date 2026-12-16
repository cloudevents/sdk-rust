pub mod builder;
pub mod deserializer;
mod headers;

use crate::{
    message::{Error, MessageDeserializer},
    Event,
};
use deserializer::Deserializer;
pub use headers::Headers;
mod serializer;

pub use builder::Builder;
use core::convert::TryFrom;
use http::Response;

use http;
pub use serializer::Serializer;
use std::convert::TryInto;
use std::fmt::Debug;

pub static SPEC_VERSION_HEADER: &str = "ce-specversion";

/// Turn a pile of HTTP headers and a body into a CloudEvent
pub fn to_event<'a, T: Headers<'a>>(
    headers: &'a T,
    body: Vec<u8>,
) -> std::result::Result<Event, Error> {
    MessageDeserializer::into_event(Deserializer::new(headers, body))
}

pub fn header_prefix(name: &str) -> String {
    super::header_prefix("ce-", name)
}

impl<T> TryFrom<Response<T>> for Event
where
    T: TryInto<Vec<u8>>,
    <T as TryInto<Vec<u8>>>::Error: Debug,
{
    type Error = crate::message::Error;

    fn try_from(response: Response<T>) -> Result<Self, Self::Error> {
        let headers = response.headers().to_owned();
        let body = T::try_into(response.into_body()).unwrap();

        to_event(&headers, body)
    }
}

#[cfg(test)]
mod tests {
    use crate::message::Error;
    use crate::test::fixtures;
    use crate::{AttributesReader, Data, Event};
    use core::convert::TryFrom;
    use http::Response;

    use http;

    #[test]
    fn test_response_to_event() {
        let event = fixtures::v10::minimal_string_extension();

        let response = Response::builder()
            .header("ce-id", fixtures::id())
            .header("ce-source", fixtures::source())
            .header("ce-type", fixtures::ty())
            .header("ce-specversion", "1.0")
            .header("ce-someint", "10")
            .body(Vec::new())
            .unwrap();

        assert_eq!(event, Event::try_from(response).unwrap());
    }

    #[test]
    fn test_response_to_event_percent_decodes_header_values() {
        let response = Response::builder()
            .header("ce-id", fixtures::id())
            .header("ce-source", fixtures::source())
            .header("ce-type", fixtures::ty())
            .header("ce-specversion", "1.0")
            .header("ce-subject", "Euro%20%E2%82%AC%20%F0%9F%98%80")
            .header("ce-pct", "100%25")
            .header("ce-quoted", "\"word1    word2\"")
            .header("ce-unencoded", "100%")
            .body(Vec::new())
            .unwrap();

        let event = Event::try_from(response).unwrap();

        assert_eq!(event.subject(), Some("Euro € 😀"));
        assert_eq!(event.extension("pct").unwrap().to_string(), "100%");
        assert_eq!(
            event.extension("quoted").unwrap().to_string(),
            "word1    word2"
        );
        assert_eq!(event.extension("unencoded").unwrap().to_string(), "100%");
    }

    #[test]
    fn test_response_to_event_rejects_invalid_utf8() {
        let response = Response::builder()
            .header("ce-id", fixtures::id())
            .header("ce-source", fixtures::source())
            .header("ce-type", fixtures::ty())
            .header("ce-specversion", "1.0")
            .header("ce-subject", "a%FFb")
            .body(Vec::new())
            .unwrap();

        assert!(Event::try_from(response).is_err());
    }

    #[test]
    fn test_response_to_event_decodes_spec_version() {
        let event = fixtures::v10::minimal_string_extension();

        for spec_version in ["\"1.0\"", "%31.0", " 1.0 "] {
            let response = Response::builder()
                .header("ce-id", fixtures::id())
                .header("ce-source", fixtures::source())
                .header("ce-type", fixtures::ty())
                .header("ce-specversion", spec_version)
                .header("ce-someint", "10")
                .body(Vec::new())
                .unwrap();

            assert_eq!(
                event,
                Event::try_from(response).unwrap(),
                "ce-specversion: {:?}",
                spec_version
            );
        }
    }

    #[test]
    fn test_response_with_data_base64_header() {
        let response = Response::builder()
            .header("ce-id", fixtures::id())
            .header("ce-source", fixtures::source())
            .header("ce-type", fixtures::ty())
            .header("ce-specversion", "1.0")
            .header("ce-data_base64", "eyJrZXkiOiJvdGhlciJ9")
            .header("content-type", "application/octet-stream")
            .body(b"body".to_vec())
            .unwrap();

        let event = Event::try_from(response).unwrap();

        assert_eq!(Some(&Data::Binary(b"body".to_vec())), event.data());
        assert!(event.extension("data_base64").is_some());
        // Only the JSON format has a member with this name
        assert_eq!(
            Error::ReservedExtensionName {
                name: "data_base64".to_string()
            }
            .to_string(),
            serde_json::to_string(&event).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_response_with_data_header() {
        let response = Response::builder()
            .header("ce-id", fixtures::id())
            .header("ce-source", fixtures::source())
            .header("ce-type", fixtures::ty())
            .header("ce-specversion", "1.0")
            .header("ce-data", "other")
            .body(b"body".to_vec())
            .unwrap();

        assert!(matches!(
            Event::try_from(response),
            Err(Error::ReservedExtensionName { .. })
        ));
    }

    #[test]
    fn test_response_with_datacontentencoding_header_v03() {
        let response = Response::builder()
            .header("ce-id", fixtures::id())
            .header("ce-source", fixtures::source())
            .header("ce-type", fixtures::ty())
            .header("ce-specversion", "0.3")
            .header("ce-datacontentencoding", "base64")
            .body(Vec::new())
            .unwrap();

        assert_eq!(fixtures::v03::minimal(), Event::try_from(response).unwrap());
    }
}
