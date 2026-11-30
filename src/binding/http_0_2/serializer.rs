use std::{cell::RefCell, rc::Rc};

use crate::binding::http_0_2::builder::Builder;
use crate::binding::{
    header_value,
    http_0_2::{header_prefix, SPEC_VERSION_HEADER},
    CLOUDEVENTS_JSON_HEADER,
};
use crate::event::SpecVersion;
use crate::message::BinaryDeserializer;
use crate::message::{
    BinarySerializer, Error, MessageAttributeValue, Result, StructuredSerializer,
};
use crate::Event;
use http::Request;
use http_0_2 as http;
use std::convert::TryFrom;
use std::fmt::Debug;

macro_rules! str_to_header_value {
    ($header_value:expr) => {
        http::header::HeaderValue::from_str(&$header_value.to_string()).map_err(|e| {
            crate::message::Error::Other {
                source: Box::new(e),
            }
        })
    };
}

pub struct Serializer<T> {
    builder: Rc<RefCell<dyn Builder<T>>>,
}

impl<T> Serializer<T> {
    pub fn new<B: Builder<T> + 'static>(delegate: B) -> Serializer<T> {
        let builder = Rc::new(RefCell::new(delegate));
        Serializer { builder }
    }
}

impl<T> BinarySerializer<T> for Serializer<T> {
    fn set_spec_version(self, spec_version: SpecVersion) -> Result<Self> {
        self.builder
            .borrow_mut()
            .header(SPEC_VERSION_HEADER, str_to_header_value!(spec_version)?);
        Ok(self)
    }

    fn set_attribute(self, name: &str, value: MessageAttributeValue) -> Result<Self> {
        self.builder.borrow_mut().header(
            &header_prefix(name),
            str_to_header_value!(header_value::encode_attribute(name, &value.to_string()))?,
        );
        Ok(self)
    }

    fn set_extension(self, name: &str, value: MessageAttributeValue) -> Result<Self> {
        self.builder.borrow_mut().header(
            &header_prefix(name),
            str_to_header_value!(header_value::encode(&value.to_string()))?,
        );
        Ok(self)
    }

    fn end_with_data(self, bytes: Vec<u8>) -> Result<T> {
        self.builder.borrow_mut().body(bytes)
    }

    fn end(self) -> Result<T> {
        self.builder.borrow_mut().finish()
    }
}

impl<T> StructuredSerializer<T> for Serializer<T> {
    fn set_structured_event(self, bytes: Vec<u8>) -> Result<T> {
        let mut builder = self.builder.borrow_mut();
        builder.header(
            http::header::CONTENT_TYPE.as_str(),
            http::HeaderValue::from_static(CLOUDEVENTS_JSON_HEADER),
        );
        builder.body(bytes)
    }
}

impl<T> BinarySerializer<http::request::Request<Option<T>>> for http::request::Builder
where
    T: TryFrom<Vec<u8>>,
    <T as TryFrom<Vec<u8>>>::Error: Debug,
{
    fn set_spec_version(mut self, sv: SpecVersion) -> Result<Self> {
        self = self.header(SPEC_VERSION_HEADER, &sv.to_string());
        Ok(self)
    }

    fn set_attribute(mut self, name: &str, value: MessageAttributeValue) -> Result<Self> {
        let key = &header_prefix(name);
        self = self.header(
            key,
            header_value::encode_attribute(name, &value.to_string()).as_ref(),
        );
        Ok(self)
    }

    fn set_extension(mut self, name: &str, value: MessageAttributeValue) -> Result<Self> {
        let key = &header_prefix(name);
        self = self.header(key, header_value::encode(&value.to_string()).as_ref());
        Ok(self)
    }

    fn end_with_data(self, bytes: Vec<u8>) -> Result<http::request::Request<Option<T>>> {
        let body = T::try_from(bytes).unwrap();
        self.body(Some(body)).map_err(|e| Error::Other {
            source: Box::new(e),
        })
    }

    fn end(self) -> Result<http::request::Request<Option<T>>> {
        self.body(None).map_err(|e| Error::Other {
            source: Box::new(e),
        })
    }
}

impl<T> TryFrom<Event> for Request<Option<T>>
where
    T: TryFrom<Vec<u8>>,
    <T as TryFrom<Vec<u8>>>::Error: Debug,
{
    type Error = crate::message::Error;

    fn try_from(event: Event) -> Result<Self> {
        BinaryDeserializer::deserialize_binary(event, http::request::Builder::new())
    }
}

#[cfg(test)]
mod tests {
    use crate::test::fixtures;
    use bytes::Bytes;
    use http::Request;
    use http_0_2 as http;
    use std::convert::TryFrom;

    use crate::binding::http_0_2::{to_event, Builder, Serializer};
    use crate::message::BinaryDeserializer;
    use crate::{EventBuilder, EventBuilderV10};

    #[test]
    fn test_event_to_http_request() {
        let event = fixtures::v10::minimal_string_extension();
        let request: Request<Option<Vec<u8>>> = Request::try_from(event).unwrap();

        assert_eq!(request.headers()["ce-id"], "0001");
        assert_eq!(request.headers()["ce-type"], "test_event.test_application");
    }

    #[test]
    fn test_event_to_bytes_body() {
        let event = fixtures::v10::full_binary_json_data_string_extension();
        let request: Request<Option<Vec<u8>>> = Request::try_from(event).unwrap();

        assert_eq!(request.headers()["ce-id"], "0001");
        assert_eq!(request.headers()["ce-type"], "test_event.test_application");
        assert_eq!(
            request.body().as_ref().unwrap(),
            &Bytes::from(fixtures::json_data().to_string())
        );
    }

    fn event_with_special_characters() -> crate::Event {
        EventBuilderV10::new()
            .id("0001")
            .ty("test_event.test_application")
            .source("http://localhost/")
            .subject("Euro € 😀")
            .extension("pct", "100%")
            .extension("quote", "say \"hi\"")
            .build()
            .unwrap()
    }

    #[test]
    fn test_event_to_http_request_percent_encodes_header_values() {
        let request: Request<Option<Vec<u8>>> =
            Request::try_from(event_with_special_characters()).unwrap();

        assert_eq!(
            request.headers()["ce-subject"],
            "Euro %E2%82%AC %F0%9F%98%80"
        );
        assert_eq!(request.headers()["ce-pct"], "100%25");
        assert_eq!(request.headers()["ce-quote"], "say %22hi%22");
    }

    struct HeaderCollector(http::HeaderMap);

    impl Builder<http::HeaderMap> for HeaderCollector {
        fn header(&mut self, key: &str, value: http::header::HeaderValue) {
            self.0.insert(
                http::header::HeaderName::from_bytes(key.as_bytes()).unwrap(),
                value,
            );
        }

        fn body(&mut self, _bytes: Vec<u8>) -> crate::message::Result<http::HeaderMap> {
            Ok(std::mem::take(&mut self.0))
        }

        fn finish(&mut self) -> crate::message::Result<http::HeaderMap> {
            Ok(std::mem::take(&mut self.0))
        }
    }

    #[test]
    fn test_serializer_percent_encodes_and_round_trips() {
        let event = event_with_special_characters();
        let headers = BinaryDeserializer::deserialize_binary(
            event.clone(),
            Serializer::new(HeaderCollector(http::HeaderMap::new())),
        )
        .unwrap();

        assert_eq!(headers["ce-subject"], "Euro %E2%82%AC %F0%9F%98%80");
        assert_eq!(event, to_event(&headers, Vec::new()).unwrap());
    }

    #[test]
    fn test_content_type_is_not_percent_encoded() {
        const CONTENT_TYPE: &str = "multipart/mixed; boundary=\"frontier\"";
        let event = EventBuilderV10::new()
            .id("0001")
            .ty("test_event.test_application")
            .source("http://localhost/")
            .data(CONTENT_TYPE, b"--frontier--".to_vec())
            .build()
            .unwrap();

        let request: Request<Option<Vec<u8>>> = Request::try_from(event.clone()).unwrap();
        assert_eq!(request.headers()["content-type"], CONTENT_TYPE);

        let headers = BinaryDeserializer::deserialize_binary(
            event,
            Serializer::new(HeaderCollector(http::HeaderMap::new())),
        )
        .unwrap();
        assert_eq!(headers["content-type"], CONTENT_TYPE);
    }
}
