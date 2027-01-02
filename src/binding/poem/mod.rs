//! This module integrates the [cloudevents-sdk](https://docs.rs/cloudevents-sdk) with
//! [Poem](https://docs.rs/poem/) to easily send and receive CloudEvents.
//!
//! To deserialize an HTTP request as CloudEvent
//!
//! To echo events:
//!
//! ```rust
//! use cloudevents::Event;
//! use poem_lib as poem;
//! use poem::{handler, Route, post};
//!
//! #[handler]
//! async fn index(event: Event) -> Event {
//!     println!("received cloudevent {}", &event);
//!     event
//! }
//!
//! let app = Route::new().at("/", post(index));
//! ```
//!
//! To create event inside request handlers and send them as responses:
//!
//! ```rust
//! use cloudevents::{Event, EventBuilder, EventBuilderV10};
//! use poem_lib as poem;
//! use poem::{handler, Route, post, Result};
//! use poem::error::InternalServerError;
//! use serde_json::json;
//!
//! #[handler]
//! async fn index() -> Result<Event> {
//!     let event = EventBuilderV10::new()
//!         .id("1")
//!         .source("url://example_response/")
//!         .ty("example.ce")
//!         .data(
//!             mime::APPLICATION_JSON.to_string(),
//!             json!({
//!                 "name": "John Doe",
//!                 "age": 43,
//!                 "phones": [
//!                     "+44 1234567",
//!                     "+44 2345678"
//!                 ]
//!             }),
//!         )
//!         .build()
//!         .map_err(InternalServerError)?;
//!     Ok(event)
//! }
//!
//! let app = Route::new().at("/", post(index));
//! ```
//!
//! To receive and send a batch of CloudEvents (`application/cloudevents-batch+json`), use
//! [`EventBatch`](crate::binding::EventBatch):
//!
//! ```rust
//! use cloudevents::binding::EventBatch;
//! use poem_lib as poem;
//! use poem::{handler, Route, post};
//!
//! #[handler]
//! async fn index(batch: EventBatch) -> EventBatch {
//!     println!("received {} cloudevents", batch.0.len());
//!     batch
//! }
//!
//! let app = Route::new().at("/batch", post(index));
//! ```

mod extractor;
mod response;

#[cfg(test)]
mod tests {
    use crate::binding::EventBatch;
    use crate::test::fixtures;
    use crate::Event;
    use poem_lib::http::{Method, StatusCode};
    use poem_lib::{handler, post, Endpoint, Request, Route};

    #[handler]
    async fn echo(batch: EventBatch) -> EventBatch {
        batch
    }

    #[tokio::test]
    async fn test_event_batch_handler_round_trip() {
        let app = Route::new().at("/", post(echo));
        let expected = vec![
            fixtures::v10::minimal_string_extension(),
            fixtures::v10::full_json_data_string_extension(),
        ];

        let resp = app
            .call(
                Request::builder()
                    .method(Method::POST)
                    .header("content-type", "application/cloudevents-batch+json")
                    .body(serde_json::to_vec(&expected).unwrap()),
            )
            .await
            .unwrap();

        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers().get("content-type").unwrap(),
            "application/cloudevents-batch+json"
        );
        let body = resp.into_body().into_vec().await.unwrap();
        assert_eq!(
            expected,
            serde_json::from_slice::<Vec<Event>>(&body).unwrap()
        );
    }
}
