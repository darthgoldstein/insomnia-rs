//! End-to-end tests of the sender against a local server.

use super::*;

#[cfg(test)]
mod e2e;

#[cfg(test)]
mod helper_edge;

#[cfg(test)]
mod matrix;

#[cfg(test)]
mod send;

#[cfg(test)]
mod send_edges;

#[cfg(test)]
mod response;
