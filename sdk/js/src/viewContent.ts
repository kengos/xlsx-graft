/**
 * Reads the keys of the `tree` and `describe_sheet` JSON, after `ok`, `error`
 * and `diagnostics`, into a {@link Tree} or a {@link Grid}. A key it does not
 * know is ignored. JSON that lacks a key the engine always writes, that has a
 * value of another type for a key read here, or that has a `target` without
 * exactly one of `part` and `external`, throws a TypeError that names the key.
 */

import { Grid, GridCell, GridRow, GridTruncated } from './grid.js';
import {
  bool,
  field,
  type JsonObject,
  list,
  number,
  object,
  optional,
  orNull,
  text,
  texts,
} from './jsonRecord.js';
import { Tree, TreePart, TreeRelationship, TreeTarget } from './tree.js';
import { SheetInfo, sheetKind, sheetState } from './values.js';

/** The tree the parsed JSON `view` holds. */
export function tree(view: JsonObject): Tree {
  return new Tree(
    bool(view, 'complete'),
    bool(view, 'relationshipsKnown'),
    list(view, 'relationships').map(relationship),
    list(view, 'parts').map(part),
  );
}

/** The grid the parsed JSON `view` holds. */
export function grid(view: JsonObject): Grid {
  return new Grid(
    sheet(orNull(view, 'sheet', object)),
    orNull(view, 'dimension', text),
    orNull(view, 'used', text),
    orNull(view, 'shown', text),
    truncated(object(view, 'truncated')),
    bool(view, 'complete'),
    list(view, 'rows').map(row),
    texts(view, 'merges'),
  );
}

function part(record: JsonObject): TreePart {
  return new TreePart(
    text(record, 'name'),
    orNull(record, 'contentType', text),
    bool(record, 'contentTypeKnown'),
    number(record, 'size'),
    number(record, 'compressedSize'),
    bool(record, 'readable'),
    orNull(record, 'referenced', bool),
    bool(record, 'relationshipsKnown'),
    list(record, 'relationships').map(relationship),
  );
}

function relationship(record: JsonObject): TreeRelationship {
  return new TreeRelationship(
    text(record, 'id'),
    text(record, 'type'),
    target(object(record, 'target')),
  );
}

function target(record: JsonObject): TreeTarget {
  const part = optional(record, 'part', text) ?? null;
  const external = optional(record, 'external', text) ?? null;
  if ((part === null) === (external === null)) {
    throw new TypeError('`target` does not have exactly one of `part` and `external`');
  }
  return new TreeTarget(part, external);
}

function sheet(value: JsonObject | null): SheetInfo | null {
  if (value === null) {
    return null;
  }
  return new SheetInfo(
    number(value, 'index'),
    text(value, 'name'),
    sheetKind(text(value, 'kind')),
    sheetState(text(value, 'state')),
  );
}

function truncated(record: JsonObject): GridTruncated {
  return new GridTruncated(bool(record, 'rows'), bool(record, 'columns'), bool(record, 'merges'));
}

function row(record: JsonObject): GridRow {
  return new GridRow(number(record, 'row'), list(record, 'cells').map(cell));
}

function cell(record: JsonObject): GridCell {
  return new GridCell(
    text(record, 'ref'),
    text(record, 'type'),
    cellValue(record),
    optional(record, 'truncated', bool) ?? false,
  );
}

function cellValue(record: JsonObject): string | number | boolean {
  const value = field(record, 'value');
  if (typeof value !== 'string' && typeof value !== 'number' && typeof value !== 'boolean') {
    throw new TypeError('`value` is not a string, a number or a boolean');
  }
  return value;
}
