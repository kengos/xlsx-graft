//! The embedded pages: every file in the crate's `pages/` directory (a
//! markdown page `<name>.md`, or a JSON Schema page `<name>.json`),
//! compiled in with `include_str!`. A binary that links this crate reads
//! no page file at run time, so a reference URI never becomes a file path.
//!
//! `crate::tests` compares this table with the `pages/` directory in both
//! directions, so a page added to one and not the other fails the tests,
//! and checks that [`crate::pages`] returns every page in this table.

/// How a page file is written: its extension in `pages/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `<name>.md`: front matter, then a markdown body.
    Markdown,
    /// `<name>.json`: a JSON Schema, which is the whole body.
    Json,
}

#[cfg(test)]
impl Kind {
    /// The file extension, without the dot, which `crate::tests` compares
    /// with the files in `pages/`.
    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Json => "json",
        }
    }
}

/// One page's name (its file name without the extension), the kind of its
/// file and its source.
pub(crate) struct PageSource {
    /// The file name without its extension; the last segment of the page's URI.
    pub(crate) name: &'static str,
    /// Whether the file is markdown or a JSON Schema.
    pub(crate) kind: Kind,
    /// The whole file: for a markdown page the front matter, then the
    /// markdown body; for a JSON page the JSON text.
    pub(crate) source: &'static str,
    /// The page's `title` when the file is JSON; empty for a markdown page,
    /// whose title is in its front matter.
    pub(crate) title: &'static str,
    /// The page's `summary` when the file is JSON; empty for a markdown page.
    pub(crate) summary: &'static str,
}

/// Embeds `pages/<name>.md`.
macro_rules! page {
    ($name:literal) => {
        PageSource {
            name: $name,
            kind: Kind::Markdown,
            source: include_str!(concat!("../pages/", $name, ".md")),
            title: "",
            summary: "",
        }
    };
}

/// Embeds `pages/<name>.json`, a JSON Schema, with the page's `title` and
/// `summary` written here. `crate::tests` compares them with the Schema's
/// top-level `title` and `description`.
macro_rules! schema {
    ($name:literal, title = $title:literal, summary = $summary:literal) => {
        PageSource {
            name: $name,
            kind: Kind::Json,
            source: include_str!(concat!("../pages/", $name, ".json")),
            title: $title,
            summary: $summary,
        }
    };
}

/// Every page, ordered by name. The list order is the order
/// [`crate::pages`] returns them in.
pub(crate) const PAGES: &[PageSource] = &[
    page!("describe-function"),
    page!("describe-sheet"),
    page!("diagnostics-content"),
    page!("diagnostics-data"),
    page!("diagnostics-host"),
    page!("diagnostics-package"),
    page!("diagnostics-targets"),
    page!("diagnostics-workbook"),
    page!("diagnostics-write"),
    page!("diagnostics-zip"),
    page!("guide-reading"),
    page!("guide-verifying"),
    page!("guide-writing"),
    page!("reference"),
    page!("rows-json"),
    page!("tree"),
    page!("verify"),
    page!("version"),
    page!("write-ops"),
    page!("write-ops-content"),
    page!("write-ops-links"),
    schema!(
        "write-ops-schema",
        title = "JSON Schema of the ops of a write session",
        summary = "The JSON Schema of one line of the NDJSON ops of a write session: validate each line against the top level of this Schema. The standard output of `xlsx-graft reference write-ops-schema` is this Schema as it is. The names under $defs are not part of the contract; the contract is the result of validating one line against the top level. Each op is described in the pages write-ops, write-ops-workbook, write-ops-content, write-ops-tables and write-ops-links, and the cells of rows in rows-json."
    ),
    page!("write-ops-tables"),
    page!("write-ops-workbook"),
];
