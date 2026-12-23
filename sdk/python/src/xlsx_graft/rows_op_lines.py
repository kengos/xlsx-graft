"""Splits the rows of a ``rows``, ``appendRows`` or ``replaceRows`` op into the
lines of one or more ops of the same name on the same sheet, so that the rows
are read one at a time and no line grows with the number of rows.

A line is closed before the row that would make it longer than the limit; a
row that alone makes a line longer than the limit is a line of its own, and
the engine decides whether it is too large. The engine numbers a row that
leaves out ``row`` after the row before it, also when that row is in the op
line before, so splitting the rows changes no row number.
"""

from __future__ import annotations

from collections.abc import Iterable, Iterator, Mapping, Sequence
from typing import Any

from xlsx_graft import cell_json, op_line, policy


def lines(
    name: str, sheet: str, rows: object, columns: object, limit: int
) -> Iterator[tuple[bytes, int]]:
    """Each line of the ops ``name`` on ``sheet``, without a line break, with
    which element of ``rows`` its first row is (from 0; 0 for a line that holds
    no row). The keys of a line are ``op``, ``sheet``, ``columns`` (when not
    ``None``) and ``rows``, in that order.

    ``rows`` is read one row at a time, as the caller iterates over the lines:
    when a line that is not the last is yielded, one row past it has been read,
    and no more. A ``str``, ``bytes``, ``bytearray`` or a value that is not
    iterable is the value of ``rows`` of one line as it is: the engine refuses a
    ``str`` and a value that is not iterable, and JSON cannot write ``bytes``
    and ``bytearray``. Empty rows give one line with no rows. ``limit`` is the
    most bytes a line may have.

    Raises ``TypeError`` for a cell :func:`xlsx_graft.cell_json.call` refuses,
    what :func:`xlsx_graft.op_line.json_line` raises, and what iterating over
    ``rows`` raises; the lines before the failing row have been yielded.
    """
    keys: dict[str, Any] = {"op": name, "sheet": sheet}
    if columns is not None:
        if isinstance(columns, Sequence) and not isinstance(columns, str | bytes | bytearray):
            columns = list(columns)
        keys["columns"] = policy.camelized(columns)
    # The object without its closing brace, up to the value of "rows".
    start = op_line.json_line(keys)[:-1] + b',"rows":'
    if isinstance(rows, str | bytes | bytearray) or not isinstance(rows, Iterable):
        yield start + op_line.json_line(rows) + b"}", 0
        return
    head = start + b"["
    line = bytearray(head)
    first = 0
    for index, row in enumerate(rows):
        written = op_line.json_line(_row(row))
        # 3 more bytes: the "," before the row and the "]}" that ends the line.
        if len(line) > len(head) and len(line) + len(written) + 3 > limit:
            yield bytes(line) + b"]}", first
            line = bytearray(head)
            first = index
        if len(line) > len(head):
            line += b","
        line += written
    yield bytes(line) + b"]}", first


# A list or a tuple is the cells of a row; a Mapping is a row, whose cells are
# converted when they are a list or a tuple. Any other value is sent
# unconverted, and the engine refuses it with `not_object`.
def _row(row: object) -> Any:
    if isinstance(row, list | tuple):
        return {"cells": [cell_json.call(cell) for cell in row]}
    if not isinstance(row, Mapping):
        return row
    written = policy.camelized(row)
    cells = written.get("cells")
    if not isinstance(cells, list | tuple):
        return written
    return {**written, "cells": [cell_json.call(cell) for cell in cells]}
