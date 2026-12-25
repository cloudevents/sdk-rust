use crate::binding::batch::events_from_body;
use crate::binding::http::to_event;
use crate::binding::EventBatch;
use crate::Event;

use bytes::Bytes;
use poem_lib::error::ResponseError;
use poem_lib::http::{header, StatusCode};
use poem_lib::{FromRequest, Request, RequestBody, Result};

impl ResponseError for crate::message::Error {
    fn status(&self) -> StatusCode {
        StatusCode::BAD_REQUEST
    }
}

impl<'a> FromRequest<'a> for Event {
    async fn from_request(req: &'a Request, body: &mut RequestBody) -> Result<Self> {
        Ok(to_event(req.headers(), body.take()?.into_vec().await?)?)
    }
}

/// So that a poem handler may take an [`EventBatch`] argument
impl<'a> FromRequest<'a> for EventBatch {
    async fn from_request(req: &'a Request, body: &mut RequestBody) -> Result<Self> {
        let bytes = Bytes::from_request(req, body).await?;
        let content_type = req
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok());

        Ok(EventBatch(events_from_body(content_type, &bytes)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test::fixtures;
    use poem_lib::http::Method;

    #[tokio::test]
    async fn test_request() {
        let expected = fixtures::v10::minimal_string_extension();

        let req = Request::builder()
            .method(Method::POST)
            .header("ce-specversion", "1.0")
            .header("ce-id", "0001")
            .header("ce-type", "test_event.test_application")
            .header("ce-source", "http://localhost/")
            .header("ce-someint", "10")
            .finish();
        let (req, mut body) = req.split();
        let result = Event::from_request(&req, &mut body).await.unwrap();

        assert_eq!(expected, result);
    }

    #[tokio::test]
    async fn test_bad_request() {
        let req = Request::builder()
            .method(Method::POST)
            .header("ce-specversion", "BAD SPECIFICATION")
            .header("ce-id", "0001")
            .header("ce-type", "example.test")
            .header("ce-source", "http://localhost/")
            .header("ce-someint", "10")
            .header("ce-time", fixtures::time().to_rfc3339())
            .finish();

        let (req, mut body) = req.split();
        let resp = Event::from_request(&req, &mut body).await.err().unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        assert_eq!(resp.to_string(), "Invalid specversion BAD SPECIFICATION");
    }

    #[tokio::test]
    async fn test_request_with_full_data() {
        let expected = fixtures::v10::full_binary_json_data_string_extension();

        let req = Request::builder()
            .method(Method::POST)
            .header("ce-specversion", "1.0")
            .header("ce-id", "0001")
            .header("ce-type", "test_event.test_application")
            .header("ce-source", "http://localhost/")
            .header("ce-subject", "cloudevents-sdk")
            .header("content-type", "application/json")
            .header("ce-string_ex", "val")
            .header("ce-int_ex", "10")
            .header("ce-bool_ex", "true")
            .header("ce-time", fixtures::time().to_rfc3339())
            .body(fixtures::json_data_binary());
        let (req, mut body) = req.split();
        let result = Event::from_request(&req, &mut body).await.unwrap();

        assert_eq!(expected, result);
    }

    fn batch() -> Vec<Event> {
        vec![
            fixtures::v10::minimal_string_extension(),
            fixtures::v10::full_json_data_string_extension(),
        ]
    }

    async fn to_batch(content_type: &str, body: Vec<u8>) -> Result<EventBatch> {
        let req = Request::builder()
            .method(Method::POST)
            .header("content-type", content_type)
            .body(body);
        let (req, mut body) = req.split();

        EventBatch::from_request(&req, &mut body).await
    }

    fn assert_bad_request(result: Result<EventBatch>, expected: &str) {
        let error = result.unwrap_err();

        assert_eq!(error.status(), StatusCode::BAD_REQUEST);
        assert!(error.to_string().starts_with(expected), "{}", error);
    }

    #[tokio::test]
    async fn test_batched_request() {
        for expected in [batch(), Vec::new()] {
            for content_type in [
                "application/cloudevents-batch+json",
                "Application/CloudEvents-Batch+JSON; charset=utf-8",
            ] {
                let body = serde_json::to_vec(&expected).unwrap();

                assert_eq!(expected, to_batch(content_type, body).await.unwrap().0);
            }
        }
    }

    #[tokio::test]
    async fn test_batched_request_requires_batch_content_type() {
        for content_type in [
            "application/cloudevents+json",
            "application/cloudevents-batch+jsonl",
        ] {
            assert_bad_request(
                to_batch(content_type, b"[]".to_vec()).await,
                "Wrong encoding",
            );
        }

        let (req, mut body) = Request::builder().body("[]").split();
        assert_bad_request(
            EventBatch::from_request(&req, &mut body).await,
            "Wrong encoding",
        );
    }

    #[tokio::test]
    async fn test_batched_request_requires_same_spec_version() {
        let events = vec![fixtures::v10::minimal(), fixtures::v03::minimal()];
        let body = serde_json::to_vec(&events).unwrap();

        assert_bad_request(
            to_batch("application/cloudevents-batch+json", body).await,
            "Other error: all CloudEvents in a batch must have the same specversion",
        );
    }

    #[tokio::test]
    async fn test_batched_request_with_broken_event() {
        let mut events = serde_json::to_value(batch()).unwrap();
        events[1].as_object_mut().unwrap().remove("id");
        let body = serde_json::to_vec(&events).unwrap();

        assert_bad_request(
            to_batch("application/cloudevents-batch+json", body).await,
            "Error while serializing/deserializing to json: missing field `id`",
        );
    }
}
