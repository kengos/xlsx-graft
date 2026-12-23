"""Turns what a write session returned into a :class:`~xlsx_graft.Result`: the
status of its finish, the result's JSON ``{"ok", "error", "diagnostics",
...}`` and the workbook's bytes :meth:`WriteHandle.finish
<xlsx_graft.write_handle.WriteHandle.finish>` returned.
"""

from __future__ import annotations

from xlsx_graft import verify_report
from xlsx_graft.result import Result


def call(status: int, data: bytes, workbook: bytes | None) -> Result[bytes]:
    """``data`` is the result's JSON as the engine wrote it, UTF-8.

    A successful result when ``ok`` is true, its value the workbook's bytes
    for a session in memory and ``None`` for one that wrote a file. A failure
    keeps the engine's diagnostics and error, with no value. A status other
    than ``XLSX_GRAFT_OK`` is a failure whose ``error`` names it, and JSON
    that cannot be read is a ``diagnostics_unreadable`` failure.

    Raises :class:`~xlsx_graft.Error` for ``XLSX_GRAFT_ERR_INVALID_ARG``,
    which only a call the package built wrongly gets.
    """
    result = verify_report.call(status, data)
    if result.success:
        return Result(success=True, value=workbook, diagnostics=result.diagnostics)
    return Result.failure(result.diagnostics, result.error)
