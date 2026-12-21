//! Provides protocol binding implementations for [`crate::Event`].

#[cfg_attr(docsrs, doc(cfg(feature = "actix")))]
#[cfg(feature = "actix")]
pub mod actix;
#[cfg_attr(docsrs, doc(cfg(feature = "axum")))]
#[cfg(feature = "axum")]
pub mod axum;
#[cfg_attr(docsrs, doc(cfg(feature = "fe2o3-amqp")))]
#[cfg(feature = "fe2o3-amqp")]
pub mod fe2o3_amqp;

#[cfg_attr(
    docsrs,
    doc(cfg(any(
        feature = "http-binding",
        feature = "reqwest",
        feature = "axum",
        feature = "poem"
    )))
)]
#[cfg(any(
    feature = "http-binding",
    feature = "reqwest",
    feature = "axum",
    feature = "poem"
))]
pub mod http;

#[cfg_attr(
    docsrs,
    doc(cfg(any(feature = "http-0-2-binding", feature = "actix", feature = "warp",)))
)]
#[cfg(any(feature = "http-0-2-binding", feature = "actix", feature = "warp",))]
pub mod http_0_2;
#[cfg_attr(docsrs, doc(cfg(feature = "nats")))]
#[cfg(feature = "nats")]
pub mod nats;
#[cfg_attr(docsrs, doc(cfg(feature = "paho_mqtt")))]
#[cfg(feature = "paho_mqtt")]
pub mod paho_mqtt;
#[cfg_attr(docsrs, doc(cfg(feature = "poem")))]
#[cfg(feature = "poem")]
pub mod poem;
#[cfg_attr(docsrs, doc(cfg(feature = "rdkafka")))]
#[cfg(feature = "rdkafka")]
pub mod rdkafka;
#[cfg_attr(docsrs, doc(cfg(feature = "reqwest")))]
#[cfg(feature = "reqwest")]
pub mod reqwest;
#[cfg_attr(docsrs, doc(cfg(feature = "warp")))]
#[cfg(feature = "warp")]
pub mod warp;

#[cfg(any(
    feature = "http-binding",
    feature = "http-0-2-binding",
    feature = "actix",
    feature = "reqwest",
    feature = "warp",
    feature = "axum",
    feature = "poem"
))]
pub(crate) mod header_value;

#[cfg(feature = "actix")]
mod batch;
#[cfg_attr(docsrs, doc(cfg(feature = "actix")))]
#[cfg(feature = "actix")]
pub use batch::EventBatch;

#[cfg(feature = "rdkafka")]
pub(crate) mod kafka {
    pub static SPEC_VERSION_HEADER: &str = "ce_specversion";
    pub fn header_prefix(name: &str) -> String {
        super::header_prefix("ce_", name)
    }
}

#[cfg(any(
    feature = "http-binding",
    feature = "http-0-2-binding",
    feature = "actix",
    feature = "reqwest",
    feature = "warp",
    feature = "axum",
    feature = "poem",
    feature = "rdkafka",
    feature = "fe2o3-amqp",
    feature = "paho_mqtt"
))]
pub(crate) static CLOUDEVENTS_JSON_HEADER: &str = "application/cloudevents+json";
#[cfg(any(feature = "reqwest", feature = "actix"))]
pub(crate) static CLOUDEVENTS_BATCH_JSON_HEADER: &str = "application/cloudevents-batch+json";
#[cfg(any(
    feature = "http-binding",
    feature = "http-0-2-binding",
    feature = "actix",
    feature = "reqwest",
    feature = "warp",
    feature = "axum",
    feature = "poem",
    feature = "rdkafka",
    feature = "fe2o3-amqp",
    feature = "paho_mqtt"
))]
pub(crate) static CONTENT_TYPE: &str = "content-type";

#[cfg(any(
    feature = "http-binding",
    feature = "http-0-2-binding",
    feature = "actix",
    feature = "reqwest",
    feature = "warp",
    feature = "axum",
    feature = "poem",
    feature = "rdkafka",
    feature = "fe2o3-amqp",
    feature = "paho_mqtt"
))]
fn header_prefix(prefix: &str, name: &str) -> String {
    if name == "datacontenttype" {
        CONTENT_TYPE.to_string()
    } else {
        [prefix, name].concat()
    }
}

#[macro_export]
macro_rules! header_value_to_str {
    ($header_value:expr) => {
        $header_value
            .to_str()
            .map_err(|e| $crate::message::Error::Other {
                source: Box::new(e),
            })
    };
}
