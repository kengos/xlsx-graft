"""The op methods of a write session for the content of one sheet."""

from __future__ import annotations

from collections.abc import Iterable, Mapping, Sequence
from typing import TYPE_CHECKING, Any, overload

from xlsx_graft import op_line, rows_op, tagged_cell

if TYPE_CHECKING:
    from xlsx_graft.write_handle import WriteHandle


class _Omitted:
    """The ``value`` of :meth:`ContentOps.cell` when the caller leaves it out,
    which is not the same as ``None``: ``None`` empties the cell.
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
        a value the table of Cell values in docs/sdk.md lists. All the rows are
        read and sent in one op. A ``str`` or a value that is not iterable is
        sent as the value of ``rows`` unchanged, and the engine refuses it;
        ``bytes`` and ``bytearray`` raise ``TypeError``. ``columns`` is the type
        and style of each column
        (``[{"type": "date", "style": "Day"}]``).

        Also raises ``TypeError`` for a cell of a type the table does not list.
        """
        op_line.send(self._handle, lambda: rows_op.line("rows", sheet, rows, columns))

    def append_rows(
        self,
        sheet: str,
        rows: Iterable[Sequence[Any] | Mapping[str, Any]],
        *,
        columns: Sequence[Mapping[str, Any]] | None = None,
    ) -> None:
        """Writes rows after the last row of a sheet the workbook had.
        ``rows`` and ``columns`` are as for :meth:`rows`. Raises what
        :meth:`rows` raises.
        """
        op_line.send(self._handle, lambda: rows_op.line("appendRows", sheet, rows, columns))

    def replace_rows(
        self,
        sheet: str,
        rows: Iterable[Sequence[Any] | Mapping[str, Any]],
        *,
        columns: Sequence[Mapping[str, Any]] | None = None,
    ) -> None:
        """Writes rows in place of the rows of a sheet the workbook had.
        ``rows`` and ``columns`` are as for :meth:`rows`. Raises what
        :meth:`rows` raises.
        """
        op_line.send(self._handle, lambda: rows_op.line("replaceRows", sheet, rows, columns))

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
        ``None`` empties the cell. Left out, the op writes the style alone.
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
