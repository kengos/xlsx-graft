"""What the tests of a write session share: the record of what the sessions
sent to the engine, and the expected value of a result.
"""

from __future__ import annotations

from typing import Any

from xlsx_graft.write_output import WriteOutput


class Spy:
    """What the sessions of a test sent to the engine, and the calls they made."""

    def __init__(self) -> None:
        self.chunks: list[bytes] = []
        self.made: list[str] = []
        self.finished = 0
        self.closed = 0
        self.events: list[str] = []

    def lines(self) -> list[str]:
        """Every line sent, without its line break, across the chunks."""
        return b"".join(self.chunks).decode("utf-8").splitlines()


def written(**attrs: Any) -> WriteOutput:
    """A WriteOutput whose workbook, styles_part and stop are None and whose
    sheets and carried_diagnostics are empty, but for the attributes given.
    """
    empty: dict[str, Any] = {
        "workbook": None,
        "sheets": (),
        "styles_part": None,
        "carried_diagnostics": (),
        "stop": None,
    }
    empty.update(attrs)
    return WriteOutput(**empty)
