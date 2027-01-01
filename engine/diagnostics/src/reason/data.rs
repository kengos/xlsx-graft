//! The reasons of the two documents a template takes its data from
//! (definitions.yml and params.json): why one cannot be read, and which limit
//! one is over.

use super::{ArgValue, Serialize, Serializer, fmt};
use crate::DataDocument;

reasons! {
    /// Why definitions.yml or params.json cannot be read. A document over a
    /// limit a policy key sets has a code of its own (`*_too_large`,
    /// `*_limit_exceeded`).
    DataReason {
        /// The bytes are not UTF-8.
        NotUtf8 => "not_utf8",
        /// The text is not well-formed YAML or JSON.
        Malformed => "malformed",
        /// A number is infinite or not a number (`.nan`, `.inf`, or one too
        /// large for a double).
        NonFinite => "non_finite",
        /// Something in the document may not be there: an unknown key, a
        /// value of the wrong type, a key written twice.
        NotAllowed => "not_allowed",
        /// The document is over a limit of its reader that no policy key
        /// sets.
        OverLimit => "over_limit",
        /// The params are not an object of keys and values.
        NotObject => "not_object",
    }

    /// The limit a definitions.yml or params.json is over, other than its
    /// size in bytes.
    DataLimit {
        /// How deep the lists and mappings of the document nest.
        Depth => "depth",
        /// How many keys, values, lists and mappings the document holds, its
        /// aliases expanded.
        Nodes => "nodes",
        /// How much the aliases of the document stand for in all: a key or a
        /// value counts as one, and a list or a mapping as two.
        AliasEvents => "alias_events",
        /// The bytes of text the document holds, its aliases expanded.
        TextBytes => "text_bytes",
        /// The bytes of the text under the anchors of the document that its
        /// reader has to build, such as text with escapes, once for each
        /// anchor it is under.
        AnchoredTextBytes => "anchored_text_bytes",
        /// How much is under the anchors of the document, used or not, counted
        /// as for `alias_events`, once for each anchor it is under.
        AnchoredValues => "anchored_values",
        /// How deep the fields of the definitions nest, the `items` of an
        /// array being a level.
        SchemaDepth => "schema_depth",
        /// How many fields the definitions declare, the `items` of an array
        /// being one more.
        SchemaNodes => "schema_nodes",
        /// How many values one `enum` of the definitions lists.
        EnumValues => "enum_values",
        /// How many formats one `displayFormats` of the definitions lists.
        DisplayFormats => "display_formats",
        /// The characters of the path of a field of the definitions
        /// (`order.lines.name`).
        KeyPath => "key_path",
    }
}

impl DataLimit {
    /// The policy key whose value decides this limit for `document`. The two
    /// limits on text follow the size of the document, which has a key for
    /// each document, and the values under anchors follow the aliases.
    pub(crate) fn policy_key(self, document: DataDocument) -> &'static str {
        match self {
            Self::Depth => "maxInputDepth",
            Self::Nodes => "maxInputNodes",
            Self::AliasEvents | Self::AnchoredValues => "maxInputAliasEvents",
            Self::TextBytes | Self::AnchoredTextBytes => document.size_key(),
            Self::SchemaDepth => "maxSchemaDepth",
            Self::SchemaNodes => "maxSchemaNodes",
            Self::EnumValues => "maxSchemaEnumValues",
            Self::DisplayFormats => "maxSchemaDisplayFormats",
            Self::KeyPath => "maxSchemaKeyPathChars",
        }
    }
}
