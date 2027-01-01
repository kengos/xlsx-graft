"""The session a :meth:`Writer.create <xlsx_graft.Writer.create>` call gives
the caller's ``build`` function.
"""

from __future__ import annotations

from collections.abc import Mapping
from typing import TYPE_CHECKING, Any

from xlsx_graft import op_json
from xlsx_graft.content_ops import ContentOps
from xlsx_graft.link_ops import LinkOps
from xlsx_graft.table_ops import TableOps
from xlsx_graft.workbook_ops import WorkbookOps

if TYPE_CHECKING:
    from xlsx_graft.write_handle import WriteHandle


class WriteSession(WorkbookOps, ContentOps, TableOps, LinkOps):
    """The session a :class:`~xlsx_graft.Writer` gives its ``build``
    function: the session's ops are written on it. It has no way to close or
    save the session; the writer does when ``build`` returns, and a session
    used after that raises :class:`~xlsx_graft.ClosedError`.

    Each op has a method named after it (``add_sheet`` for ``addSheet``), and
    :meth:`raw_op` writes any op.

    Example::

        def build(book):
            book.add_sheet("Sheet1")
            if book.stopped:
                print("stopped")

        writer.create("out.xlsx", build)
    """

    def __init__(self, handle: WriteHandle) -> None:
        self._handle = handle

    def raw_op(self, op: Mapping[str, Any]) -> None:
        """Writes one op, a mapping by the engine's names, as one line; the
        keys are not changed.

        Every call counts toward the call number of the op, one that raises
        included. A mapping that is not a ``dict`` (a ``MappingProxyType``)
        is copied into a ``dict`` to be written; any other value is written
        as it is, and the engine refuses a line that is not an object.

        Raises ``TypeError`` for an op JSON cannot write as it is (a value of
        a type JSON has none of, such as a ``Decimal`` or a ``set``),
        ``ValueError`` for a NaN, an infinity, or a string holding a lone
        surrogate, ``RecursionError`` for dicts and lists nested past
        Python's recursion limit, and :class:`~xlsx_graft.ClosedError` once
        ``build`` has returned. As every op method, it also raises
        :class:`~xlsx_graft.SessionInterruptedError` once an exception has
        interrupted the session while it held or sent an op, and
        ``RuntimeError`` in a signal handler that came in the middle of another
        call of the session.
        """
        number = self._handle.next_number()
        written = dict(op) if isinstance(op, Mapping) and not isinstance(op, dict) else op
        self._handle.line(op_json.line(written), number)

    @property
    def stopped(self) -> bool:
        """Whether the engine has ended the session, as it does at the first
        op that is not valid or is refused. Reading it sends the ops written
        so far first. Once it is true, an op written sends nothing, and the
        :class:`~xlsx_graft.Result` of the writer's call says why. It is true
        too, with nothing sent, once an exception has interrupted the session
        while it held or sent an op; an op written then raises
        :class:`~xlsx_graft.SessionInterruptedError`, and so does the writer's
        call when ``build`` returns.

        Raises :class:`~xlsx_graft.ClosedError` once ``build`` has returned.
        """
        return self._handle.stopped
