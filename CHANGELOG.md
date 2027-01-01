# Changelog

## Unreleased

### Added

- The write op `autoFilter` gives a sheet the filter buttons of a range, on a
  sheet the session added or one the workbook had, and removes them with
  `"range": null`. The range is also written as the hidden defined name
  `_xlnm._FilterDatabase` of the sheet. A range that overlaps a table of the
  sheet is refused as `auto_filter_table`, and a range on a sheet that the
  workbook gives a name with one of `[ ] : * ? / \` as `sheet_name_invalid`,
  because no formula can name the sheet. In a workbook with a table of the name
  `_xlnm._FilterDatabase` a range is `defined_name_table`. A worksheet that
  keeps its filter, or the sort beside it, inside an `mc:AlternateContent`
  fails the save with `xml_schema_invalid`, which is reported before a problem
  of its cells (`cell_in_formula`). The reference page is `write-ops-tables`.
- The write op `addTable` adds a table to a sheet the session added or one the
  workbook had: it writes the header cells, the table part and its
  relationship. Without `lastRow` the table ends at the last row the sheet has
  when the workbook is saved, so the rows can be written after it, also when
  their number is not known. `tableStyle` takes the styles built into Excel,
  or `"none"` (the same as `null`) for no style, and `filterButtons` leaves the
  filter buttons off. New reasons: `column_name_taken`, `table_name_invalid`,
  `table_name_taken`, `table_overlap`, `table_merge`, `tables_too_many` and
  `table_columns_too_many`. A worksheet with an `mc:AlternateContent` around
  its filter, or around or inside its tables, merged ranges or rows, takes no
  table: the save fails with `xml_schema_invalid`. The reference page is
  `write-ops-tables`.
- `replaceRows` is accepted on a sheet that has one table, with one header row
  and no totals row, when the row of the header holds the name of each of its
  columns once, in any order; it was `table_header` for every table with a header
  row. A table whose part another worksheet has too is still `table_header`. The
  table then covers the new rows, also when they are fewer, and its
  columns follow the header with the `id` and the calculated column formula they
  had. The conditions of its filter and its sort are removed. The header is
  checked when the workbook is saved, at the first `replaceRows` op. An array
  formula or a formula that spills in a column of the table is the new reason
  `table_array`; a merged range or a filter the workbook had over the new range is
  `table_merge` or `auto_filter_table`.

- The write op `hyperlink` adds a link to a cell or a range, on a sheet the
  session added or one the workbook had: to a `url` (`http://`, `https://` or
  `mailto:`), to the cells of a `target`, or to a `definedName`. It replaces the
  links of the same range, with the relationship that only they used. A link to
  cells follows its sheet when a later op renames it. New reasons:
  `destinations_too_many`, `url_invalid`, `hyperlink_overlap`,
  `hyperlink_sheet_deleted`, `hyperlinks_too_many` and `held_text_too_large`. A
  worksheet that keeps its links inside an `mc:AlternateContent`, or has one
  inside them, takes no link: the save fails with `xml_schema_invalid`. The
  reference page is `write-ops-links`.
- The write op `note` adds a note (what Excel's screen calls a note, not a
  comment with replies) to a cell, on a sheet the session added or one the
  workbook had, with its `text` and `author`, or takes the place of the text and
  the author of the note that is there. The form controls, the pictures of the
  header and the other notes of the sheet are kept as they are. The notes and the
  links a session adds share the limit of 15 MiB of `held_text_too_large`. New
  reasons: `note_threaded`, `note_in_strict`, `notes_unsupported` and
  `notes_too_many`. A Strict workbook, and a sheet whose notes or form controls
  are in a part that is not well-formed XML, take no note. It is on the page
  `write-ops-links` too.
- The sessions of every SDK have a method for each of the ops `autoFilter`,
  `addTable`, `hyperlink` and `note`: `auto_filter`, `add_table`, `hyperlink` and
  `note` in Ruby and Python, `AutoFilter`, `AddTable`, `Hyperlink` and `Note` in
  .NET and Go, and the names of the ops in Java, JavaScript and PHP. In Java,
  JavaScript and Go the options of `addTable` and `hyperlink` are a `TableOptions`
  and a `HyperlinkOptions`. A table has no style with the table style `"none"`.
  Go removes a filter with `RemoveAutoFilter`, the others with a null range.

### Changed

- `appendRows` extends a table of the sheet over the rows it writes right under
  it: the table's `ref` and that of its filter. The table stays as it is when it
  has a totals row or its data is from a query or an XML map, when the rows have
  no cell in its columns or an array formula there, when it would share a cell
  with another table, a merged range or the filter of the sheet, or when another
  worksheet has its part too. No session that succeeded is refused. A table that
  showed an empty row to type in no longer does once that row is written.
- `setDefinedName` writes the name `_xlnm._FilterDatabase` with `hidden="1"`, as
  Excel writes it.
- The text of the fault `single_cell_range` says that the op takes a range of
  more than one cell, and no longer speaks of merging.
- The text of the refusal `table_header` says, for a `replaceRows` op, which
  table can take other rows.
- The text of the refusal `relationships_unknown` speaks of any relationship an
  op adds or takes out, and no longer of the one to the core properties alone.
- A hyperlink to a Web page or a mail address whose `tooltip`, `location` or
  `display` is the same text as its relationship's `Id` (`rId1`) is no longer
  found to be an `external_link`.
