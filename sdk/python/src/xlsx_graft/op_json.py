"""Writes one op of a write session as a line of JSON."""

from __future__ import annotations

import json


def line(value: object) -> bytes:
    """``value`` as compact JSON in UTF-8, with no line break.

    The text stays UTF-8 (a Japanese string is not written as ``\\uXXXX``
    escapes), because the engine's limit on a line and the chunks the engine
    is sent count UTF-8 bytes.

    Raises ``TypeError`` for a value JSON cannot write, ``ValueError`` for a
    NaN, an infinity, or a string (a key or a value) holding a lone surrogate,
    and ``RecursionError`` for dicts and lists nested past Python's recursion
    limit.
    """
    text = json.dumps(value, allow_nan=False, ensure_ascii=False, separators=(",", ":"))
    try:
        return text.encode("utf-8")
    except UnicodeEncodeError as error:
        message = (
            f"the op holds a lone surrogate (U+{ord(text[error.start]):04X}), "
            "which UTF-8 cannot encode"
        )
        raise ValueError(message) from None
