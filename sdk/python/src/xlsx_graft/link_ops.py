"""The op methods of a write session for the links and notes of one sheet."""

from __future__ import annotations

from collections.abc import Mapping
from typing import TYPE_CHECKING, Any

from xlsx_graft import op_line

if TYPE_CHECKING:
    from xlsx_graft.write_handle import WriteHandle


class LinkOps:
    """The ops of the links and notes of one sheet, as methods of a
    :class:`~xlsx_graft.WriteSession`. Each writes one op as one line and
    returns ``None``.

    A method takes the values the op needs as positional arguments and the
    keys the op may leave out as keyword-only arguments; a keyword that is
    ``None`` is not sent. The keys of a keyword's mapping are sent as
    camelCase. The package does not check the content of a value: the engine
    does, and ends the session with an ``op_invalid`` or ``op_refused``
    diagnostic for one it does not take.

    Every method raises ``TypeError`` for a value JSON cannot write,
    ``ValueError`` for a NaN, an infinity or a string holding a lone
    surrogate, ``RecursionError`` for values nested past Python's recursion
    limit, and :class:`~xlsx_graft.ClosedError` once ``build`` has returned.
    """

    _handle: WriteHandle

    def hyperlink(
        self,
        sheet: str,
        range: str,  # noqa: A002 (the op's key, and the name the Ruby SDK gives it)
        *,
        url: str | None = None,
        target: Mapping[str, Any] | None = None,
        defined_name: str | None = None,
        tooltip: str | None = None,
    ) -> None:
        """Adds a link to ``range``, a cell or a range such as ``"A2:B2"``, or
        replaces the link of the same range. A link that shares a cell with
        another and has not the same range is refused when the workbook is
        saved (``hyperlink_overlap``). Give one of ``url``, ``target`` and
        ``defined_name``. The op writes no text and no format: give the cell
        those with the ops of the content.

        ``url`` is an ``http://``, ``https://`` or ``mailto:`` address,
        ``target`` cells of the workbook (``{"sheet": "Data", "range": "B2"}``,
        the ``range`` ``"A1"`` when left out), ``defined_name`` a defined name
        of the workbook or of the sheet, and ``tooltip`` what is shown when the
        pointer is over the link.
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields(
                "hyperlink",
                {"sheet": sheet, "range": range},
                url=url,
                target=target,
                defined_name=defined_name,
                tooltip=tooltip,
            ),
        )

    def note(self, sheet: str, at: str, text: str, *, author: str | None = None) -> None:
        """Adds a note to the cell ``at`` (such as ``"B2"``), or replaces the
        note of the cell. ``text`` is the text, with ``"\\n"`` for a line break,
        and ``author`` who wrote it.
        """
        op_line.send(
            self._handle,
            lambda: op_line.fields("note", {"sheet": sheet, "at": at, "text": text}, author=author),
        )
