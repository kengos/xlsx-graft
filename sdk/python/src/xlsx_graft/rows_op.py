"""The ``dict`` of an op that writes rows: ``rows``, ``appendRows`` or
``replaceRows``. All the rows are read and written in one op.
"""

from __future__ import annotations

from collections.abc import Iterable, Mapping, Sequence
from typing import Any

from xlsx_graft import cell_json, policy


def line(name: str, sheet: str, rows: object, columns: object) -> dict[str, Any]:
    """The op ``name`` on ``sheet``, with its keys in the order ``op``,
    ``sheet``, ``columns`` (when not ``None``) and ``rows``.

    A ``str``, ``bytes``, ``bytearray`` or a value that is not iterable is
    given as ``rows`` as it is: the engine refuses a ``str`` and a value that
    is not iterable, and JSON cannot write ``bytes`` and ``bytearray``.

    Raises ``TypeError`` for a cell :func:`xlsx_graft.cell_json.call` refuses,
    and what iterating over ``rows`` raises.
    """
    op: dict[str, Any] = {"op": name, "sheet": sheet}
    if columns is not None:
        if isinstance(columns, Sequence) and not isinstance(columns, str | bytes | bytearray):
            columns = list(columns)
        op["columns"] = policy.camelized(columns)
    if isinstance(rows, str | bytes | bytearray) or not isinstance(rows, Iterable):
        op["rows"] = rows
    else:
        op["rows"] = [_row(row) for row in rows]
    return op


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
