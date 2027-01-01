//! [`Data`]: the two documents a template takes its data from, read in this
//! order: the size, UTF-8, the document itself. The limits they are held to
//! are in `limits.rs`, and what a refusal says is in `fault.rs`.

use docdefs::{Definitions, parse_definitions_with, parse_params_with};
use limits::InForce;
use serde_json::{Map, Value};
use xlsx_graft_diagnostics::{DataDocument, DataReason, Diagnostic, Diagnostics, Location};

pub use limits::DataLimits;

mod fault;
mod limits;

/// The bytes of the two documents, each YAML or JSON.
#[derive(Debug, Clone, Copy)]
pub struct DataSource<'a> {
    /// definitions.yml, or `None` when the caller has none.
    pub definitions: Option<&'a [u8]>,
    /// params.json.
    pub params: &'a [u8],
}

/// The two documents, read.
#[derive(Debug, Clone)]
pub struct Data {
    definitions: Option<Definitions>,
    params: Value,
}

impl Data {
    /// Reads both documents of `source` under `limits`.
    ///
    /// Returns `None` when either cannot be read, and pushes why into
    /// `diagnostics`: one error for each document that cannot, the
    /// definitions first. A document that cannot be read does not keep the
    /// other from being read.
    ///
    /// The params are held in memory whole. A document that nests as deep as
    /// the limits allow at their highest takes up to
    /// [`DEEP_DOCUMENT_STACK`](docdefs::yaml::DEEP_DOCUMENT_STACK) bytes of
    /// the stack of the calling thread in a debug build, and less in a release
    /// build; a host with less lowers [`DataLimits::max_input_depth`].
    pub fn read(
        source: DataSource<'_>,
        limits: &DataLimits,
        diagnostics: &mut Diagnostics,
    ) -> Option<Data> {
        let limits = limits.in_force();
        let definitions = source
            .definitions
            .map(|bytes| read_definitions(bytes, &limits))
            .transpose();
        let params = read_params(source.params, &limits);
        let definitions = reported(definitions, diagnostics);
        let params = reported(params, diagnostics);
        Some(Data {
            definitions: definitions?,
            params: params?,
        })
    }

    /// The definitions, or `None` when the source has none.
    #[must_use]
    pub fn definitions(&self) -> Option<&Definitions> {
        self.definitions.as_ref()
    }

    /// The params, always an object: a document that holds nothing is an
    /// empty one.
    #[must_use]
    pub fn params(&self) -> &Value {
        &self.params
    }
}

/// The value of `read`, or `None` with its diagnostic pushed.
fn reported<T>(read: Result<T, Diagnostic>, diagnostics: &mut Diagnostics) -> Option<T> {
    read.map_err(|diagnostic| diagnostics.push(diagnostic, Location::default()))
        .ok()
}

fn read_definitions(bytes: &[u8], limits: &InForce) -> Result<Definitions, Diagnostic> {
    let document = DataDocument::Definitions;
    let text = text(document, bytes, limits)?;
    parse_definitions_with(text, &limits.document(document), &limits.schema())
        .map_err(|error| fault::of_error(document, error, limits))
}

fn read_params(bytes: &[u8], limits: &InForce) -> Result<Value, Diagnostic> {
    let document = DataDocument::Params;
    let text = text(document, bytes, limits)?;
    match parse_params_with(text, &limits.document(document)) {
        Ok(params @ Value::Object(_)) => Ok(params),
        Ok(Value::Null) => Ok(Value::Object(Map::new())),
        Ok(_) => Err(fault::of_whole(document, DataReason::NotObject)),
        Err(error) => Err(fault::of_error(document, error, limits)),
    }
}

/// `bytes` as text, when they are no more than the limit and are UTF-8.
fn text<'a>(
    document: DataDocument,
    bytes: &'a [u8],
    limits: &InForce,
) -> Result<&'a str, Diagnostic> {
    let length = bytes.len() as u64;
    let limit = limits.size(document);
    if length > limit.value {
        return Err(fault::too_large(document, length, limit));
    }
    std::str::from_utf8(bytes).map_err(|_| fault::of_whole(document, DataReason::NotUtf8))
}
