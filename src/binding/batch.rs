//! HTTP batched content mode (`application/cloudevents-batch+json`), shared by
//! the web framework integrations.

use super::CLOUDEVENTS_BATCH_JSON_HEADER;
use crate::message::{Error, Result};
use crate::{AttributesReader, Event};

/// A batch of [`Event`]s, received and sent in HTTP batched content mode
/// (`application/cloudevents-batch+json`).
///
/// `Vec<Event>` can't implement the web frameworks' extractor and responder
/// traits, so handlers take and return this wrapper instead.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EventBatch(pub Vec<Event>);

impl From<Vec<Event>> for EventBatch {
    fn from(events: Vec<Event>) -> Self {
        EventBatch(events)
    }
}

impl From<EventBatch> for Vec<Event> {
    fn from(batch: EventBatch) -> Self {
        batch.0
    }
}

/// Whether `content_type` is the JSON batch media type. Type and subtype are
/// compared case-insensitively and parameters are ignored.
fn is_batch_content_type(content_type: &str) -> bool {
    content_type
        .split(';')
        .next()
        .unwrap_or(content_type)
        .trim()
        .eq_ignore_ascii_case(CLOUDEVENTS_BATCH_JSON_HEADER)
}

/// All CloudEvents in a batch must have the same `specversion` (CloudEvents
/// spec, "Event batching").
fn check_same_spec_version(events: &[Event]) -> Result<()> {
    match events.split_first() {
        Some((first, rest)) if rest.iter().any(|e| e.specversion() != first.specversion()) => {
            Err(Error::Other {
                source: "all CloudEvents in a batch must have the same specversion".into(),
            })
        }
        _ => Ok(()),
    }
}

/// Decodes a batched mode body, after checking its `Content-Type`.
pub(crate) fn events_from_body(content_type: Option<&str>, body: &[u8]) -> Result<Vec<Event>> {
    match content_type {
        Some(content_type) if is_batch_content_type(content_type) => {
            let events: Vec<Event> = serde_json::from_slice(body)?;
            check_same_spec_version(&events)?;
            Ok(events)
        }
        _ => Err(Error::WrongEncoding {}),
    }
}

/// Encodes events as a batched mode body.
pub(crate) fn events_to_body(events: &[Event]) -> Result<Vec<u8>> {
    check_same_spec_version(events)?;
    Ok(serde_json::to_vec(events)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test::fixtures;

    #[test]
    fn test_batch_content_type() {
        for content_type in [
            "application/cloudevents-batch+json",
            "Application/CloudEvents-Batch+JSON",
            "application/cloudevents-batch+json; charset=utf-8",
        ] {
            assert!(is_batch_content_type(content_type), "{}", content_type);
        }
        for content_type in [
            "application/cloudevents+json",
            "application/cloudevents-batch+jsonl",
            "application/json",
        ] {
            assert!(!is_batch_content_type(content_type), "{}", content_type);
        }
    }

    #[test]
    fn test_body_round_trip() {
        let events = vec![
            fixtures::v10::minimal_string_extension(),
            fixtures::v10::full_json_data_string_extension(),
        ];

        let body = events_to_body(&events).unwrap();

        assert_eq!(
            events,
            events_from_body(Some(CLOUDEVENTS_BATCH_JSON_HEADER), &body).unwrap()
        );
        assert_eq!(
            Vec::<Event>::new(),
            events_from_body(Some(CLOUDEVENTS_BATCH_JSON_HEADER), b"[]").unwrap()
        );
    }

    #[test]
    fn test_body_requires_batch_content_type() {
        for content_type in [None, Some("application/cloudevents+json")] {
            assert!(matches!(
                events_from_body(content_type, b"[]"),
                Err(Error::WrongEncoding {})
            ));
        }
    }

    #[test]
    fn test_batch_requires_same_spec_version() {
        let events = vec![fixtures::v10::minimal(), fixtures::v03::minimal()];

        assert!(matches!(events_to_body(&events), Err(Error::Other { .. })));

        let body = serde_json::to_vec(&events).unwrap();
        assert!(matches!(
            events_from_body(Some(CLOUDEVENTS_BATCH_JSON_HEADER), &body),
            Err(Error::Other { .. })
        ));
    }
}
