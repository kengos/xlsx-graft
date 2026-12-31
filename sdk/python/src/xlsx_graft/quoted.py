"""How a message quotes text this package did not write: on one line, without
control characters, and no longer than :data:`LIMIT`.
"""

from __future__ import annotations

import unicodedata
from itertools import groupby

# How much of a text a message quotes, in code points.
LIMIT = 200


def of(text: str) -> str:
    """``text`` with each run of hidden characters as one space, then its start
    and ``...`` when that is longer than the limit.
    """
    line = "".join(" " if hidden else "".join(run) for hidden, run in groupby(text, _hidden))
    return f"{line[:LIMIT]}..." if len(line) > LIMIT else line


# The general category C (control, format, private-use, unassigned and
# surrogate) and the line and paragraph separators. Which characters are
# unassigned is by the Unicode version of the running Python.
def _hidden(character: str) -> bool:
    category = unicodedata.category(character)
    return category.startswith("C") or category in ("Zl", "Zp")
