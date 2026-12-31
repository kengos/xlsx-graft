# Changelog

## Unreleased

### Added

- The write op `autoFilter` gives a sheet the filter buttons of a range, on a
  sheet the session added or one the workbook had, and removes them with
  `"range": null`. The range is also written as the hidden defined name
  `_xlnm._FilterDatabase` of the sheet. A range that overlaps a table of the
  sheet is refused as `auto_filter_table`. The reference page is
  `write-ops-tables`. The SDKs have no method for it yet: send it with the raw
  op.

### Changed

- `setDefinedName` writes the name `_xlnm._FilterDatabase` with `hidden="1"`, as
  Excel writes it.
- The text of the fault `single_cell_range` says that the op takes a range of
  more than one cell, and no longer speaks of merging.
