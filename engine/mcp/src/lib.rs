//! xlsx-graft MCP server: the engine as MCP tools over stdio.
//!
//! A thin host over [`xlsx_graft_core`] and [`xlsx_graft_host`], like the C
//! ABI and the CLI: the `verify` check and the `tree`, `sheets`,
//! `defined_names` and `describe_sheet` views are the host's, run under the
//! server's policy. `main.rs` makes the [`Context`] with [`start`] from the
//! command line and hands it, with stdin and stdout, to [`serve`]; everything
//! testable lives here. Each tool is one row of the tool table in `tools.rs`,
//! and each tool's description in `tools/list` ends with the URI of the
//! reference page (from `xlsx-graft-reference`) that documents it.
//!
//! The transport is newline-delimited JSON-RPC 2.0, written by hand rather
//! than with an SDK: a blocking loop that reads one request line and answers
//! it needs no async runtime. A malformed or unknown request is answered with
//! a JSON-RPC error and the loop goes on; only a failure of stdin or stdout
//! itself ends it, as an [`McpError`].
//!
//! `resources/read` answers with the text of a reference page or of a file of
//! the skill, both embedded by `xlsx-graft-reference`. The `resources/list` and
//! `resources/templates/list` results are empty lists. For each skill that
//! `xlsx-graft-reference` embeds, `skills/list` and `skills/get` answer with
//! the URI of the skill's `SKILL.md`, the front matter of the `SKILL.md` and,
//! for each file of the skill, the URI, digest and size.
//!
//! The method and the revision that `params._meta` names decide how a request
//! is answered. `initialize` is answered as a request of a session that
//! starts with `initialize` (MCP 2025-11-25 and 2025-06-18) whatever
//! `params._meta` holds. So is any other request whose `params._meta` names no
//! revision, except `server/discover`, which is answered with INVALID_PARAMS.
//! A request whose `params._meta` names 2026-07-28 and holds an object of
//! client capabilities is answered as MCP 2026-07-28, except `ping`, which is
//! answered with METHOD_NOT_FOUND. A request whose revision is not a string,
//! or that names 2026-07-28 without an object of client capabilities, is
//! answered with INVALID_PARAMS; a request that names any other revision is
//! answered with UNSUPPORTED_PROTOCOL_VERSION. The server keeps no state of
//! either kind of request between requests.
//!
//! The server's state is a [`Context`]: the policy its limits come from. It
//! is read once at start, from the file `--policy` names ([`start`]), and no
//! tool's arguments can change it.
//!
//! A tool's `structuredContent` is a contract: its keys and their types do
//! not change once released, and the `outputSchema` of each tool that
//! answers with `structuredContent` states them. A tool whose result has no
//! `structuredContent` declares no `outputSchema`.

mod args;
mod context;
mod discover;
mod envelope;
mod era;
mod error;
mod handshake;
mod methods;
mod resources;
mod rpc;
mod server;
mod skills;
mod tools;

pub use args::{StartError, start};
pub use context::Context;
pub use error::McpError;
pub use server::serve;
