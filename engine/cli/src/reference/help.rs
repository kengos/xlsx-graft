//! The long help of `reference`: what it prints in each format and how it
//! exits. The JSON it describes is a contract, so the help is where a
//! script's author reads it.

/// `reference --help`'s description.
pub(crate) const LONG_ABOUT: &str = "\
Print the reference pages compiled into this binary, the pages the MCP server
serves with list_reference and get_reference: how to call each tool, what each
diagnostic code means, the ops of a write session and their JSON Schema.
Without PAGE the pages are listed; with one, that page is printed.";

/// `reference --help`'s text after the options.
pub(crate) const AFTER_LONG_HELP: &str = r##"PAGE is a page's name as the list gives it (write-ops, write-ops-schema,
verify), not its URI. A name that is no page's is refused: clap's message on
stderr, nothing on stdout, and the status is 2.

Text (the default) is for a person and may change. Without PAGE it is the list:
two lines for each page, its name and title, then its summary. With PAGE it is
the page's text as it is: markdown, or for a JSON Schema page the Schema itself,
which can be read as JSON as it is.

JSON (--format json) is one line, a contract. Without PAGE:
{"pages": [{"uri": TEXT, "title": TEXT, "summary": TEXT, "tools": [TEXT, ...],
            "mimeType": TEXT}, ...],
 "howToRead": TEXT}

With PAGE:
{"uri": TEXT, "title": TEXT, "summary": TEXT, "tools": [TEXT, ...],
 "mimeType": TEXT, "text": TEXT}

  uri       the page's URI, xlsx-graft://reference/<page>
  title     the page's title
  summary   one line on what the page covers
  tools     the MCP tools the page documents; empty for a page that
            documents none
  mimeType  how to read the page's text: text/markdown for a markdown page and
            application/schema+json for a JSON Schema page. The values may
            grow: a value you do not know is a kind of page you do not know.
  text      the page's text as it is, in a string, a JSON Schema page's too
  howToRead how to use the pages, the text the MCP server's list_reference
            gives

To use a JSON Schema page as a value, read the text the command prints as JSON
(`xlsx-graft reference write-ops-schema`); with --format json the Schema is the
string in `text`, not an object.

Exit status: 0 for the list and for a page. 2 for a PAGE that is no page's, or
another command line clap refuses. 1 when the output cannot be written. When
stdout closes early, nothing more is printed, and the status is 0.

Examples:
  xlsx-graft reference
  xlsx-graft reference write-ops
  xlsx-graft reference write-ops-schema > write-ops-schema.json
  xlsx-graft reference verify --format json"##;
