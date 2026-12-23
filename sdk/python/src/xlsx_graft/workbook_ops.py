"""The op methods of a write session for the workbook as a whole: its sheets,
its defined names and the styles a session declares.
"""

from __future__ import annotations

from collections.abc import Mapping
from typing import TYPE_CHECKING, Any

from xlsx_graft import op_line

if TYPE_CHECKING:
    from xlsx_graft.write_handle import WriteHandle


class WorkbookOps:
    """The ops of the workbook as a whole, as methods of a
    :class:`~xlsx_graft.WriteSession`. Each writes one op as one line and
    returns ``None``.

    A method takes the values the op needs as positional arguments and the
    keys the op may leave out as keyword-only arguments; a keyword that is
    ``None`` is not sent, while a positional argument that is ``None`` is sent
    as ``null``. The keys of a keyword's mapping, and of the mappings inside
    it, are sent as camelCase (``vertical_align`` as ``verticalAlign``). The
    package does not check the content of a value: the engine does, and ends
    the session with an ``op_invalid`` or ``op_refused`` diagnostic for one it
    does not take.

    Every method raises ``TypeError`` for a value JSON cannot write,
    ``ValueError`` for a NaN, an infinity or a string holding a lone
    surrogate, ``RecursionError`` for values nested past Python's recursion
    limit, and :class:`~xlsx_graft.ClosedError` once ``build`` has returned.
    """

    _handle: WriteHandle

    def add_sheet(self, name: str, *, position: int | None = None) -> None:
        """Adds a sheet named ``name``, at ``position`` counted from 1, or
        after the last sheet when ``position`` is ``None``.
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields("addSheet", {"name": name}, position=position),
        )

    def rename_sheet(self, sheet: str, name: str) -> None:
        """Gives the sheet ``sheet`` the name ``name``; what the sheet holds is
        kept.
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields("renameSheet", {"sheet": sheet, "name": name}),
        )

    def delete_sheet(self, sheet: str) -> None:
        """Deletes the sheet ``sheet``."""
        op_line.send(self._handle, lambda: op_line.fields("deleteSheet", {"sheet": sheet}))

    def move_sheet(self, sheet: str, position: int) -> None:
        """Moves the sheet ``sheet`` to ``position``, counted from 1."""
        op_line.send(
            self._handle,
            lambda: op_line.fields("moveSheet", {"sheet": sheet, "position": position}),
        )

    def set_sheet_state(self, sheet: str, state: str) -> None:
        """Makes the sheet ``sheet`` visible, hidden or very hidden: ``state``
        is ``"visible"``, ``"hidden"`` or ``"veryHidden"``.
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields("setSheetState", {"sheet": sheet, "state": state}),
        )

    def activate_sheet(self, sheet: str) -> None:
        """Makes the sheet ``sheet`` the active sheet."""
        op_line.send(self._handle, lambda: op_line.fields("activateSheet", {"sheet": sheet}))

    def set_defined_name(self, name: str, formula: str, *, scope: str | None = None) -> None:
        """Sets the defined name ``name`` to ``formula``, written without a
        leading ``=``, replacing the name of the same scope. ``scope`` is the
        sheet the name is scoped to, the workbook when ``None``.
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields(
                "setDefinedName", {"name": name, "formula": formula}, scope=scope
            ),
        )

    def remove_defined_name(self, name: str, *, scope: str | None = None) -> None:
        """Removes the defined name ``name``. ``scope`` is the sheet the name is
        scoped to, the workbook when ``None``.
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields("removeDefinedName", {"name": name}, scope=scope),
        )

    def style(
        self,
        name: str,
        *,
        font: Mapping[str, Any] | None = None,
        fill: Mapping[str, Any] | None = None,
        border: Mapping[str, Any] | None = None,
        number_format: str | None = None,
        alignment: Mapping[str, Any] | None = None,
        protection: Mapping[str, Any] | None = None,
    ) -> None:
        """Declares a style under ``name``, declared once, for the ``style`` of a
        cell, a column or a cell op to use. The groups are mappings by the
        engine's keys, in snake_case or camelCase
        (``{"bold": True, "vertical_align": "superscript"}``):

        * ``font``: ``name``, ``size``, ``bold``, ``italic``, ``strike``,
          ``underline``, ``color`` and ``vertical_align``
        * ``fill``: a pattern fill: ``pattern``, ``foreground`` and
          ``background``
        * ``border``: the edges ``left``, ``right``, ``top``, ``bottom`` and
          ``diagonal``, each a mapping of ``style`` and ``color``, and
          ``diagonal_up`` and ``diagonal_down``
        * ``number_format``: a number format code
        * ``alignment``: ``horizontal``, ``vertical``, ``wrap_text``,
          ``shrink_to_fit``, ``indent`` and ``text_rotation``
        * ``protection``: ``locked`` and ``hidden``
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields(
                "style",
                {"name": name},
                font=font,
                fill=fill,
                border=border,
                number_format=number_format,
                alignment=alignment,
                protection=protection,
            ),
        )
