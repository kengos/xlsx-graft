"""Turns what a write session returned into a :class:`~xlsx_graft.Result`: the
status of its finish, the result's JSON ``{"ok", "error", "diagnostics",
"carriedDiagnostics", "stylesPart", "sheets", ...}``, the workbook's bytes
:meth:`WriteHandle.finish <xlsx_graft.write_handle.WriteHandle.finish>`
returned, and the handle, which keeps the number of the call that wrote each
line.
"""

from __future__ import annotations

import json
import re
from typing import TYPE_CHECKING, Any

from xlsx_graft import engine_diagnostics, report_errors, status_diagnostic
from xlsx_graft.errors import Error
from xlsx_graft.result import Result
from xlsx_graft.write_output import (
    WriteOutput,
    WriteOutputSheet,
    WriteOutputStop,
    WriteOutputStylesPart,
)

if TYPE_CHECKING:
    from xlsx_graft.diagnostic import Diagnostic
    from xlsx_graft.write_handle import WriteHandle

# A JSON pointer into the rows of an op: /rows/N or a pointer under it. [0-9]
# and not \d, which also matches the digits of other scripts.
_ROWS = re.compile(r"/rows/([0-9]+)(?:/.*)?", re.DOTALL)


def call(
    status: int, data: bytes, workbook: bytes | None, handle: WriteHandle
) -> Result[WriteOutput]:
    """``data`` is the result's JSON as the engine wrote it, UTF-8, and
    ``workbook`` the bytes of the workbook (``None`` for a session that wrote a
    file, and when the result is not ok).

    A successful result when ``ok`` is true. Its value is a
    :class:`~xlsx_graft.write_output.WriteOutput` whether ``ok`` is true or
    not, with the engine's diagnostics and, for a failure, the engine's
    ``error``. The value is ``None`` only when the package failed to get a result
    JSON it can read (a status other than ``XLSX_GRAFT_OK``, or JSON it cannot
    read, which is a ``diagnostics_unreadable`` failure).

    Raises :class:`~xlsx_graft.Error` for ``XLSX_GRAFT_ERR_INVALID_ARG``,
    which only a call the package built wrongly gets.
    """
    if status == status_diagnostic.OK:
        return _parsed(data, workbook, handle)
    if status == status_diagnostic.INVALID_ARG:
        raise Error(report_errors.bug(status))
    return Result.failure((), status_diagnostic.call(status))


def _parsed(data: bytes, workbook: bytes | None, handle: WriteHandle) -> Result[WriteOutput]:
    try:
        report = json.loads(data.decode("utf-8"))
        diagnostics = _diagnostics(report["diagnostics"])
        output = WriteOutput(
            workbook=workbook,
            sheets=tuple(_sheet(record) for record in report["sheets"]),
            styles_part=_styles_part(report["stylesPart"]),
            carried_diagnostics=_diagnostics(report["carriedDiagnostics"]),
            stop=_stop(diagnostics, handle),
        )
        if report["ok"] is True:
            return Result.ok(output, diagnostics)
        return Result.failure(diagnostics, engine_diagnostics.failure(report["error"]), output)
    except (*engine_diagnostics.UNREADABLE, AttributeError) as error:
        return report_errors.unreadable(error)


def _diagnostics(records: list[dict[str, Any]]) -> tuple[Diagnostic, ...]:
    return tuple(engine_diagnostics.diagnostic(record) for record in records)


def _sheet(record: dict[str, Any]) -> WriteOutputSheet:
    return WriteOutputSheet(
        name=record["name"],
        added=record["added"],
        first_row=record["firstRow"],
        last_row=record["lastRow"],
        rows_op=record["rowsOp"],
    )


def _styles_part(record: dict[str, Any] | None) -> WriteOutputStylesPart | None:
    if record is None:
        return None
    return WriteOutputStylesPart(
        cell_formats=record["cellFormats"], cell_formats_added=record["cellFormatsAdded"]
    )


# Where the engine stopped: the call that wrote the line of the first
# diagnostic whose severity is "error", and the element of the call's rows that
# the pointer of the error names. None when no diagnostic is an error, when that
# diagnostic has no line, and when WriteHandle.number_at returns None for that
# line: a line not in the chunk the engine ended the session in, or the create,
# open or save line.
def _stop(diagnostics: tuple[Diagnostic, ...], handle: WriteHandle) -> WriteOutputStop | None:
    error = next((d for d in diagnostics if d.severity == "error"), None)
    if error is None:
        return None
    line = error.location.get("line")
    number = None if line is None else handle.number_at(line)
    if line is None or number is None:
        return None
    item = _item(error.location.get("pointer"), handle.first_item_at(line))
    return WriteOutputStop(call=number, item=item)


# The element of the rows the error is at: where the op line starts plus the
# number N of a pointer that is /rows/N or a pointer under it; None for any
# other pointer, and for a line that is not a line of a row method's op.
def _item(pointer: object, first_item: int | None) -> int | None:
    if first_item is None or not isinstance(pointer, str):
        return None
    match = _ROWS.fullmatch(pointer)
    return None if match is None else first_item + int(match[1])
