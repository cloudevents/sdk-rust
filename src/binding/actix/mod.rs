//! This module integrates the [cloudevents-sdk](https://docs.rs/cloudevents-sdk) with [Actix web](https://docs.rs/actix-web/) to easily send and receive CloudEvents.
//!
//! To deserialize an HTTP request as CloudEvent:
//!
//! ```
//! use cloudevents::Event;
//! use actix_web::post;
//!
//! #[post("/")]
//! async fn post_event(event: Event) -> Result<String, actix_web::Error> {
//!     println!("Received Event: {:?}", event);
//!     Ok(format!("{:?}", event))
//! }
//! ```
//!
//! For more complex applications, access the Payload directly:
//!
//! ```
//! use cloudevents::binding::actix::HttpRequestExt;
//! use actix_web::{HttpRequest, web, post};
//!
//! #[post("/")]
//! async fn post_event(req: HttpRequest, payload: web::Payload) -> Result<String, actix_web::Error> {
//!     let event = req.to_event(payload).await?;
//!     println!("Received Event: {:?}", event);
//!     Ok(format!("{:?}", event))
//! }
//! ```
//!
//! To serialize a CloudEvent to an HTTP response:
//!
//! ```
//! use actix_web::get;
//! use cloudevents::{Event, EventBuilderV10, EventBuilder};
//! use serde_json::json;
//!
//! #[get("/")]
//! async fn get_event() -> Event {
//!     let payload = json!({"hello": "world"});
//!
//!     EventBuilderV10::new()
//!         .id("0001")
//!         .ty("example.test")
//!         .source("http://localhost/")
//!         .data("application/json", payload)
//!         .extension("someint", "10")
//!         .build()
//!         .unwrap()
//! }
//! ```
//!
//! For more complex applications, use the HTTP response builder extension:
//!
//! ```
//! use cloudevents::binding::actix::HttpResponseBuilderExt;
//! use actix_web::{get, HttpResponse};
//! use cloudevents::{EventBuilderV10, EventBuilder};
//! use serde_json::json;
//!
//! #[get("/")]
//! async fn get_event() -> Result<HttpResponse, actix_web::Error> {
//!     HttpResponse::Ok()
//!         .event(
//!             EventBuilderV10::new()
//!                 .id("0001")
//!                 .ty("example.test")
//!                 .source("http://localhost/")
//!                 .data("application/json", json!({"hello": "world"}))
//!                 .build()
//!                 .expect("No error while building the event"),
//!         )
//! }
//! ```
//!
//! To receive and send a batch of CloudEvents (`application/cloudevents-batch+json`), use
//! [`EventBatch`](crate::binding::EventBatch):
//!
//! ```
//! use cloudevents::binding::EventBatch;
//! use actix_web::post;
//!
//! #[post("/batch")]
//! async fn post_batch(batch: EventBatch) -> EventBatch {
//!     println!("Received {} events", batch.0.len());
//!     batch
//! }
//! ```
#![deny(rustdoc::broken_intra_doc_links)]

mod server_request;
mod server_response;

pub use server_request::request_to_event;
pub use server_request::request_to_events;
pub use server_request::HttpRequestExt;
pub use server_response::event_to_response;
pub use server_response::events_to_response;
pub use server_response::HttpResponseBuilderExt;
