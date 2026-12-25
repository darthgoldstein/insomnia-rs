//! Data model + persistence. Mirrors Insomnia's workspace / folder / request /
//! environment hierarchy, stored in a single JSON file.

pub mod secrets;
mod storage;
mod template;
mod tree;
mod types;

pub use storage::*;
pub use template::*;
pub use tree::*;
pub use types::*;

#[cfg(test)]
mod tests;

pub fn new_id(prefix: &str) -> String {
    format!("{}_{}", prefix, uuid::Uuid::new_v4().simple())
}
