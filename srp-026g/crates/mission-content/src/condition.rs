//! Reads a condition: first as it is written, then, once the names are known, what it means.

mod meaning;
mod settled;
#[cfg(test)]
mod tests;
mod written;

pub use meaning::Mismatch;
pub(crate) use meaning::{condition, counted};
pub use settled::Settled;
pub use written::Unread;
pub(crate) use written::{Asked, Written};
