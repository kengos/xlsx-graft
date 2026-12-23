"""Writes the line of an op method of a write session."""

from __future__ import annotations

from collections.abc import Callable, Mapping
from typing import TYPE_CHECKING, Any

from xlsx_graft import op_json, policy

if TYPE_CHECKING:
    from xlsx_graft.write_handle import WriteHandle

# What the TypeError of a value JSON cannot write ends with: the package
# converts a cell (the value of a cell op and the cells of a row), not other
# values inside a mapping.
_HINT = (
    "; a value inside a mapping is not converted: give a date, a time, a datetime or a "
    "timedelta as the value of the cell itself, or as text in Cell.date(...), "
    "Cell.time(...), Cell.datetime(...) or Cell.duration(...)"
)


def send(handle: WriteHandle, make: Callable[[], dict[str, Any]]) -> None:
    """Writes the ``dict`` that ``make`` returns as one line.

    The call takes its number before ``make`` runs, so a call for which
    ``make`` raises is counted too. Sends nothing once the engine has ended
    the session.

    Raises what ``make`` and :func:`xlsx_graft.op_json.line` raise (the
    ``TypeError`` of the latter with a hint about values inside a mapping) and
    :class:`~xlsx_graft.ClosedError` once ``build`` has returned.
    """
    number = handle.next_number()
    op = make()
    try:
        json = op_json.line(op)
    except TypeError as error:
        raise TypeError(f"{error}{_HINT}") from error
    handle.line(json, number)


def fields(name: str, required: Mapping[str, Any], **optional: Any) -> dict[str, Any]:
    """The ``dict`` of the op ``name``: ``"op"``, then ``required`` as it is (a
    ``None`` is written as ``null``), then the ``optional`` keys that are not
    ``None``, their names and the keys of the mappings in their values written
    in camelCase.
    """
    given = {key: value for key, value in optional.items() if value is not None}
    return {"op": name, **required, **policy.camelized(given)}
