---
title: Reading the reference
summary: How to list the reference pages and fetch one by its URI.
tools: [list_reference, get_reference]
---

# Reading the reference

The reference pages are compiled into the server. A page whose `tools` is not empty is markdown
about the tools named in that page's `tools` in the `list_reference`
result: how to call each one, with an example call, and what the call
returns.

Before you start a task, read its guide page: `guide-reading` to read a
workbook, `guide-verifying` to verify one, `guide-writing` to write one.

A page whose `tools` is empty is one of four kinds:

- A guide page (`guide-*`) gives the steps of one task and names the pages to
  read for it.
- A diagnostics page (`diagnostics-*`) explains diagnostic codes instead of
  tools: it has one `## <code>` section per code, and its `summary` says which
  codes it holds (a name ending in `*` stands for every code that starts with it).
- A write ops page (`write-ops*` and `rows-json`) describes the ops of a write
  session and how the cells of rows are written. The pages `write-ops`, `write-ops-workbook`,
  `write-ops-content`, `write-ops-tables` and `write-ops-links` have one `## <op>` section per op.
- A JSON Schema page has a name that ends with `-schema` and the `mimeType`
  `application/schema+json`. Its text is the Schema itself, with no `# `
  heading.

The `mimeType` of a page says how to read its text: `text/markdown` for a
markdown page and `application/schema+json` for a Schema. Its values may grow,
and a value you do not know is a kind of page you do not know.

Read the page of a tool before calling it. Each tool's description in
`tools/list` ends with the `uri` of its page.

## list_reference

Lists every page. The tool takes no arguments.

```json
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_reference","arguments":{}}}
```

`structuredContent` has two keys:

| Key | Type | Meaning |
| --- | --- | --- |
| `pages` | array | One object per page: `uri`, `title`, `summary`, `tools` (the names of the tools the page documents) and `mimeType` (`text/markdown` or `application/schema+json`) |
| `howToRead` | string | How to use the pages |

`content` holds the same object as JSON text, for a client that reads
only `content`. `isError` is `false`.

## get_reference

Returns one page's text: markdown, or for a JSON Schema page the Schema. The one argument, `uri`, is a page's `uri`
from `list_reference` or from the end of a tool's description in
`tools/list`: `xlsx-graft://reference/<page>`.

```json
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_reference","arguments":{"uri":"xlsx-graft://reference/version"}}}
```

The result's `content` is one text part holding the page's text. For a
markdown page that is the page without its front matter, starting with its
`# ` heading. For a JSON Schema page it is the Schema, the whole file. The
result does not say which; the page's `mimeType` in `list_reference` does.
`isError` is `false`, and the result has no `structuredContent`.

A `uri` that names no page is a tool error: the result has
`isError: true` and says why in its text, so the client can list the
pages and try again. A call without a string `uri` is a JSON-RPC error
(`-32602`, invalid params) for a request of MCP 2025-06-18 or 2025-11-25, and a
result with `isError: true` for a request of MCP 2026-07-28.
