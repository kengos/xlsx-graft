"""Sends the rows of a row method (``rows``, ``appendRows`` or ``replaceRows``)
to the session's handle, one op line at a time.
"""

from __future__ import annotations

from typing import TYPE_CHECKING

from xlsx_graft import rows_op_lines

if TYPE_CHECKING:
    from xlsx_graft.write_handle import WriteHandle


def send(handle: WriteHandle, name: str, sheet: str, rows: object, columns: object) -> None:
    """Writes ``rows`` as the lines of one or more ops ``name`` on ``sheet``,
    and stops reading them once the engine has ended the session.

    The call takes its number first. The lines the handle holds are sent before
    ``rows`` is read, and ``rows`` is not read when the engine has ended the
    session.

    Raises what :func:`xlsx_graft.rows_op_lines.lines` raises and
    :class:`~xlsx_graft.ClosedError` once ``build`` has returned, and what else
    :meth:`WriteHandle.line <xlsx_graft.write_handle.WriteHandle.line>` raises.
    """
    number = handle.next_number()
    if handle.ended():
        return
    lines = rows_op_lines.lines(name, sheet, rows, columns, handle.line_bytes)
    for json, first_item in lines:
        handle.line(json, number, first_item)
        if handle.ended():
            return
