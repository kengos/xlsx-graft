"""The op methods of a write session for a table and for the filter of a sheet."""

from __future__ import annotations

from collections.abc import Sequence
from typing import TYPE_CHECKING, Any

from xlsx_graft import op_line

if TYPE_CHECKING:
    from xlsx_graft.write_handle import WriteHandle


class TableOps:
    """The ops of a table and of the filter of one sheet, as methods of a
    :class:`~xlsx_graft.WriteSession`. Each writes one op as one line and
    returns ``None``.

    A method takes the values the op needs as positional arguments and the
    keys the op may leave out as keyword-only arguments; a keyword that is
    ``None`` is not sent, while a positional argument that is ``None`` is sent
    as ``null``. The package does not check the content of a value: the engine
    does, and ends the session with an ``op_invalid`` or ``op_refused``
    diagnostic for one it does not take.

    Every method raises ``TypeError`` for a value JSON cannot write,
    ``ValueError`` for a NaN, an infinity or a string holding a lone
    surrogate, ``RecursionError`` for values nested past Python's recursion
    limit, and :class:`~xlsx_graft.ClosedError` once ``build`` has returned.
    """

    _handle: WriteHandle

    def auto_filter(
        self,
        sheet: str,
        range: str | None,  # noqa: A002 (the op's key, and the name the Ruby SDK gives it)
    ) -> None:
        """Gives a sheet the filter buttons of ``range``, from the row of the
        headers to the last row, such as ``"A1:D10"``. ``None`` removes the
        filter, and is sent as ``null``.
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields("autoFilter", {"sheet": sheet, "range": range}),
        )

    def add_table(
        self,
        sheet: str,
        name: str,
        at: str,
        columns: Sequence[str],
        *,
        last_row: int | None = None,
        table_style: str | None = None,
        filter_buttons: bool | None = None,
    ) -> None:
        """Adds a table to a sheet: its header row, which the op writes, and
        the rows below it, which other ops write. On a sheet the session added,
        call it before the rows of the table.

        ``name`` is the table's name, which formulas use, ``at`` its top-left
        cell (such as ``"A1"``) and ``columns`` the names of the columns, from
        the left. ``last_row`` is the last row of the table; without it the
        table ends at the last row of the sheet. ``table_style`` is a table
        style built into Excel, or ``"none"`` for no style; left out it is
        ``TableStyleMedium2``. ``filter_buttons`` false leaves the filter
        buttons off the header cells.
        """

        def make() -> dict[str, Any]:
            names: object = columns
            if isinstance(names, Sequence) and not isinstance(names, str | bytes | bytearray):
                names = list(names)
            return op_line.fields(
                "addTable",
                {"sheet": sheet, "name": name, "at": at, "columns": names},
                last_row=last_row,
                table_style=table_style,
                filter_buttons=filter_buttons,
            )

        op_line.send(self._handle, make)
