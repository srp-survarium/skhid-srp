//! The game's log.
//!
//! - [`filters`]: which lines of which channel are written;
//! - [`format`]: what stands before a line's message, and a message of several lines;
//! - [`lines`]: where in the file a line is, and reading from there.

pub mod filters;
pub mod format;
pub mod lines;

pub use filters::{Filters, Verbosity, rule};
pub use format::{Before, Clock, Format, Heading, Piece, Place};
pub use lines::{Lines, Reader};
