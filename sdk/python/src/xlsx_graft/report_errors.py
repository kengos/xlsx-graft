"""The errors the reports (:mod:`~xlsx_graft.verify_report`,
:mod:`~xlsx_graft.view_report` and :mod:`~xlsx_graft.write_report`) make from
what the engine returned.
"""

from __future__ import annotations

from typing import Any

from xlsx_graft import quoted, status_diagnostic
from xlsx_graft.result import Result


def bug(status: int) -> str:
    """The message of the :class:`~xlsx_graft.Error` for ``status``, the
    status with which the engine refused a call this package built.
    """
    return f"the engine refused a call this package built (status {status}): a bug of the package"


def unreadable(error: Exception) -> Result[Any]:
    """A failure whose ``error`` is ``diagnostics_unreadable``, with no value
    and no diagnostics. ``error`` is what reading the engine's JSON raised.
    """
    # What the engine wrote may hold text of the workbook: no detail of it.
    message = f"the engine's result could not be read: {quoted.of(str(error))}"
    return Result.failure((), status_diagnostic.of("diagnostics_unreadable", message))
