"""Turns a C ABI status other than ``XLSX_GRAFT_OK`` into a :class:`Diagnostic`,
for a status the engine keeps no failure of: one with no book to keep it (an
open), or after which its diagnostics cannot be read (a panic).

The statuses that refuse a sheet are named as ``xlsx-graft read`` names them
in its end line's ``error.code``; the book's diagnostics say them in full,
naming the sheet. The others name the status codes of
engine/capi/include/xlsx_graft.h.

:func:`of_call` reads why the host failed; :func:`quoting` makes a
diagnostic of the package's own that quotes a text, cut in its message and
whole in its detail.
"""

from __future__ import annotations

from typing import TYPE_CHECKING

from xlsx_graft import quoted
from xlsx_graft.diagnostic import Diagnostic

if TYPE_CHECKING:
    from collections.abc import Callable

    from xlsx_graft.capi import Capi
    from xlsx_graft.write_call import WriteCall

OK = 0
PANIC = 2
IO = 3
INVALID_ARG = 4
REQUEST_INVALID = 11
WRITE_ENDED = 12

CODES = {
    1: ("null_arg", "the engine was passed a null pointer"),
    PANIC: ("panic", "the engine panicked; the call did not complete"),
    IO: ("io", "the host failed to open, read or write a file"),
    INVALID_ARG: ("invalid_arg", "the engine was passed text that is not UTF-8"),
    5: ("workbook_unreadable", "the workbook cannot be read; the diagnostics say why"),
    6: ("sheet_not_found", "no such sheet"),
    7: ("sheet_ambiguous", "more than one sheet has the name, letter case aside"),
    8: ("sheet_not_worksheet", "the sheet is not a worksheet"),
    9: ("sheet_unreadable", "the sheet cannot be read; the diagnostics say why"),
    10: ("closed", "the rows' book was closed"),
}
# REQUEST_INVALID (11) is not in CODES: a view call that gets it raises
# ValueError and does not make a diagnostic. WRITE_ENDED (12) is not in CODES
# either: a write session the engine ended is not a failure of the call, and
# the session's result says why it ended.


def call(status: int, message: str | None = None, detail: str | None = None) -> Diagnostic:
    """The diagnostic for ``status``, the status a C ABI function returned.

    ``message`` is what to say in place of the status's own message, for one
    that knows more (why the host failed), and ``detail`` the whole of it
    when it is cut (empty, as the engine lends it, is none).
    """
    unknown = f"the engine returned status {status}, which this package does not know"
    code, default = CODES.get(status, ("unknown_status", unknown))
    return of(code, message or default, detail or None)


def of_call(status: int, library: Capi | WriteCall) -> Diagnostic:
    """As :func:`call`, with why the host failed for ``XLSX_GRAFT_ERR_IO``.
    ``library`` lends it for the calling thread, so call this right after the
    call that returned ``status``.
    """
    if status != IO:
        return call(status)
    return call(status, library.error_message(), library.error_detail())


def of(code: str, message: str, detail: str | None = None) -> Diagnostic:
    """An ``"error"`` diagnostic of the package's own, not from the engine's
    diagnostics.
    """
    return Diagnostic(code=code, severity="error", message=message, detail=detail)


def quoting(code: str, text: str, say: Callable[[str], str]) -> Diagnostic:
    """As :func:`of`, the message being ``say`` of ``text`` quoted
    (:func:`xlsx_graft.quoted.of`), and the detail ``say`` of the whole
    ``text`` when that says more, a lone surrogate in it being U+FFFD.
    """
    message = say(quoted.of(text))
    whole = say(text)
    if whole == message:
        return of(code, message)
    detail = whole.encode("utf-16", "surrogatepass").decode("utf-16", "replace")
    return of(code, message, detail)
