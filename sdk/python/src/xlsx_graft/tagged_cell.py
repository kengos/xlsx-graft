"""The tagged cell a cell op takes: always a ``dict``, so that the cell op can
merge the ``dict`` into the keys of the cell op's JSON (``op``, ``sheet``,
``at``). A value that :func:`xlsx_graft.cell_json.call` writes as something
other than a ``dict`` is wrapped as ``{"value": value}``; the argument
``style``, when it is not ``None``, is added under the key ``"style"``.
"""

from __future__ import annotations

from typing import Any

from xlsx_graft import cell_json


def call(value: object, style: str | None) -> dict[str, Any]:
    """The tagged cell of ``value``, with the declared style named ``style``
    when ``style`` is not ``None``.

    Raises ``TypeError`` when the argument ``style`` is not ``None`` and
    ``value`` is a ``Mapping`` that has the key ``"style"``, even when the value
    of the key is ``None``. Also raises the ``TypeError`` that
    :func:`xlsx_graft.cell_json.call` raises for a value of a type the table of
    ``cell_json`` does not list.
    """
    cell = cell_json.call(value)
    tagged = cell if isinstance(cell, dict) else {"value": cell}
    if style is None:
        return tagged
    if "style" in tagged:
        message = "the cell has a style and style= is given too; give one of them"
        raise TypeError(message)
    return {**tagged, "style": style}
