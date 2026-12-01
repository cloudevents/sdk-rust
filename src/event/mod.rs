//! Provides [`Event`] data structure, [`EventBuilder`] and other facilities to work with [`Event`].

mod attributes;
mod builder;
mod data;
mod extensions;
#[macro_use]
mod format;
mod message;
mod spec_version;
mod typed;
mod types;

pub use attributes::Attributes;
pub use attributes::{AttributeValue, AttributesReader, AttributesWriter};
pub use builder::Error as EventBuilderError;
pub use builder::EventBuilder;
pub use data::Data;
pub use extensions::ExtensionValue;
pub(crate) use message::EventBinarySerializer;
pub(crate) use message::EventStructuredSerializer;
pub use spec_version::SpecVersion;
pub use spec_version::UnknownSpecVersion;
pub use typed::{CloudEventPayload, TypedEvent, TypedEventError};
pub(crate) use types::{parse_time, time_to_rfc3339};
pub use types::{TryIntoTime, TryIntoUrl, UriReference};

mod v03;

pub use v03::Attributes as AttributesV03;
pub(crate) use v03::AttributesIntoIterator as AttributesIntoIteratorV03;
pub use v03::EventBuilder as EventBuilderV03;
pub(crate) use v03::EventFormatDeserializer as EventFormatDeserializerV03;
pub(crate) use v03::EventFormatSerializer as EventFormatSerializerV03;

mod v10;

pub use v10::Attributes as AttributesV10;
pub(crate) use v10::AttributesIntoIterator as AttributesIntoIteratorV10;
pub use v10::EventBuilder as EventBuilderV10;
pub(crate) use v10::EventFormatDeserializer as EventFormatDeserializerV10;
pub(crate) use v10::EventFormatSerializer as EventFormatSerializerV10;

use delegate_attr::delegate;
use jiff::Timestamp;
use std::collections::HashMap;
use std::fmt;
use url::Url;

/// Data structure that represents a [CloudEvent](https://github.com/cloudevents/spec/blob/main/cloudevents/spec.md).
/// It provides methods to get the attributes through [`AttributesReader`]
/// and write them through [`AttributesWriter`].
/// It also provides methods to read and write the [event data](https://github.com/cloudevents/spec/blob/main/cloudevents/spec.md#event-data).
///
/// You can build events using [`super::EventBuilder`]
/// ```
/// use cloudevents::*;
/// use std::convert::TryInto;
///
/// # use std::error::Error;
/// # fn main() -> Result<(), Box<dyn Error>> {
/// // Create an event using the Default trait
/// let mut e = Event::default();
/// e.set_data(
///     "application/json",
///     serde_json::json!({"hello": "world"})
/// );
///
/// // Print the event id
/// println!("Event id: {}", e.id());
///
/// // Get the event data
/// let data: Option<Data> = e.data().cloned();
/// match data {
///     Some(d) => println!("{}", d),
///     None => println!("No event data")
/// }
/// # Ok(())
/// # }
/// ```
#[derive(PartialEq, Eq, Debug, Clone)]
pub struct Event {
    pub(crate) attributes: Attributes,
    pub(crate) data: Option<Data>,
    pub(crate) extensions: HashMap<String, ExtensionValue>,
}

#[delegate(self.attributes)]
impl AttributesReader for Event {
    fn id(&self) -> &str {}
    fn source(&self) -> &UriReference {}
    fn specversion(&self) -> SpecVersion {}
    fn ty(&self) -> &str {}
    fn datacontenttype(&self) -> Option<&str> {}
    fn dataschema(&self) -> Option<&Url> {}
    fn subject(&self) -> Option<&str> {}
    fn time(&self) -> Option<&Timestamp> {}
}

#[delegate(self.attributes)]
impl AttributesWriter for Event {
    fn set_id(&mut self, id: impl Into<String>) -> String {}
    fn set_source(&mut self, source: impl Into<UriReference>) -> UriReference {}
    fn set_type(&mut self, ty: impl Into<String>) -> String {}
    fn set_subject(&mut self, subject: Option<impl Into<String>>) -> Option<String> {}
    fn set_time(&mut self, time: Option<impl Into<Timestamp>>) -> Option<Timestamp> {}
    fn set_datacontenttype(
        &mut self,
        datacontenttype: Option<impl Into<String>>,
    ) -> Option<String> {
    }
    fn set_dataschema(&mut self, dataschema: Option<impl Into<Url>>) -> Option<Url> {}
}

impl Default for Event {
    fn default() -> Self {
        Event {
            attributes: Attributes::V10(AttributesV10::default()),
            data: None,
            extensions: HashMap::default(),
        }
    }
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "CloudEvent:")?;
        self.iter()
            .try_for_each(|(name, val)| writeln!(f, "  {}: '{}'", name, val))?;
        match self.data() {
            Some(data) => write!(f, "  {}", data)?,
            None => write!(f, "  No data")?,
        }
        writeln!(f)
    }
}

impl Event {
    /// Returns an [`Iterator`] for all the available [CloudEvents Context attributes](https://github.com/cloudevents/spec/blob/main/cloudevents/spec.md#context-attributes) and extensions.
    /// Same as chaining [`Event::iter_attributes()`] and [`Event::iter_extensions()`]
    pub fn iter(&self) -> impl Iterator<Item = (&str, AttributeValue<'_>)> {
        self.iter_attributes()
            .chain(self.extensions.iter().map(|(k, v)| (k.as_str(), v.into())))
    }

    /// Returns an [`Iterator`] for all the available [CloudEvents Context attributes](https://github.com/cloudevents/spec/blob/main/cloudevents/spec.md#context-attributes), excluding extensions.
    /// This iterator does not contain the `data` field.
    pub fn iter_attributes(&self) -> impl Iterator<Item = (&str, AttributeValue<'_>)> {
        self.attributes.iter()
    }

    /// Get all the [extensions](https://github.com/cloudevents/spec/blob/main/cloudevents/spec.md#extension-context-attributes)
    pub fn iter_extensions(&self) -> impl Iterator<Item = (&str, &ExtensionValue)> {
        self.extensions.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// Get `data` from this `Event`
    pub fn data(&self) -> Option<&Data> {
        self.data.as_ref()
    }

    /// Take (`datacontenttype`, `dataschema`, `data`) from this event, leaving these fields empty
    ///
    /// ```
    /// use cloudevents::Event;
    /// use serde_json::json;
    /// use std::convert::Into;
    ///
    /// let mut e = Event::default();
    /// e.set_data("application/json", json!({}));
    ///
    /// let (datacontenttype, dataschema, data) = e.take_data();
    /// ```
    pub fn take_data(&mut self) -> (Option<String>, Option<Url>, Option<Data>) {
        (
            self.attributes.set_datacontenttype(None as Option<String>),
            self.attributes.set_dataschema(None as Option<Url>),
            self.data.take(),
        )
    }

    /// Set `data` into this `Event` with the specified `datacontenttype`.
    /// Returns the previous value of `datacontenttype` and `data`.
    ///
    /// ```
    /// use cloudevents::Event;
    /// use serde_json::json;
    /// use std::convert::Into;
    ///
    /// let mut e = Event::default();
    /// let (old_datacontenttype, old_data) = e.set_data("application/json", json!({}));
    /// ```
    pub fn set_data(
        &mut self,
        datacontenttype: impl Into<String>,
        data: impl Into<Data>,
    ) -> (Option<String>, Option<Data>) {
        (
            self.attributes.set_datacontenttype(Some(datacontenttype)),
            self.data.replace(data.into()),
        )
    }

    /// Set `data` into this `Event`, without checking if there is a `datacontenttype`.
    /// Returns the previous value of `data`.
    ///
    /// ```
    /// use cloudevents::Event;
    /// use serde_json::json;
    /// use std::convert::Into;
    ///
    /// let mut e = Event::default();
    /// let old_data = e.set_data_unchecked(json!({}));
    /// ```
    pub fn set_data_unchecked(&mut self, data: impl Into<Data>) -> Option<Data> {
        self.data.replace(data.into())
    }

    /// Get the [extension](https://github.com/cloudevents/spec/blob/main/cloudevents/spec.md#extension-context-attributes) named `extension_name`
    pub fn extension(&self, extension_name: &str) -> Option<&ExtensionValue> {
        self.extensions.get(extension_name)
    }

    /// Set the [extension](https://github.com/cloudevents/spec/blob/main/cloudevents/spec.md#extension-context-attributes) named `extension_name` with `extension_value`
    pub fn set_extension<'name, 'event: 'name>(
        &'event mut self,
        extension_name: &'name str,
        extension_value: impl Into<ExtensionValue>,
    ) {
        self.extensions
            .insert(extension_name.to_owned(), extension_value.into());
    }

    /// Remove the [extension](https://github.com/cloudevents/spec/blob/main/cloudevents/spec.md#extension-context-attributes) named `extension_name`
    pub fn remove_extension<'name, 'event: 'name>(
        &'event mut self,
        extension_name: &'name str,
    ) -> Option<ExtensionValue> {
        self.extensions.remove(extension_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::convert::TryInto;

    #[test]
    fn take_data() {
        let mut e = Event::default();
        e.set_data(
            "application/json",
            serde_json::json!({
                "hello": "world"
            }),
        );

        let (datacontenttype, dataschema, data) = e.take_data();

        assert!(datacontenttype.is_some());
        assert!(dataschema.is_none());
        assert!(data.is_some());

        assert!(e.data().is_none());
        assert!(e.dataschema().is_none());
        assert!(e.datacontenttype().is_none());
    }

    #[test]
    fn set_id() {
        let mut e = Event::default();
        e.set_id("001");

        assert_eq!(e.set_id("002"), String::from("001"));
        assert_eq!(e.id(), "002")
    }

    #[test]
    fn iter() {
        let mut e = Event::default();
        e.set_extension("aaa", "bbb");
        e.set_data(
            "application/json",
            serde_json::json!({
                "hello": "world"
            }),
        );

        let mut v: HashMap<&str, AttributeValue> = e.iter().collect();

        assert_eq!(
            v.remove("specversion"),
            Some(AttributeValue::SpecVersion(SpecVersion::V10))
        );
        assert_eq!(v.remove("aaa"), Some(AttributeValue::String("bbb")))
    }

    // The expected strings are what chrono wrote before the switch to jiff.
    #[test]
    fn time_format() {
        for (input, json, attribute) in [
            (
                "2020-03-16T11:50:00Z",
                "2020-03-16T11:50:00Z",
                "2020-03-16T11:50:00+00:00",
            ),
            (
                "2020-03-16T13:50:00+02:00",
                "2020-03-16T11:50:00Z",
                "2020-03-16T11:50:00+00:00",
            ),
            (
                "2020-03-16T06:20:00.5-05:30",
                "2020-03-16T11:50:00.500Z",
                "2020-03-16T11:50:00.500+00:00",
            ),
            (
                "2020-03-16T11:50:00.1234Z",
                "2020-03-16T11:50:00.123400Z",
                "2020-03-16T11:50:00.123400+00:00",
            ),
            (
                "2020-03-16T11:50:00.1234567Z",
                "2020-03-16T11:50:00.123456700Z",
                "2020-03-16T11:50:00.123456700+00:00",
            ),
            (
                "1969-12-31T23:59:59.9985Z",
                "1969-12-31T23:59:59.998500Z",
                "1969-12-31T23:59:59.998500+00:00",
            ),
            (
                "2020-03-16T13:50:00.12345678999+02:00",
                "2020-03-16T11:50:00.123456789Z",
                "2020-03-16T11:50:00.123456789+00:00",
            ),
        ] {
            let v10 = EventBuilderV10::new()
                .id("0001")
                .ty("example.test")
                .source("http://localhost/")
                .time(input)
                .build()
                .unwrap();
            let v03 = EventBuilderV03::from(v10.clone()).build().unwrap();

            for e in [v10, v03] {
                let serialized = serde_json::to_value(&e).unwrap();
                assert_eq!(serialized["time"], json);
                assert_eq!(
                    serde_json::from_value::<Event>(serialized.clone()).unwrap(),
                    e
                );
                let mut with_input = serialized;
                with_input["time"] = input.into();
                assert_eq!(serde_json::from_value::<Event>(with_input).unwrap(), e);

                let time = e.time().copied().unwrap();
                let from_header: Timestamp =
                    crate::message::MessageAttributeValue::String(input.to_string())
                        .try_into()
                        .unwrap();
                assert_eq!(from_header, time);
                assert_eq!(AttributeValue::Time(&time).to_string(), attribute);
                assert_eq!(
                    crate::message::MessageAttributeValue::DateTime(time).to_string(),
                    attribute
                );
            }
        }
    }

    fn event_with_time(time: &str) -> Result<Event, EventBuilderError> {
        EventBuilderV10::new()
            .id("0001")
            .ty("example.test")
            .source("http://localhost/")
            .time(time)
            .build()
    }

    #[test]
    fn time_after_timestamp_max_is_rejected() {
        let max = event_with_time("9999-12-30T22:00:00.999999999Z").unwrap();
        assert_eq!(max.time(), Some(&Timestamp::MAX));

        for time in ["9999-12-30T22:00:01Z", "9999-12-31T23:59:59Z"] {
            assert!(event_with_time(time).is_err());
            assert!(serde_json::from_value::<Event>(serde_json::json!({
                "specversion": "1.0",
                "id": "0001",
                "type": "example.test",
                "source": "http://localhost/",
                "time": time,
            }))
            .is_err());
        }
    }

    #[test]
    fn time_that_is_not_rfc3339_is_rejected() {
        for time in [
            "2020-01-01T00:00Z",
            "20200101T000000Z",
            "2020-01-01T00:00:00+0200",
            "2020-01-01T00:00:00+02",
            "2020-01-01T00:00:00+02:00:30",
            "2020-01-01T00:00:00+24:00",
            "2020-01-01T00:00:00Z[UTC]",
            "2020-01-01T00:00:00,5Z",
            "2020-01-01T00:00:00.Z",
        ] {
            assert!(event_with_time(time).is_err(), "{}", time);
            assert!(
                serde_json::from_value::<Event>(serde_json::json!({
                    "specversion": "1.0",
                    "id": "0001",
                    "type": "example.test",
                    "source": "http://localhost/",
                    "time": time,
                }))
                .is_err(),
                "{}",
                time
            );
            let from_header: Result<Timestamp, _> =
                crate::message::MessageAttributeValue::String(time.to_string()).try_into();
            assert!(from_header.is_err(), "{}", time);
        }

        for time in [
            "2020-01-01t00:00:00z",
            "2020-01-01 00:00:00Z",
            "2020-01-01T00:00:00.5-23:59",
        ] {
            assert!(event_with_time(time).is_ok(), "{}", time);
        }
    }

    #[test]
    fn leap_second_is_clamped() {
        let e = event_with_time("2016-12-31T23:59:60Z").unwrap();
        assert_eq!(
            serde_json::to_value(&e).unwrap()["time"],
            "2016-12-31T23:59:59Z"
        );
    }
}
