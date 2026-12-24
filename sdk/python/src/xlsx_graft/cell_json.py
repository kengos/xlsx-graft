"""Turns the Python value of one cell (a cell of a row, or the value of a cell
op) into a value JSON can write, as the engine takes it.

====================================  ============================================
Python                                JSON value
====================================  ============================================
``None``, ``str``, ``int``,           the value as it is
``float``, ``bool``
``datetime.datetime``                 ``{"datetime": "2026-12-15T09:05:07.250"}``
``datetime.date``                     ``{"date": "2026-12-15"}``
``datetime.time``                     ``{"time": "07:05:03.009"}``
``datetime.timedelta``                ``{"duration": "36:00:00.250"}``
:class:`~xlsx_graft.CellError`        ``{"error": "#N/A"}``
``Mapping``                           a ``dict`` with the keys in camelCase
====================================  ============================================

A subclass of a type of the table is written as that type. A ``datetime`` or a
``time`` is written as its own wall-clock time, its time zone left out, and is
truncated to milliseconds. In a ``Mapping``, the keys of the ``Mapping`` are
written in camelCase, and so are the keys of every mapping that is a value of
the ``Mapping`` or an element of a list inside the ``Mapping``, at any depth;
the keys of a mapping inside a tuple are not written in camelCase. The values
are otherwise left as they are (a ``date`` inside a ``Mapping`` is not
converted).
The content of a value is not checked: the engine checks the content when the
engine receives the op.
"""

from __future__ import annotations

import datetime
from collections.abc import Mapping
from typing import Any

from xlsx_graft.cell_values import CellError
from xlsx_graft.policy import camelized


def call(value: object) -> Any:  # noqa: PLR0911 (one return for each row of the module's table)
    """The value JSON writes for the cell (a cell of a row, or the value of a
    cell op).

    Raises ``TypeError`` for a value of a type the table in the module's
    docstring does not list.
    """
    # A bool is an int, so the check for int also covers bool. A datetime is a
    # date, so datetime is checked before date.
    if value is None or isinstance(value, str | int | float):
        return value
    if isinstance(value, datetime.datetime):
        return {"datetime": f"{_date_text(value)}T{_time_text(value)}"}
    if isinstance(value, datetime.date):
        return {"date": _date_text(value)}
    if isinstance(value, datetime.time):
        return {"time": _time_text(value)}
    if isinstance(value, datetime.timedelta):
        return {"duration": duration_text(value)}
    if isinstance(value, CellError):
        return {"error": value.text}
    if isinstance(value, Mapping):
        return camelized(value)
    message = (
        "a cell is None, a str, an int, a float, a bool, a datetime, a date, a time, "
        f"a timedelta, a CellError or a Mapping, not {type(value).__name__}"
    )
    raise TypeError(message)


def duration_text(value: datetime.timedelta) -> str:
    """``value`` as ``h:mm:ss.sss``, with as many digits of hours as needed,
    truncated toward zero to milliseconds. A negative value that is still
    negative after the truncation starts with ``"-"``.
    """
    microseconds = value // datetime.timedelta(microseconds=1)
    milliseconds = abs(microseconds) // 1000
    sign = "-" if microseconds < 0 and milliseconds > 0 else ""
    hours, rest = divmod(milliseconds, 3_600_000)
    minutes, rest = divmod(rest, 60_000)
    seconds, millis = divmod(rest, 1000)
    return f"{sign}{hours}:{minutes:02d}:{seconds:02d}.{millis:03d}"


def _date_text(value: datetime.date) -> str:
    return f"{value.year:04d}-{value.month:02d}-{value.day:02d}"


def _time_text(value: datetime.time | datetime.datetime) -> str:
    milliseconds = value.microsecond // 1000
    return f"{value.hour:02d}:{value.minute:02d}:{value.second:02d}.{milliseconds:03d}"
