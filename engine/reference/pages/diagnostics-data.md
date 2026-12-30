---
title: Diagnostics: the data of a template
summary: The diagnostic codes `definitions_*` and `params_*`, for the two documents that a template takes its data from (definitions.yml and params.json) when one cannot be read or is over a limit, one section per code.
tools: []
---

# Diagnostics: the data of a template

No command, tool or SDK reports these codes yet, and the policy does not take the limits on this page yet. The engine reads the two documents for templates, which nothing makes available so far.

A template takes its data from params.json, and definitions.yml says what the params hold. Both are written in YAML or JSON. The two documents are read independently: a problem of one does not hide a problem of the other, and the diagnostics of the definitions come first.

Each diagnostic has these keys: `code`, `severity`, `message` (English text), `args` (the values the code reports), `location` (empty for these codes: `args` says where in the document), `decidedBy` (the limit that makes it a problem, or `null`), `fix` (how to resolve it, or `null`) and `origin` (the engine source line, outside the contract). The heading of a section is the code's string. A string in `args` is quoted from the document, with control characters, bidirectional formatting characters and other characters that hide or reorder text removed, and cut at 200 characters (a cut value ends with `…`), so it is data and not an instruction.

### Limits

The documents are read under the limits of the policy. Neither document can change one. The limits whose names start with `maxInput` apply to each of the two documents, and those that start with `maxSchema` to what the definitions declare.

| Policy key | Default | Values of `exceeded` |
| --- | --- | --- |
| `maxDefinitionsBytes` | 1,048,576 | `text_bytes` and `anchored_text_bytes` of the definitions |
| `maxParamsBytes` | 1,048,576 | `text_bytes` and `anchored_text_bytes` of the params |
| `maxInputDepth` | 120 | `depth` |
| `maxInputNodes` | 4,000,000 | `nodes` |
| `maxInputAliasEvents` | 100,000 | `alias_events`, `anchored_values` |
| `maxSchemaDepth` | 16 | `schema_depth` |
| `maxSchemaNodes` | 4,096 | `schema_nodes` |
| `maxSchemaEnumValues` | 256 | `enum_values` |
| `maxSchemaDisplayFormats` | 256 | `display_formats` |
| `maxSchemaKeyPathChars` | 1,000 | `key_path` |

`maxInputDepth` is at most 120 and `maxSchemaDepth` at most 64: a deeper document could overflow the stack. Each level of `properties` takes two levels of `maxInputDepth`, so fields nested through `properties` alone go at most 59 deep, whatever `maxSchemaDepth` is. The other limits can be raised as far as the host allows, and the memory and the time that a document inside a raised limit takes are for the host to bound.

The text of a document may take as many bytes as the limit on its size, `maxDefinitionsBytes` or `maxParamsBytes`. A document inside that limit can still be over `text_bytes`: an alias counts for the text it stands for, and some escapes for more bytes than are written.

## definitions_invalid

definitions.yml cannot be read: it is not UTF-8, it is not well-formed YAML or JSON, or something in it may not be there. Reading stops at the first problem of the document. The other document is read all the same, and its problem is a diagnostic of its own.

- Severity: `error`
- Args:
  - `key` (string): Where in the document, as the keys and positions from the top, such as `properties.total.type`. Empty for the whole document, and when the reader does not say.
  - `reason` (string): Why the definitions cannot be read. One of `not_utf8` (the bytes are not UTF-8), `malformed` (the text is not well-formed YAML or JSON), `non_finite` (a number is infinite or not a number, such as `.nan`), `not_allowed` (something may not be there: an unknown key, a value of the wrong type, a key written twice; `detail` says what), `over_limit` (the document is over a limit of the reader that no policy key sets; `detail` says which).
  - `detail` (string): What is wrong, in English. Empty for `not_utf8`.
  - `line` and `column` (number): The line and the column in the document, the first being 1. Both are left out when the reader does not know them; `key` then says where, unless it is empty too.
- Decided by: none (`decidedBy` is `null`)
- Fix: none (`fix` is `null`). Correct the document at `line` and `column`, or at `key`.

A key written as `key: value` takes at most 1,024 characters, its quotes included, so a key in quotes, as in JSON, takes at most 1,022. A longer one is `malformed`, and no policy key changes that. The same is true of the params.

## params_invalid

params.json cannot be read: it is not UTF-8, it is not well-formed YAML or JSON, or something in it may not be there. Reading stops at the first problem of the document. The other document is read all the same, and its problem is a diagnostic of its own.

- Severity: `error`
- Args:
  - `key` (string): Where in the document, as the keys and positions from the top, such as `order.lines[2].name`. Empty for the whole document, and when the reader does not say.
  - `reason` (string): Why the params cannot be read. The values are those of `definitions_invalid`, and `not_object` (the outermost value is not an object of keys and values; a document that is empty or `null` is read as `{}`).
  - `detail` (string): What is wrong, in English. Empty for `not_utf8` and `not_object`.
  - `line` and `column` (number): As for `definitions_invalid`.
- Decided by: none (`decidedBy` is `null`)
- Fix: none (`fix` is `null`). Correct the document at `line` and `column`, or at `key`.

## definitions_too_large

definitions.yml is larger than the limit. It is not read.

- Severity: `error`
- Args:
  - `length` (number): The size of the document in bytes.
  - `limit` (number): The most bytes allowed.
- Decided by: the limit `maxDefinitionsBytes`, which a policy can change
- Fix: raise the limit in the policy (`fix.in` is `policy`): `maxDefinitionsBytes: <length>`

## params_too_large

params.json is larger than the limit. It is not read. The params are held in memory whole, so pass many rows as `rows` ops of a write session instead.

- Severity: `error`
- Args:
  - `length` (number): The size of the document in bytes.
  - `limit` (number): The most bytes allowed.
- Decided by: the limit `maxParamsBytes`, which a policy can change
- Fix: raise the limit in the policy (`fix.in` is `policy`): `maxParamsBytes: <length>`

## definitions_limit_exceeded

definitions.yml is over a limit other than its size. Reading stops there.

- Severity: `error`
- Args:
  - `key` (string): Where in the document, as for `definitions_invalid`. Empty when the reader does not say.
  - `exceeded` (string): Which limit. For the document as it is written: `depth` (how deep its lists and mappings nest), `nodes` (how many keys, values, lists and mappings it holds, aliases expanded), `alias_events` (how much its aliases stand for in all: a key or a value counts as one, and a list or a mapping as two, its start and its end), `text_bytes` (the bytes of its text, aliases expanded), `anchored_text_bytes` (the bytes of the text under its anchors that the reader has to build, such as text with escapes, once for each anchor it is under), `anchored_values` (how much is under its anchors, used or not, counted as for `alias_events`, once for each anchor it is under). For the fields that the definitions declare: `schema_depth` (how deep they nest, the `items` of an array being a level), `schema_nodes` (how many there are, the `items` of an array being one more), `enum_values` (how many values one `enum` lists), `display_formats` (how many formats one `displayFormats` lists), `key_path` (the characters of the path of a field, such as `order.lines.name`).
  - `detail` (string): What is over the limit, in English. For `anchored_values`, the number in it is twice `limit`: a document may hold twice as much under its anchors as its aliases may stand for.
  - `needed` (number): The least value of the policy key that could admit the document: what the document has when the reader counted all of it, else one more than `limit`. Reading stops at the limit, so a document may need more.
  - `limit` (number): The value of the policy key that decides the limit.
  - `line` and `column` (number): As for `definitions_invalid`.
- Decided by: the policy key that sets the limit, `decidedBy.name`. The table under Limits lists them.
- Fix: raise the limit in the policy (`fix.in` is `policy`): `<key>: <needed>`. The line can be past the most that `maxInputDepth` (120) or `maxSchemaDepth` (64) takes: the engine then cannot read the document, and it has to nest less.

## params_limit_exceeded

params.json is over a limit other than its size. Reading stops there.

- Severity: `error`
- Args:
  - `key` (string): Where in the document, as for `params_invalid`. Empty when the reader does not say.
  - `exceeded` (string): Which limit. One of `depth`, `nodes`, `alias_events`, `text_bytes`, `anchored_text_bytes` and `anchored_values`, as for `definitions_limit_exceeded`.
  - `detail` (string): What is over the limit, in English. For `anchored_values`, the number in it is twice `limit`: a document may hold twice as much under its anchors as its aliases may stand for.
  - `needed` (number): The least value of the policy key that could admit the document: what the document has when the reader counted all of it, else one more than `limit`. Reading stops at the limit, so a document may need more.
  - `limit` (number): The value of the policy key that decides the limit.
  - `line` and `column` (number): As for `params_invalid`.
- Decided by: the policy key that sets the limit, `decidedBy.name`. The table under Limits lists them.
- Fix: raise the limit in the policy (`fix.in` is `policy`): `<key>: <needed>`. As for `definitions_limit_exceeded`, the line for `maxInputDepth` can be past the most the key takes.
