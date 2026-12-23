"""The functions of :class:`Cell`, which build a tagged cell."""

from __future__ import annotations

import builtins
from datetime import timedelta
from typing import Any

from xlsx_graft import cell_json


class Cell:
    """Functions that build a tagged cell, for a row or a cell op that needs
    more than a plain value: a text that looks like a number, a formula, a
    style on a value.

    Each function returns a new ``dict`` for each call, with the keys in this
    order: the tag, then ``result`` and ``array`` (only for :meth:`formula`),
    then ``style``. A keyword that is ``None`` leaves its key out; the returned
    ``dict`` has the tag's key even when the value of the tag is ``None``. No
    function checks or converts its value, except that :meth:`duration` writes
    a ``timedelta`` as text. The engine checks the value when the engine
    receives the op.

    :meth:`date`, :meth:`time`, :meth:`datetime`, :meth:`duration` and
    :meth:`error` take the text in the engine's form (``"2026-12-15"``,
    ``"13:45:30.250"``, ``"2026-12-15T13:45:30.250"``, ``"36:00:00.000"``,
    ``"#N/A"``). A ``date``, ``time`` or ``datetime`` given to one of those
    functions is not converted, and the op method the ``dict`` is given to
    raises ``TypeError`` for the ``dict``, because JSON cannot write a ``date``,
    ``time`` or ``datetime`` object.

    Example::

        Cell.string("007")  # {"string": "007"}
        Cell.number(3, style="Head")  # {"number": 3, "style": "Head"}
        Cell.formula("SUM(B2:B9)", result=6, style="Head")
        # {"formula": "SUM(B2:B9)", "result": 6, "style": "Head"}
        Cell.value(None)  # {"value": None}, an empty cell

    Three ways to write a date with the style ``"Day"``::

        # The cell op converts a date given to it, with the style as a keyword:
        book.cell("Data", "A2", date(2026, 12, 15), style="Day")
        # A row takes the date as text in a Cell.date:
        day = date(2026, 12, 15)
        book.rows("Data", [[Cell.date(day.isoformat(), style="Day")]])
        # A column of a rows op has the type and the style, and the rows of
        # the op hold a date or the text in the engine's form:
        book.rows("Data", [[date(2026, 12, 15)]], columns=[{"type": "date", "style": "Day"}])
    """

    @staticmethod
    def string(value: str, *, style: str | None = None) -> dict[str, Any]:
        """``{"string": value}``, a string cell, with ``style`` when given."""
        return _tagged("string", value, style)

    @staticmethod
    def number(value: float, *, style: str | None = None) -> dict[str, Any]:
        """``{"number": value}``, with ``style`` when given."""
        return _tagged("number", value, style)

    @staticmethod
    def bool(value: builtins.bool, *, style: str | None = None) -> dict[str, Any]:
        """``{"bool": value}``, with ``style`` when given."""
        return _tagged("bool", value, style)

    @staticmethod
    def date(value: str, *, style: str | None = None) -> dict[str, Any]:
        """``{"date": value}``, with ``style`` when given.

        ``value`` is text such as ``"2026-12-15"``. A ``date`` is not converted:
        give the ``date`` to the op method itself, or give ``isoformat()`` of
        the ``date`` to this function.
        """
        return _tagged("date", value, style)

    @staticmethod
    def time(value: str, *, style: str | None = None) -> dict[str, Any]:
        """``{"time": value}``, with ``style`` when given.

        ``value`` is text such as ``"13:45:30.250"``. A ``time`` is not converted.
        """
        return _tagged("time", value, style)

    @staticmethod
    def datetime(value: str, *, style: str | None = None) -> dict[str, Any]:
        """``{"datetime": value}``, with ``style`` when given.

        ``value`` is text such as ``"2026-12-15T13:45:30.250"``. A ``datetime``
        is not converted.
        """
        return _tagged("datetime", value, style)

    @staticmethod
    def duration(value: str | timedelta, *, style: str | None = None) -> dict[str, Any]:
        """``{"duration": value}``, the elapsed time, with ``style`` when given.

        ``value`` is text such as ``"36:00:00.000"``, or a ``timedelta``, which
        is written as text in the form ``"h:mm:ss.sss"``, truncated toward zero
        to milliseconds. A number of seconds is not converted.
        """
        if isinstance(value, timedelta):
            return _tagged("duration", cell_json.duration_text(value), style)
        return _tagged("duration", value, style)

    @staticmethod
    def error(value: str, *, style: str | None = None) -> dict[str, Any]:
        """``{"error": value}``, with ``style`` when given.

        ``value`` is the text of the error value, such as ``"#N/A"``. A
        :class:`~xlsx_graft.CellError` is not converted.
        """
        return _tagged("error", value, style)

    @staticmethod
    def value(value: Any, *, style: str | None = None) -> dict[str, Any]:
        """``{"value": value}``, with ``style`` when given; ``None`` is an empty
        cell.

        ``value`` is not converted: a ``date``, ``time``, ``datetime``,
        ``timedelta`` or :class:`~xlsx_graft.CellError` stays as it is, and the
        op method raises ``TypeError`` because JSON cannot write it. To write a
        ``date``, ``time``, ``datetime``, ``timedelta`` or
        :class:`~xlsx_graft.CellError`, give the value to the op method itself
        (``book.cell("Data", "A2", day, style="Day")``) or use the function of
        the value's tag (``Cell.date(day.isoformat())``, ``Cell.datetime``,
        ``Cell.time``, ``Cell.duration``, ``Cell.error``).
        """
        return _tagged("value", value, style)

    @staticmethod
    def formula(
        text: str, *, result: Any = None, array: str | None = None, style: str | None = None
    ) -> dict[str, Any]:
        """``{"formula": text}``, with ``result``, ``array`` and ``style`` when
        given.

        ``text`` is the formula without the leading ``"="``, ``result`` the
        cached result of the formula and ``array`` the range an array formula
        fills, such as ``"A1:A3"``.
        """
        cell: dict[str, Any] = {"formula": text}
        if result is not None:
            cell["result"] = result
        if array is not None:
            cell["array"] = array
        if style is not None:
            cell["style"] = style
        return cell


def _tagged(tag: str, value: object, style: str | None) -> dict[str, Any]:
    cell: dict[str, Any] = {tag: value}
    if style is not None:
        cell["style"] = style
    return cell
