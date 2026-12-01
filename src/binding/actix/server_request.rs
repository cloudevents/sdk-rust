use crate::binding::batch::events_from_body;
use crate::binding::http_0_2::{to_event, Headers};
use crate::binding::EventBatch;
use crate::Event;
use actix_web::dev::Payload;
use actix_web::web::BytesMut;
use actix_web::{web, HttpRequest};
use async_trait::async_trait;
use futures::{future::LocalBoxFuture, FutureExt, StreamExt};
use http::header::{AsHeaderName, HeaderName, HeaderValue};
use http_0_2 as http;

/// Implement Headers for the actix HeaderMap
impl<'a> Headers<'a> for actix_http::header::HeaderMap {
    type Iterator = Box<dyn Iterator<Item = (&'a HeaderName, &'a HeaderValue)> + 'a>;
    fn get<K: AsHeaderName>(&self, key: K) -> Option<&HeaderValue> {
        self.get(key.as_str())
    }
    fn iter(&'a self) -> Self::Iterator {
        Box::new(self.iter())
    }
}

/// Method to transform an incoming [`HttpRequest`] to [`Event`].
pub async fn request_to_event(
    req: &HttpRequest,
    mut payload: web::Payload,
) -> std::result::Result<Event, actix_web::error::Error> {
    let mut bytes = BytesMut::new();
    while let Some(item) = payload.next().await {
        bytes.extend_from_slice(&item?);
    }
    to_event(req.headers(), bytes.to_vec()).map_err(actix_web::error::ErrorBadRequest)
}

fn content_type(req: &HttpRequest) -> Option<&str> {
    req.headers()
        .get(actix_web::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
}

/// Method to transform an incoming [`HttpRequest`] in batched content mode to a [`Vec<Event>`].
pub async fn request_to_events(
    req: &HttpRequest,
    mut payload: web::Payload,
) -> std::result::Result<Vec<Event>, actix_web::error::Error> {
    let mut bytes = BytesMut::new();
    while let Some(item) = payload.next().await {
        bytes.extend_from_slice(&item?);
    }
    events_from_body(content_type(req), &bytes).map_err(actix_web::error::ErrorBadRequest)
}

/// So that an actix-web handler may take an Event parameter
impl actix_web::FromRequest for Event {
    type Error = actix_web::Error;
    type Future = LocalBoxFuture<'static, std::result::Result<Self, Self::Error>>;

    fn from_request(r: &HttpRequest, p: &mut Payload) -> Self::Future {
        let request = r.to_owned();
        bytes::Bytes::from_request(&request, p)
            .map(move |bytes| match bytes {
                Ok(b) => to_event(request.headers(), b.to_vec())
                    .map_err(actix_web::error::ErrorBadRequest),
                Err(e) => Err(e),
            })
            .boxed_local()
    }
}

/// So that an actix-web handler may take an [`EventBatch`] parameter
impl actix_web::FromRequest for EventBatch {
    type Error = actix_web::Error;
    type Future = LocalBoxFuture<'static, std::result::Result<Self, Self::Error>>;

    fn from_request(r: &HttpRequest, p: &mut Payload) -> Self::Future {
        let request = r.to_owned();
        bytes::Bytes::from_request(&request, p)
            .map(move |bytes| match bytes {
                Ok(b) => events_from_body(content_type(&request), &b)
                    .map(EventBatch)
                    .map_err(actix_web::error::ErrorBadRequest),
                Err(e) => Err(e),
            })
            .boxed_local()
    }
}

/// Extension Trait for [`HttpRequest`] which acts as a wrapper for the function [`request_to_event()`].
///
/// This trait is sealed and cannot be implemented for types outside of this crate.
#[async_trait(?Send)]
pub trait HttpRequestExt: private::Sealed {
    /// Convert this [`HttpRequest`] into an [`Event`].
    async fn to_event(
        &self,
        mut payload: web::Payload,
    ) -> std::result::Result<Event, actix_web::error::Error>;

    /// Convert this [`HttpRequest`] in batched content mode into a [`Vec<Event>`].
    async fn to_events(
        &self,
        mut payload: web::Payload,
    ) -> std::result::Result<Vec<Event>, actix_web::error::Error>;
}

#[async_trait(?Send)]
impl HttpRequestExt for HttpRequest {
    async fn to_event(
        &self,
        payload: web::Payload,
    ) -> std::result::Result<Event, actix_web::error::Error> {
        request_to_event(self, payload).await
    }

    async fn to_events(
        &self,
        payload: web::Payload,
    ) -> std::result::Result<Vec<Event>, actix_web::error::Error> {
        request_to_events(self, payload).await
    }
}

mod private {
    // Sealing the RequestExt
    pub trait Sealed {}
    impl Sealed for actix_web::HttpRequest {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{test, FromRequest};

    use crate::test::fixtures;
    use serde_json::json;

    async fn to_event(req: &HttpRequest, mut payload: Payload) -> Event {
        web::Payload::from_request(req, &mut payload)
            .then(|p| req.to_event(p.unwrap()))
            .await
            .unwrap()
    }

    #[actix_rt::test]
    async fn test_request() {
        let expected = fixtures::v10::minimal_string_extension();

        let (req, payload) = test::TestRequest::post()
            .insert_header(("ce-specversion", "1.0"))
            .insert_header(("ce-id", "0001"))
            .insert_header(("ce-type", "test_event.test_application"))
            .insert_header(("ce-source", "http://localhost/"))
            .insert_header(("ce-someint", "10"))
            .to_http_parts();

        assert_eq!(expected, to_event(&req, payload).await);
    }

    #[actix_rt::test]
    async fn test_request_with_full_data() {
        let expected = fixtures::v10::full_binary_json_data_string_extension();

        let (req, payload) = test::TestRequest::post()
            .insert_header(("ce-specversion", "1.0"))
            .insert_header(("ce-id", "0001"))
            .insert_header(("ce-type", "test_event.test_application"))
            .insert_header(("ce-subject", "cloudevents-sdk"))
            .insert_header(("ce-source", "http://localhost/"))
            .insert_header(("ce-time", fixtures::time().to_rfc3339()))
            .insert_header(("ce-string_ex", "val"))
            .insert_header(("ce-int_ex", "10"))
            .insert_header(("ce-bool_ex", "true"))
            .insert_header(("content-type", "application/json"))
            .set_json(fixtures::json_data())
            .to_http_parts();

        assert_eq!(expected, to_event(&req, payload).await);
    }

    #[actix_rt::test]
    async fn test_structured_request_with_full_data() {
        let payload = json!({
            "specversion": "1.0",
            "id": "0001",
            "type": "test_event.test_application",
            "subject": "cloudevents-sdk",
            "source": "http://localhost/",
            "time": fixtures::time().to_rfc3339(),
            "string_ex": "val",
            "int_ex": "10",
            "bool_ex": "true",
            "datacontenttype": "application/json",
            "data": fixtures::json_data()
        });
        let bytes = serde_json::to_string(&payload).expect("Failed to serialize test data to json");

        let expected = fixtures::v10::full_json_data_string_extension();

        let (req, payload) = test::TestRequest::post()
            .insert_header(("content-type", "application/cloudevents+json"))
            .set_payload(bytes)
            .to_http_parts();

        assert_eq!(expected, to_event(&req, payload).await);
    }

    fn batch() -> Vec<Event> {
        vec![
            fixtures::v10::minimal_string_extension(),
            fixtures::v10::full_json_data_string_extension(),
        ]
    }

    #[actix_rt::test]
    async fn test_batched_request() {
        let expected = batch();

        for content_type in [
            "application/cloudevents-batch+json",
            "Application/CloudEvents-Batch+JSON; charset=utf-8",
        ] {
            let (req, mut payload) = test::TestRequest::post()
                .insert_header(("content-type", content_type))
                .set_payload(serde_json::to_vec(&expected).unwrap())
                .to_http_parts();
            let payload = web::Payload::from_request(&req, &mut payload)
                .await
                .unwrap();

            assert_eq!(expected, req.to_events(payload).await.unwrap());
        }
    }

    #[actix_rt::test]
    async fn test_batched_request_requires_batch_content_type() {
        let (req, mut payload) = test::TestRequest::post()
            .insert_header(("content-type", "application/cloudevents+json"))
            .set_payload("[]")
            .to_http_parts();
        let payload = web::Payload::from_request(&req, &mut payload)
            .await
            .unwrap();

        let error = req.to_events(payload).await.unwrap_err();

        assert_eq!(
            error.as_response_error().status_code(),
            actix_web::http::StatusCode::BAD_REQUEST
        );
    }

    #[actix_rt::test]
    async fn test_event_batch_extractor() {
        let expected = batch();

        let (req, mut payload) = test::TestRequest::post()
            .insert_header(("content-type", "application/cloudevents-batch+json"))
            .set_payload(serde_json::to_vec(&expected).unwrap())
            .to_http_parts();

        assert_eq!(
            expected,
            EventBatch::from_request(&req, &mut payload)
                .await
                .unwrap()
                .0
        );
    }

    #[actix_rt::test]
    async fn test_event_batch_handler_round_trip() {
        let app = test::init_service(
            actix_web::App::new().route("/", web::post().to(|batch: EventBatch| async { batch })),
        )
        .await;
        let expected = batch();

        let response = test::call_service(
            &app,
            test::TestRequest::post()
                .insert_header(("content-type", "application/cloudevents-batch+json"))
                .set_payload(serde_json::to_vec(&expected).unwrap())
                .to_request(),
        )
        .await;

        assert_eq!(
            response.headers().get("content-type").unwrap(),
            "application/cloudevents-batch+json"
        );
        let body = test::read_body(response).await;
        assert_eq!(
            expected,
            serde_json::from_slice::<Vec<Event>>(&body).unwrap()
        );
    }

    #[actix_rt::test]
    async fn test_batched_request_requires_same_spec_version() {
        let events = vec![fixtures::v10::minimal(), fixtures::v03::minimal()];

        let (req, mut payload) = test::TestRequest::post()
            .insert_header(("content-type", "application/cloudevents-batch+json"))
            .set_payload(serde_json::to_vec(&events).unwrap())
            .to_http_parts();
        let error = EventBatch::from_request(&req, &mut payload)
            .await
            .unwrap_err();

        assert_eq!(
            error.as_response_error().status_code(),
            actix_web::http::StatusCode::BAD_REQUEST
        );
    }
}
