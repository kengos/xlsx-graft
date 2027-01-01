//! [`DataLimits`]: how much the two documents may hold, with the default of
//! each limit, and the same limits as docdefs takes them ([`InForce`]). The
//! policy keys and the most a policy may set are the host's.

use docdefs::{SchemaLimits, yaml};
use xlsx_graft_diagnostics::{DataDocument, Limit};

/// The limits definitions.yml and params.json are read under.
///
/// Each can be raised as well as lowered; what a document inside a raised
/// limit takes to read, in time and in memory, is the host's to bound. Only
/// the two depths have a hard max, because a deeper document could overflow
/// the stack: a value past it is taken as the hard max, and the diagnostics
/// say so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataLimits {
    /// The most bytes definitions.yml may take. Its text, with its aliases
    /// expanded, may take as many. Policy name `maxDefinitionsBytes`.
    pub max_definitions_bytes: Limit,
    /// The most bytes params.json may take. Its text, with its aliases
    /// expanded, may take as many. Policy name `maxParamsBytes`.
    pub max_params_bytes: Limit,
    /// How deep the lists and mappings of either document may nest, at most
    /// [`HARD_MAX_INPUT_DEPTH`](Self::HARD_MAX_INPUT_DEPTH). Policy name
    /// `maxInputDepth`.
    pub max_input_depth: Limit,
    /// The most keys, values, lists and mappings either document may hold,
    /// its aliases expanded. Policy name `maxInputNodes`.
    pub max_input_nodes: Limit,
    /// The most the aliases of either document may stand for in all: a key or
    /// a value counts as one, and a list or a mapping as two, its start and
    /// its end. Twice as much may be under its anchors. Policy name
    /// `maxInputAliasEvents`.
    pub max_input_alias_events: Limit,
    /// How deep the fields of the definitions may nest, the `items` of an
    /// array being a level, at most
    /// [`HARD_MAX_SCHEMA_DEPTH`](Self::HARD_MAX_SCHEMA_DEPTH). Policy name
    /// `maxSchemaDepth`.
    pub max_schema_depth: Limit,
    /// The most fields the definitions may declare, the `items` of an array
    /// being one more. Policy name `maxSchemaNodes`.
    pub max_schema_nodes: Limit,
    /// The most values one `enum` may list. Policy name
    /// `maxSchemaEnumValues`.
    pub max_schema_enum_values: Limit,
    /// The most formats one `displayFormats` may list. Policy name
    /// `maxSchemaDisplayFormats`.
    pub max_schema_display_formats: Limit,
    /// The most characters the path of a field (`order.lines.name`) may
    /// take. Policy name `maxSchemaKeyPathChars`.
    pub max_schema_key_path_chars: Limit,
}

impl Default for DataLimits {
    /// The sizes are below docdefs' own default, because params are held in
    /// memory whole. The others are docdefs' defaults, written out so that a
    /// change of them there does not change them here unseen.
    fn default() -> Self {
        Self {
            max_definitions_bytes: Limit::default_of(1 << 20),
            max_params_bytes: Limit::default_of(1 << 20),
            max_input_depth: Limit::default_of(120),
            max_input_nodes: Limit::default_of(4_000_000),
            max_input_alias_events: Limit::default_of(100_000),
            max_schema_depth: Limit::default_of(16),
            max_schema_nodes: Limit::default_of(4_096),
            max_schema_enum_values: Limit::default_of(256),
            max_schema_display_formats: Limit::default_of(256),
            max_schema_key_path_chars: Limit::default_of(1_000),
        }
    }
}

impl DataLimits {
    /// The most [`max_input_depth`](Self::max_input_depth) can be: the most
    /// docdefs takes.
    pub const HARD_MAX_INPUT_DEPTH: u64 = yaml::Limits::MOST_DEPTH as u64;

    /// The most [`max_schema_depth`](Self::max_schema_depth) can be: the most
    /// docdefs takes.
    pub const HARD_MAX_SCHEMA_DEPTH: u64 = SchemaLimits::MOST_DEPTH as u64;

    /// The limits with every value one that docdefs can hold a document to:
    /// each depth at most its hard max, and any other at most what a `usize`
    /// holds.
    pub(super) fn in_force(&self) -> InForce {
        let sized = |limit| at_most(limit, usize::MAX as u64);
        InForce(Self {
            max_definitions_bytes: sized(self.max_definitions_bytes),
            max_params_bytes: sized(self.max_params_bytes),
            max_input_depth: at_most(self.max_input_depth, Self::HARD_MAX_INPUT_DEPTH),
            max_input_nodes: sized(self.max_input_nodes),
            max_input_alias_events: sized(self.max_input_alias_events),
            max_schema_depth: at_most(self.max_schema_depth, Self::HARD_MAX_SCHEMA_DEPTH),
            max_schema_nodes: sized(self.max_schema_nodes),
            max_schema_enum_values: sized(self.max_schema_enum_values),
            max_schema_display_formats: sized(self.max_schema_display_formats),
            max_schema_key_path_chars: sized(self.max_schema_key_path_chars),
        })
    }
}

/// `limit`, with a value past `most` taken as `most`.
fn at_most(limit: Limit, most: u64) -> Limit {
    Limit {
        value: limit.value.min(most),
        ..limit
    }
}

/// The value of `limit` as docdefs takes one.
fn count(limit: Limit) -> usize {
    usize::try_from(limit.value).unwrap_or(usize::MAX)
}

/// The limits the documents are held to, which are the ones a diagnostic
/// names. Only [`DataLimits::in_force`] makes one, so that no value past what
/// docdefs takes is left in it.
#[derive(Debug)]
pub(super) struct InForce(DataLimits);

/// A limit of docdefs that a caller sets, and the value it is set to here.
type Setting = (docdefs::Limit, fn(&InForce, DataDocument) -> Limit);

/// Every limit of docdefs that a caller sets. The others follow from these
/// ([`docdefs::Limit::setting`]).
const SETTINGS: &[Setting] = &[
    (docdefs::Limit::InputBytes, InForce::size),
    (docdefs::Limit::Depth, |l, _| l.0.max_input_depth),
    (docdefs::Limit::Nodes, |l, _| l.0.max_input_nodes),
    (docdefs::Limit::AliasEvents, |l, _| {
        l.0.max_input_alias_events
    }),
    (docdefs::Limit::SchemaDepth, |l, _| l.0.max_schema_depth),
    (docdefs::Limit::SchemaNodes, |l, _| l.0.max_schema_nodes),
    (docdefs::Limit::EnumValues, |l, _| {
        l.0.max_schema_enum_values
    }),
    (docdefs::Limit::DisplayFormats, |l, _| {
        l.0.max_schema_display_formats
    }),
    (docdefs::Limit::KeyPath, |l, _| {
        l.0.max_schema_key_path_chars
    }),
];

impl InForce {
    /// The most bytes `document` may take.
    pub(super) fn size(&self, document: DataDocument) -> Limit {
        match document {
            DataDocument::Definitions => self.0.max_definitions_bytes,
            DataDocument::Params => self.0.max_params_bytes,
        }
    }

    /// The limits `document` is read under as YAML or JSON.
    pub(super) fn document(&self, document: DataDocument) -> yaml::Limits {
        yaml::Limits::default()
            .with_input_bytes(count(self.size(document)))
            .with_nodes(count(self.0.max_input_nodes))
            .with_alias_events(count(self.0.max_input_alias_events))
            .with_depth(count(self.0.max_input_depth))
            // Never an error: the depth is at most the most docdefs takes.
            .unwrap_or_default()
    }

    /// The limits the fields of the definitions are held to.
    pub(super) fn schema(&self) -> SchemaLimits {
        SchemaLimits::default()
            .with_nodes(count(self.0.max_schema_nodes))
            .with_enum_values(count(self.0.max_schema_enum_values))
            .with_display_formats(count(self.0.max_schema_display_formats))
            .with_key_path(count(self.0.max_schema_key_path_chars))
            .with_depth(count(self.0.max_schema_depth))
            // Never an error, as in `document`.
            .unwrap_or_default()
    }

    /// The limit to raise when `document` is over `exceeded`, which docdefs
    /// says ([`docdefs::Limit::setting`]), or `None` when there is none here.
    pub(super) fn deciding(
        &self,
        document: DataDocument,
        exceeded: docdefs::Limit,
    ) -> Option<Limit> {
        SETTINGS
            .iter()
            .find(|(setting, _)| *setting == exceeded.setting())
            .map(|(_, limit)| limit(self, document))
    }
}
