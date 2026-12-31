# Changelog

## Unreleased

### Added

- The write op `autoFilter` gives a sheet the filter buttons of a range, on a
  sheet the session added or one the workbook had, and removes them with
  `"range": null`. The range is also written as the hidden defined name
  `_xlnm._FilterDatabase` of the sheet. A range that overlaps a table of the
  sheet is refused as `auto_filter_table`. A worksheet that keeps its filter,
  or the sort beside it, inside an `mc:AlternateContent` fails the save with
  `xml_schema_invalid`, which is reported before a problem of its cells
  (`cell_in_formula`). The reference page is `write-ops-tables`. The SDKs have
  no method for it yet: send it with the raw op.
- The write op `addTable` adds a table to a sheet the session added or one the
  workbook had: it writes the header cells, the table part and its
  relationship. Without `lastRow` the table ends at the last row the sheet has
  when the workbook is saved, so the rows can be written after it, also when
  their number is not known. `tableStyle` takes the styles built into Excel,
  and `filterButtons` leaves the filter buttons off. New reasons:
  `column_name_taken`, `table_name_invalid`, `table_name_taken`,
  `table_overlap`, `table_merge`, `tables_too_many` and
  `table_columns_too_many`. A worksheet with an `mc:AlternateContent` around
  its filter, or around or inside its tables, merged ranges or rows, takes no
  table: the save fails with `xml_schema_invalid`. The reference page is
  `write-ops-tables`. The SDKs have no method for it yet: send it with the raw
  op.

### Changed

- `setDefinedName` writes the name `_xlnm._FilterDatabase` with `hidden="1"`, as
  Excel writes it.
- The text of the fault `single_cell_range` says that the op takes a range of
  more than one cell, and no longer speaks of merging.
- The text of the refusal `relationships_unknown` speaks of any relationship an
  op adds, and no longer of the one to the core properties alone.
