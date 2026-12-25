//! HTTP engine: builds a request from the model, sends it on a worker thread
//! and returns a `Response` with timing, headers, cookies and a timeline.

mod prepared;
pub use prepared::*;
mod response;
pub use response::*;
mod send;
pub use send::*;

mod auth;
mod curl;
mod encoding;
mod filter;
mod graphql;
mod pdf;
#[cfg(test)]
pub(crate) mod tests_support {
    pub(crate) use super::graphql::tests::sample_introspection;
    pub(crate) use super::pdf::tests::tiny_pdf;
}
mod request;
mod tags;
#[cfg(test)]
mod tests;
mod url;

pub use auth::*;
pub use curl::*;
pub use encoding::*;
pub use filter::*;
pub use graphql::*;
pub use pdf::*;
pub use request::*;
pub use tags::*;
pub use url::*;

use crate::model::*;
use std::time::{Duration, Instant};
