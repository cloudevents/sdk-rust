use crate::binding::batch::events_to_body;
use crate::binding::{header_value, EventBatch, CLOUDEVENTS_BATCH_JSON_HEADER};
use crate::{AttributesReader, Data, Event};

use bytes::Bytes;
use poem_lib::http::StatusCode;
use poem_lib::{IntoResponse, Response};

impl IntoResponse for Event {
    fn into_response(self) -> Response {
        let mut builder = Response::builder().status(StatusCode::OK);

        if let Some(dct) = self.datacontenttype() {
            builder = builder.content_type(dct);
        }

        for (key, value) in self.iter() {
            builder = builder.header(
                format!("ce-{key}").as_str(),
                header_value::encode(&value.to_string()).into_owned(),
            );
        }

        match self.data {
            Some(data) => match data {
                Data::Binary(v) => builder.body(Bytes::copy_from_slice(v.as_slice())),
                Data::String(s) => builder.body(s.clone()),
                Data::Json(j) => match serde_json::to_string(&j) {
                    Ok(s) => builder.body(s),
                    Err(e) => Response::builder()
                        .status(StatusCode::INTERNAL_SERVER_ERROR)
                        .body(e.to_string()),
                },
            },
            None => builder.finish(),
        }
    }
}

/// So that a poem handler may return an [`EventBatch`]
impl IntoResponse for EventBatch {
    fn into_response(self) -> Response {
        match events_to_body(&self.0) {
            Ok(body) => Response::builder()
                .content_type(CLOUDEVENTS_BATCH_JSON_HEADER)
                .body(body),
            Err(e) => Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::binding::EventBatch;
    use crate::test::fixtures;
    use crate::{Event, EventBuilder, EventBuilderV10};
    use poem_lib::http::StatusCode;
    use poem_lib::IntoResponse;

    #[test]
    fn test_response() {
        let input = fixtures::v10::minimal_string_extension();

        let resp = input.into_response();

        assert_eq!(
            resp.headers()
                .get("ce-specversion")
                .unwrap()
                .to_str()
                .unwrap(),
            "1.0"
        );
        assert_eq!(
            resp.headers().get("ce-id").unwrap().to_str().unwrap(),
            "0001"
        );
        assert_eq!(
            resp.headers().get("ce-type").unwrap().to_str().unwrap(),
            "test_event.test_application"
        );
        assert_eq!(
            resp.headers().get("ce-source").unwrap().to_str().unwrap(),
            "http://localhost/"
        );
        assert_eq!(
            resp.headers().get("ce-someint").unwrap().to_str().unwrap(),
            "10"
        );
    }

    #[tokio::test]
    async fn test_response_with_full_data() {
        let input = fixtures::v10::full_binary_json_data_string_extension();

        let resp = input.into_response();

        assert_eq!(
            resp.headers()
                .get("ce-specversion")
                .unwrap()
                .to_str()
                .unwrap(),
            "1.0"
        );
        assert_eq!(
            resp.headers().get("ce-id").unwrap().to_str().unwrap(),
            "0001"
        );
        assert_eq!(
            resp.headers().get("ce-type").unwrap().to_str().unwrap(),
            "test_event.test_application"
        );
        assert_eq!(
            resp.headers().get("ce-source").unwrap().to_str().unwrap(),
            "http://localhost/"
        );
        assert_eq!(
            resp.headers()
                .get("content-type")
                .unwrap()
                .to_str()
                .unwrap(),
            "application/json"
        );
        assert_eq!(
            resp.headers().get("ce-int_ex").unwrap().to_str().unwrap(),
            "10"
        );

        let body = resp.into_body().into_vec().await.unwrap();
        assert_eq!(fixtures::json_data_binary(), body);
    }

    #[test]
    fn test_response_percent_encodes_header_values() {
        let input = EventBuilderV10::new()
            .id("0001")
            .ty("test_event.test_application")
            .source("http://localhost/")
            .subject("Euro € 😀")
            .extension("pct", "100%41")
            .build()
            .unwrap();

        let resp = input.clone().into_response();

        assert_eq!(
            resp.headers().get("ce-subject").unwrap().to_str().unwrap(),
            "Euro %E2%82%AC %F0%9F%98%80"
        );
        assert_eq!(
            resp.headers().get("ce-pct").unwrap().to_str().unwrap(),
            "100%2541"
        );
        assert_eq!(
            input,
            crate::binding::http::to_event(resp.headers(), Vec::new()).unwrap()
        );
    }

    #[tokio::test]
    async fn test_batched_response() {
        for events in [
            vec![
                fixtures::v10::minimal_string_extension(),
                fixtures::v10::full_json_data_string_extension(),
            ],
            Vec::new(),
        ] {
            let resp = EventBatch(events.clone()).into_response();

            assert_eq!(resp.status(), StatusCode::OK);
            assert_eq!(
                resp.headers().get("content-type").unwrap(),
                "application/cloudevents-batch+json"
            );
            let body = resp.into_body().into_vec().await.unwrap();
            assert_eq!(events, serde_json::from_slice::<Vec<Event>>(&body).unwrap());
        }
    }

    #[tokio::test]
    async fn test_batched_response_requires_same_spec_version() {
        let events = vec![fixtures::v10::minimal(), fixtures::v03::minimal()];

        let resp = EventBatch(events).into_response();

        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            resp.into_body().into_string().await.unwrap(),
            "Other error: all CloudEvents in a batch must have the same specversion"
        );
    }
}
