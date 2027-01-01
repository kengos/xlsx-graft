//! xlsx-graft reference: the reference pages compiled into the binary, so
//! that a host serves them without a path to configure and without
//! reading a file at run time.
//!
//! A page is a markdown file in this crate's `pages/` directory. Its front
//! matter names its `title`, a one-line `summary` and the `tools` it
//! documents (see [`Page`]); the markdown body after it says how to call
//! each tool and what the call returns.
//!
//! A page can also be a JSON Schema, a `.json` file whose name ends with
//! `-schema`. It has no front matter: its `title` and `summary` are written
//! in the table in `embed.rs` (a test checks that they equal the Schema's
//! top-level `title` and `description`), its `tools` is empty, its
//! body is the whole file, and its [`Page::mime_type`] is
//! `application/schema+json` (a markdown page's is `text/markdown`).
//!
//! The MCP server's tests (`engine/mcp/src/server/tests/examples.rs`) run
//! every ```` ```json ```` block of every page as an example: a block with
//! a `method` key is a request, and a block without one is the whole
//! `result` of the request block just before it. Any other JSON in a page
//! goes in a fence with another language name, such as ```` ```text ````.
//!
//! The pages named `write-ops*` and `rows-json` have no tools either. They
//! describe the ops of a write session, one `## <op>` section per op, and
//! the tests (`src/tests/write_ops.rs`) check that the ops of the Schema
//! page, the table of `write-ops` and the sections are the same and that each
//! op's keys in the Schema are those of its section's table.
//!
//! The pages named `guide-*` have no tools. Each gives the steps of one task
//! (reading, verifying or writing a workbook) and names the pages to read for
//! the task. The body of each guide page is also a file of the skill, and the
//! tests (`src/tests/guides.rs`) check the names that the guide pages and
//! `SKILL.md` quote.
//!
//! The pages named `diagnostics-*` have no tools. Each explains the
//! diagnostic codes of one area, one `## <code>` section per code, and the
//! tests (`src/tests/diagnostics.rs`) check that every code has exactly one
//! section. A PR that adds a code writes its section too, or the tests fail.
//!
//! The pages are inside the crate because `include_str!` embeds them when
//! the crate is compiled, and `cargo package` leaves out every file outside
//! the crate's directory.
//!
//! [`pages`] lists every page; [`page`] looks one up by its URI,
//! `xlsx-graft://reference/<page>`. A URI is matched against the embedded
//! list only, so a URI from a client never becomes a file path.
//!
//! The MCP server is the first host: its `list_reference` tool lists the
//! pages with [`HOW_TO_READ`], and its `get_reference` tool returns one
//! page's text.
//!
//! The crate also embeds one skill, `xlsx-graft` (see [`Skill`]). The
//! skill's files are the whole of `skills/xlsx-graft/SKILL.md` and, under
//! `references/`, the body of each `guide-*` page (a guide whose page is not
//! embedded is not listed). Each file has its SHA-256 digest and its size.
//! [`skills`] lists the skills, [`skill()`] looks one up by the URI of its
//! `SKILL.md`, and [`skill_file`] looks a file up by its URI,
//! `skill://xlsx-graft/<path>`.

mod embed;
mod error;
mod page;
mod skill;

pub use error::ReferenceError;
pub use page::Page;
pub use skill::{Frontmatter, SKILL_URI_PREFIX, Skill, SkillFile, skill, skill_file, skills};
use std::sync::OnceLock;

/// The part of every page's URI before the page's name.
pub const URI_PREFIX: &str = "xlsx-graft://reference/";

/// The largest page file, in bytes (a markdown page's front matter included).
///
/// A client reads a page whole, in one response, into its context, so the
/// author of a page that grows past this splits it into several pages. The
/// tests check every embedded page against it, and [`pages`] leaves out a
/// page larger than it.
pub const MAX_PAGE_BYTES: usize = 64 * 1024;

/// How to use the pages: the `howToRead` the MCP `list_reference` tool
/// returns beside the page list. It names the MCP tool `get_reference`.
/// `pages/reference.md` says the same in other words; the two are kept in
/// step by hand.
pub const HOW_TO_READ: &str = "Before you start a task, read its guide page: guide-reading to read a workbook, \
     guide-verifying to verify one, guide-writing to write one. A page whose `tools` is not empty is markdown about the tools named in that page's \
     `tools` in this list: how to call each one, with an example call, and what the call \
     returns. Read the page of a tool before calling it. Fetch a page with get_reference, \
     passing its `uri`. Each tool's description in tools/list ends with the `uri` of its \
     page. A page whose `tools` is empty is one of four kinds. A guide page (`guide-*`) gives the steps of one task and names the \
     pages to read for it. A diagnostics page \
     (`diagnostics-*`) explains diagnostic codes: it has one `## <code>` section per code, and \
     its `summary` says which codes it holds (a name ending in `*` stands for every code that \
     starts with it). A write ops page (`write-ops*` and `rows-json`) describes the ops of a \
     write session and how the cells of rows are written; the pages `write-ops`, \
     `write-ops-workbook`, `write-ops-content`, `write-ops-tables` and `write-ops-links` have one `## <op>` section per op. A JSON \
     Schema page has a name that ends with `-schema` and the `mimeType` \
     `application/schema+json`, and its text is the Schema itself. The `mimeType` says how to \
     read a page's text (`text/markdown` for the other pages); its values may grow, and a value \
     you do not know is a kind of page you do not know.";

/// Every embedded page whose front matter has the form [`Page`] describes
/// and whose file is within [`MAX_PAGE_BYTES`], ordered by name.
#[must_use]
pub fn pages() -> &'static [Page] {
    static PAGES: OnceLock<Vec<Page>> = OnceLock::new();
    PAGES.get_or_init(|| {
        embed::PAGES
            .iter()
            .filter_map(|p| match p.kind {
                embed::Kind::Markdown => page::parse(p.name, p.source),
                embed::Kind::Json => page::parse_json(p.name, p.title, p.summary, p.source),
            })
            .collect()
    })
}

/// The page whose URI is `uri`, `xlsx-graft://reference/<page>`.
///
/// # Errors
///
/// [`ReferenceError::UnknownUri`] when `uri` does not start with
/// [`URI_PREFIX`] or no page has the name after it. The name after the
/// prefix is compared byte for byte with each page's name: no case
/// folding, no percent-decoding, and a `/` in it is not read as a path
/// separator, so a name with `/` matches no page.
pub fn page(uri: &str) -> Result<&'static Page, ReferenceError> {
    let name = uri
        .strip_prefix(URI_PREFIX)
        .ok_or(ReferenceError::UnknownUri)?;
    pages()
        .iter()
        .find(|p| p.name() == name)
        .ok_or(ReferenceError::UnknownUri)
}

#[cfg(test)]
mod tests;
