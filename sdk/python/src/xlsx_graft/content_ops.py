"""The op methods of a write session for the content of one sheet."""

from __future__ import annotations

from collections.abc import Iterable, Mapping, Sequence
from typing import TYPE_CHECKING, Any, overload

from xlsx_graft import op_line, rows_op, tagged_cell

if TYPE_CHECKING:
    from xlsx_graft.write_handle import WriteHandle


class _Omitted:
    """The ``value`` of :meth:`ContentOps.cell` when the caller leaves it out,
    which is not the same as ``None``: ``None`` is sent as ``null``.
    """

    def __repr__(self) -> str:
        return "<omitted>"


_OMITTED = _Omitted()


class ContentOps:
    """The ops of the content of one sheet, as methods of a
    :class:`~xlsx_graft.WriteSession`. Each returns ``None``.

    A method takes the values the op needs as positional arguments and the
    keys the op may leave out as keyword-only arguments; a keyword that is
    ``None`` is not sent, while a positional argument that is ``None`` is sent
    as ``null``. The keys of a keyword's mapping, and of the mappings inside
    it, are sent as camelCase. The package does not check the content of a
    value: the engine does, and ends the session with an ``op_invalid`` or
    ``op_refused`` diagnostic for one it does not take.

    Every method raises ``TypeError`` for a value JSON cannot write,
    ``ValueError`` for a NaN, an infinity or a string holding a lone
    surrogate, ``RecursionError`` for values nested past Python's recursion
    limit, and :class:`~xlsx_graft.ClosedError` once ``build`` has returned.
    """

    _handle: WriteHandle

    def rows(
        self,
        sheet: str,
        rows: Iterable[Sequence[Any] | Mapping[str, Any]],
        *,
        columns: Sequence[Mapping[str, Any]] | None = None,
    ) -> None:
        """Writes rows to a sheet the session added.

        ``rows`` is an iterable of rows, each a ``list`` or ``tuple`` of cells
        or a mapping (``{"row": 2, "height": 30, "cells": [...]}``); a cell is
        a value the table of Cell values in docs/sdk.md lists. ``columns`` is
        the type and style of each column
        (``[{"type": "date", "style": "Day"}]``), sent with each line.

        The rows are read one at a time and sent as the lines of one or more
        ``rows`` ops on the same sheet, each line at most a size the package
        chooses, or at most the policy's ``maxOpsLineBytes`` when the policy's
        value is smaller, so the memory used does not grow with the number of
        rows. A row that leaves out ``row`` is numbered after the row before
        it, also when that row is in the op line before. A row that alone makes
        a line longer than this limit is sent alone in one line, and the engine
        decides whether it is too large (``too_large``). A ``str`` or a value
        that is not iterable is sent as the value of ``rows`` unchanged, and
        the engine refuses it; ``bytes`` and ``bytearray`` raise ``TypeError``
        (when the session has not stopped). Empty rows send one op with no
        rows.

        The method first sends the ops the package holds, and reads no rows
        when the session has stopped. It sends each op line once the line is
        complete, and when the engine stops the session at that line it reads
        no more rows (the row that closed the line has been read and is not
        sent). When a cell raises in the middle of the rows (or iterating over
        ``rows`` does), the op lines completed before that row have been sent:
        a ``build`` that catches the exception and goes on saves those rows,
        and the rows read after the last completed line are not sent; when the
        exception leaves ``build``, nothing is saved.

        Also raises ``TypeError`` for a cell of a type the table does not list.
        """
        rows_op.send(self._handle, "rows", sheet, rows, columns)

    def append_rows(
        self,
        sheet: str,
        rows: Iterable[Sequence[Any] | Mapping[str, Any]],
        *,
        columns: Sequence[Mapping[str, Any]] | None = None,
    ) -> None:
        """Writes rows after the last row of a sheet the workbook had, and
        after the rows the ops before this call wrote to the sheet. ``rows`` and
        ``columns`` are read and sent as for :meth:`rows`. When the first row of
        the call leaves out ``row``, it is numbered after the last row the sheet
        had or the last row the ops before this call wrote to the sheet,
        whichever is later; a later row that leaves out ``row`` is numbered
        after the row before it, also when that row is in the op line before.
        Raises what :meth:`rows` raises.
        """
        rows_op.send(self._handle, "appendRows", sheet, rows, columns)

    def replace_rows(
        self,
        sheet: str,
        rows: Iterable[Sequence[Any] | Mapping[str, Any]],
        *,
        columns: Sequence[Mapping[str, Any]] | None = None,
    ) -> None:
        """Writes rows in place of the rows of a sheet the workbook had.
        ``rows`` and ``columns`` are read and sent as for :meth:`rows`; a row
        that leaves out ``row`` is numbered after the row before it, also when
        that row is in the op line before. The first ``replaceRows`` op of the
        session on the sheet replaces its rows (empty rows then remove all of
        them); a later call on the same sheet writes after the last row the
        ``replaceRows`` op before it on the same sheet wrote. Raises what
        :meth:`rows` raises.
        """
        rows_op.send(self._handle, "replaceRows", sheet, rows, columns)

    @overload
    def cell(
        self, sheet: str, at: str, *, style: str | None = None, replace_format: bool | None = None
    ) -> None: ...

    @overload
    def cell(
        self,
        sheet: str,
        at: str,
        value: object,
        *,
        style: str | None = None,
        replace_format: bool | None = None,
    ) -> None: ...

    def cell(
        self,
        sheet: str,
        at: str,
        value: object = _OMITTED,
        *,
        style: str | None = None,
        replace_format: bool | None = None,
    ) -> None:
        """Writes one cell, at the reference ``at`` (such as ``"B3"``).

        ``value`` is a value the table of Cell values in docs/sdk.md lists;
        ``None`` empties the cell of a sheet the opened workbook had (on a
        sheet the session added, the engine refuses it without a style). Left
        out, the op writes the style alone.
        ``style`` is the name of a declared style, and ``replace_format`` true
        gives the cell the format of ``style`` alone in place of its own.

        Also raises ``TypeError`` for a value of a type the table does not
        list, and for a mapping with the key ``style`` when ``style`` is given
        too; ``ValueError`` for a mapping with the key ``op``, ``sheet`` or
        ``at``, which the cell op sets.
        """

        def make() -> dict[str, Any]:
            if value is _OMITTED:
                tagged = {} if style is None else {"style": style}
            else:
                tagged = tagged_cell.call(value, style)
            key = next((key for key in ("op", "sheet", "at") if key in tagged), None)
            if key is not None:
                message = f"the cell has the key {key!r}, which the cell op sets"
                raise ValueError(message)
            return op_line.fields(
                "cell", {"sheet": sheet, "at": at, **tagged}, replace_format=replace_format
            )

        op_line.send(self._handle, make)

    def merge(
        self,
        sheet: str,
        range: str,  # noqa: A002 (the op's key, and the name the Ruby SDK gives it)
        *,
        clear_values: bool | None = None,
    ) -> None:
        """Merges ``range``, a range of more than one cell such as ``"A1:B2"``.
        ``clear_values`` true clears the values of the cells other than the
        top-left one.
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields(
                "merge", {"sheet": sheet, "range": range}, clear_values=clear_values
            ),
        )

    def unmerge(
        self,
        sheet: str,
        range: str,  # noqa: A002 (the op's key, and the name the Ruby SDK gives it)
    ) -> None:
        """Removes the merge of ``range`` of a sheet the workbook had, the range
        with the corners it was merged with.
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields("unmerge", {"sheet": sheet, "range": range}),
        )

    def column_width(self, sheet: str, columns: str, width: float | None) -> None:
        """Gives ``columns``, a column or a range of columns such as ``"B:D"``,
        the width ``width`` in characters. ``None`` removes the width the
        columns have, and is sent as ``null``.
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields(
                "columnWidth", {"sheet": sheet, "columns": columns, "width": width}
            ),
        )

    def row_height(self, sheet: str, row: int, height: float | None) -> None:
        """Gives the row ``row`` (counted from 1) of a sheet the workbook had a
        height of ``height`` points. ``None`` removes the height, and is sent as
        ``null``.
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields("rowHeight", {"sheet": sheet, "row": row, "height": height}),
        )

    def freeze_panes(
        self, sheet: str, *, rows: int | None = None, columns: int | None = None
    ) -> None:
        """Freezes the first ``rows`` rows and ``columns`` columns of a sheet.
        No rows are frozen when ``rows`` is ``None``, and no columns when
        ``columns`` is ``None``.
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields("freezePanes", {"sheet": sheet}, rows=rows, columns=columns),
        )

    def protect_sheet(
        self,
        sheet: str,
        *,
        password: str | None = None,
        salt: str | None = None,
        spin_count: int | None = None,
        allow: Mapping[str, Any] | None = None,
    ) -> None:
        """Protects a sheet. ``password`` is the password, whose hash the
        engine writes; the sheet is protected without one when ``None``.
        ``salt`` is the salt of the hash, 16 bytes in base64, ``spin_count``
        its spin count, and ``allow`` what the protected sheet allows, each a
        boolean (``{"format_cells": True}``).
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields(
                "protectSheet",
                {"sheet": sheet},
                password=password,
                salt=salt,
                spin_count=spin_count,
                allow=allow,
            ),
        )

    def unprotect_sheet(self, sheet: str) -> None:
        """Removes the protection of a sheet the workbook had."""
        op_line.send(self._handle, lambda: op_line.fields("unprotectSheet", {"sheet": sheet}))
