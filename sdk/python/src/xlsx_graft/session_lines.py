"""The lines of a write session that the keywords of the writer make: the
``create`` or ``open`` line that starts it and the ``save`` line that ends it.
Each is one line of JSON with no line break.
"""

from __future__ import annotations

from datetime import UTC, datetime
from typing import Any

from xlsx_graft import op_json
from xlsx_graft.policy import camelized


def create_line(default: object, rules: dict[str, Any]) -> bytes:
    """The ``create`` line. ``default`` is the op's ``default`` (keys in
    snake_case or camelCase, written in camelCase; not checked to be a dict)
    and ``rules`` the rules by the engine's names, from
    :func:`xlsx_graft.policy.rules`. ``default`` is left out when it is
    ``None`` (an empty ``dict`` is written), and ``rules`` when it is empty.

    Raises what :func:`xlsx_graft.op_json.line` raises.
    """
    line: dict[str, Any] = {"op": "create"}
    if default is not None:
        line["default"] = camelized(default)
    if rules:
        line["rules"] = rules
    return op_json.line(line)


def open_line(rules: dict[str, Any]) -> bytes:
    """The ``open`` line, with ``rules`` as for :func:`create_line`."""
    line: dict[str, Any] = {"op": "open"}
    if rules:
        line["rules"] = rules
    return op_json.line(line)


def save_line(*, created: object = None, modified: object = None) -> bytes:
    """The ``save`` line, with no ``properties`` when neither date is given.

    A date is an aware ``datetime``, written in UTC to the second
    (``2026-12-15T00:00:00Z``), or a ``str``, written as it is. Raises
    ``ValueError`` for a naive ``datetime``, whose time zone is unknown, or an
    aware one whose year in UTC is outside 1 to 9999, and
    ``TypeError`` for any other type, a ``date`` included.
    """
    dates = {"created": _date(created, "created"), "modified": _date(modified, "modified")}
    properties = {name: value for name, value in dates.items() if value is not None}
    line: dict[str, Any] = {"op": "save"}
    if properties:
        line["properties"] = properties
    return op_json.line(line)


# A datetime is checked before the other types because it is a date too,
# which this package does not take.
def _date(value: object, name: str) -> str | None:
    if value is None:
        return None
    if isinstance(value, datetime):
        if value.utcoffset() is None:
            message = (
                f"{name}: is a naive datetime, which has no time zone; "
                "give an aware one, such as datetime.now(timezone.utc) "
                "or datetime.now().astimezone()"
            )
            raise ValueError(message)
        try:
            utc = value.astimezone(UTC)
        except OverflowError:
            message = f"{name}: is in a year outside 1 to 9999 in UTC"
            raise ValueError(message) from None
        return (
            f"{utc.year:04d}-{utc.month:02d}-{utc.day:02d}"
            f"T{utc.hour:02d}:{utc.minute:02d}:{utc.second:02d}Z"
        )
    if isinstance(value, str):
        return value
    message = f"{name}: is a datetime or a str, not {type(value).__name__}"
    raise TypeError(message)
