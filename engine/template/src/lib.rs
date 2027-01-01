//! xlsx-graft template: what a template is filled with.
//!
//! A template takes its data from two documents that the caller passes:
//! params.json, the data itself, and definitions.yml, which says what the
//! params hold. [`Data::read`] reads both, under the [`DataLimits`] the host
//! sets, and reports what is wrong with either as a diagnostic.
//!
//! The documents are untrusted input. They are read with
//! [docdefs](docdefs), whose types [`Data::definitions`] returns, and this is
//! the only crate that calls it. The crate opens no file: the caller passes
//! the bytes.

mod data;

pub use data::{Data, DataLimits, DataSource};
