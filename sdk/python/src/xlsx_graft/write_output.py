"""What a write session returns as the value of its :class:`~xlsx_graft.Result`:
:class:`WriteOutput` and the three classes it holds. Each attribute is a key of
the engine's write result (``cellFormats`` is ``cell_formats``), read into
Python types, except ``stop``, which the package adds.
"""

from __future__ import annotations

from dataclasses import dataclass

from xlsx_graft.diagnostic import Diagnostic


@dataclass(frozen=True)
class WriteOutputSheet:
    """One sheet of the workbook a write session wrote, in the order of the
    workbook, hidden sheets included. It is an entry of
    :attr:`WriteOutput.sheets`, made from one object of the engine's
    ``sheets``.

    ``first_row`` and ``last_row`` are the first and last row with a cell or a
    height that the session wrote to the sheet, not the extent of the sheet.
    For a sheet the session added they are the rows of the ``rows`` and
    ``cell`` ops; for a sheet the workbook had, the rows of ``appendRows`` and
    ``replaceRows`` ops. After ``appendRows`` the rows above ``first_row`` are
    still in the sheet, and after ``appendRows`` or ``replaceRows``,
    ``last_row`` is also the last row of the sheet. Both are ``None`` when the
    session wrote no row to the sheet.

    ``rows_op`` is ``"appendRows"`` or ``"replaceRows"`` when one of those ops
    named a sheet the workbook had (also when it wrote no row), and ``None``
    for every other sheet. ``None`` does not mean the sheet is unchanged.
    """

    name: str
    added: bool
    first_row: int | None
    last_row: int | None
    rows_op: str | None


@dataclass(frozen=True)
class WriteOutputStylesPart:
    """The count of the cell formats (the ``xf`` elements of ``cellXfs``) in
    the styles part (``xl/styles.xml``) of the workbook a write session wrote,
    as :attr:`WriteOutput.styles_part`. The numbers are those of the part, not
    of the ``style`` ops: a style no op used adds nothing, and two styles that
    are the same cell format add one.

    ``cell_formats`` is how many cell formats the part has (0 for a workbook
    with no styles part). ``cell_formats_added`` is ``cell_formats`` less the
    number the workbook had before the session (for a created workbook, the
    built-in blank one).
    """

    cell_formats: int
    cell_formats_added: int


@dataclass(frozen=True)
class WriteOutputStop:
    """Where the engine stopped a write session: :attr:`WriteOutput.stop`.

    The package adds it to the value of the result, not to the diagnostics,
    because the ``location["line"]`` of a diagnostic is the line of the NDJSON
    the package sent, not a call of ``build``.

    ``call`` is which call of the ``build`` function's op methods wrote the op
    the session stopped at, counted from 0 (``raw_op`` included, and a call
    that raised too). ``item`` is which element of the rows given to a row
    method the engine stopped the session at, counted from 0, over all the op
    lines the method sent: when the ``location["pointer"]`` of the diagnostic
    is ``/rows/N`` or a pointer under it, the number of the element the op line
    starts at plus N. It is ``None`` for any other pointer, when the diagnostic
    has no pointer, and for a call that is not a row method.
    """

    call: int
    item: int | None


@dataclass(frozen=True, repr=False)
class WriteOutput:
    """The value of the :class:`~xlsx_graft.Result` of a write session. Its
    attributes are those of the engine's write result, read into Python
    types, and ``stop``, which the package adds.

    It is the value of a failed result too. The value of the result is ``None``
    only when the package got no result JSON from the engine that it could
    read: a status other than ``XLSX_GRAFT_OK``, JSON it cannot read, or a
    session whose handle could not be made (``build`` is then not called).

    When the result is not ok, the engine returns no workbook, no sheets and no
    styles part: ``workbook`` is ``None``, ``sheets`` is empty and
    ``styles_part`` is ``None``.

    ``workbook`` is the bytes of the workbook a session in memory wrote, when
    its result is ok; ``None`` for a session that wrote a file and for a result
    that is not ok. ``sheets`` are the sheets of the workbook written, as
    :class:`WriteOutputSheet`. ``styles_part`` is ``None`` when the result is
    not ok, and when the styles part of the workbook written cannot be read to
    count its cell formats. ``carried_diagnostics`` are the findings of the
    workbook written that the input workbook had too; empty when the workbook
    written was not verified.

    ``stop`` is set only when the engine stopped the session at the send of an
    op a call of ``build`` wrote. It is ``None`` when the session stopped at
    the ``create``, ``open`` or ``save`` line, at a fault the engine finds when
    the session ends after the last chunk is sent (not at a send; the
    ``location["line"]`` of its diagnostic is the line of the op, which may be
    in any chunk), when the engine stopped the session for a fault whose
    diagnostic has no ``location["line"]`` (a part of the input workbook that
    cannot be read, or an ``io`` error), and when it did not stop.

    Two outputs are equal when all their attributes are. Its ``repr`` shows
    ``workbook`` as its length in bytes only.
    """

    workbook: bytes | None
    sheets: tuple[WriteOutputSheet, ...]
    styles_part: WriteOutputStylesPart | None
    carried_diagnostics: tuple[Diagnostic, ...]
    stop: WriteOutputStop | None

    def __repr__(self) -> str:
        shown = "None" if self.workbook is None else f"<{len(self.workbook)} bytes>"
        return (
            f"WriteOutput(workbook={shown}, sheets={self.sheets!r}, "
            f"styles_part={self.styles_part!r}, "
            f"carried_diagnostics={self.carried_diagnostics!r}, stop={self.stop!r})"
        )
