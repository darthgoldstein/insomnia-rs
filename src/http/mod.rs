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
mod pdf;
#[cfg(test)]
pub(crate) use pdf::tests as tests_support;
mod request;
mod tags;
#[cfg(test)]
mod tests;
mod url;

pub use auth::*;
pub use curl::*;
pub use encoding::*;
pub use filter::*;
pub use pdf::*;
pub use request::*;
pub use tags::*;
pub use url::*;

use crate::model::*;
use std::time::{Duration, Instant};
