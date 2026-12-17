//! `reference`: the reference pages compiled into the binary, through
//! `xlsx_graft_reference`, the same pages the MCP server's `list_reference`
//! and `get_reference` tools give. The long help in `help.rs` says what each
//! format prints.
//!
//! Without a page it lists them; with one it prints that page. A name that is
//! no page's is a command line clap refuses (exit 2): the argument's possible
//! values are the pages' names, so a URI is refused too.

mod help;

use crate::{CliError, Format, Outcome, Report, emit};
use clap::Args;
use clap::builder::PossibleValuesParser;
pub(crate) use help::{AFTER_LONG_HELP, LONG_ABOUT};
use serde::Serialize;
use std::io::{self, Write};
use xlsx_graft_reference::{HOW_TO_READ, Page, pages};

/// The arguments of `reference`.
#[derive(Debug, Args)]
pub struct ReferenceArgs {
    /// The name of the page to print, as the list gives it: `write-ops`, not
    /// its URI. Without it the pages are listed.
    #[arg(value_name = "PAGE", value_parser = page_names())]
    page: Option<String>,
}

/// The names of the pages: the values `PAGE` takes.
fn page_names() -> PossibleValuesParser {
    PossibleValuesParser::new(pages().iter().map(Page::name))
}

/// A page as the list gives it, and the start of a page printed alone.
#[derive(Serialize)]
struct Entry<'a> {
    uri: String,
    title: &'a str,
    summary: &'a str,
    tools: &'a [&'a str],
    #[serde(rename = "mimeType")]
    mime_type: &'a str,
}

impl<'a> Entry<'a> {
    fn of(page: &'a Page) -> Self {
        Self {
            uri: page.uri(),
            title: page.title(),
            summary: page.summary(),
            tools: page.tools(),
            mime_type: page.mime_type(),
        }
    }
}

/// The list: what the MCP server's `list_reference` returns as its
/// `structuredContent`.
#[derive(Serialize)]
struct PageList<'a> {
    pages: Vec<Entry<'a>>,
    #[serde(rename = "howToRead")]
    how_to_read: &'a str,
}

impl Report for PageList<'_> {
    /// Two lines for each page, the name padded to the longest name's width
    /// before its title and the summary below it, then how to print one.
    fn write_text(&self, out: &mut dyn Write) -> io::Result<()> {
        let width = pages().iter().map(|p| p.name().len()).max().unwrap_or(0);
        for page in pages() {
            writeln!(out, "{:width$}  {}", page.name(), page.title())?;
            writeln!(out, "    {}", page.summary())?;
        }
        writeln!(out)?;
        writeln!(out, "Print a page: xlsx-graft reference PAGE")
    }
}

/// One page printed alone: its entry and its text.
#[derive(Serialize)]
struct PageText<'a> {
    #[serde(flatten)]
    entry: Entry<'a>,
    text: &'a str,
}

impl Report for PageText<'_> {
    /// The page's text as it is, with nothing added after it.
    fn write_text(&self, out: &mut dyn Write) -> io::Result<()> {
        write!(out, "{}", self.text)
    }
}

/// Prints the page `args` names, or the list, in `format` to `out`.
pub(crate) fn run(
    args: &ReferenceArgs,
    format: Format,
    out: &mut dyn Write,
) -> Result<Outcome, CliError> {
    match &args.page {
        None => {
            let list = PageList {
                pages: pages().iter().map(Entry::of).collect(),
                how_to_read: HOW_TO_READ,
            };
            emit(format, &list, out)?;
        }
        // clap has refused a name that is no page's, so exactly one page has the name `name`.
        Some(name) => {
            for page in pages().iter().filter(|p| p.name() == name) {
                let text = PageText {
                    entry: Entry::of(page),
                    text: page.body(),
                };
                emit(format, &text, out)?;
            }
        }
    }
    Ok(Outcome::Success)
}
