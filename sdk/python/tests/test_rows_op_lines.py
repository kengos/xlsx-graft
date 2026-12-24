from __future__ import annotations

from collections.abc import Iterator
from datetime import date
from decimal import Decimal
from typing import Any

import pytest

from xlsx_graft import rows_op_lines

HINT = (
    "; a value inside a mapping is not converted: give a date, a time, a datetime or a "
    "timedelta as the value of the cell itself, or as text in Cell.date(...), "
    "Cell.time(...), Cell.datetime(...) or Cell.duration(...)"
)


def lines_of(
    name: str, rows: object, columns: object = None, limit: int = 65_536
) -> list[tuple[bytes, int]]:
    return list(rows_op_lines.lines(name, "S", rows, columns, limit))


def first_items(rows: object, limit: int) -> list[int]:
    return [first for _, first in lines_of("rows", rows, limit=limit)]


def test_gives_one_line_for_rows_that_fit_with_the_keys_in_order() -> None:
    lines = lines_of(
        "appendRows",
        [["a", 1], {"row": 5, "cells": (None,)}, (2,)],
        columns=({"type": "string", "number_format": "0"},),
    )
    assert lines == [
        (
            b'{"op":"appendRows","sheet":"S","columns":[{"type":"string","numberFormat":"0"}],'
            b'"rows":[{"cells":["a",1]},{"row":5,"cells":[null]},{"cells":[2]}]}',
            0,
        )
    ]


def test_gives_a_row_that_is_neither_cells_nor_a_mapping_unchanged() -> None:
    assert lines_of("rows", [None, 5, "ab", {"cells": None}]) == [
        (b'{"op":"rows","sheet":"S","rows":[null,5,"ab",{"cells":null}]}', 0)
    ]


def test_gives_one_line_without_rows_for_empty_rows() -> None:
    assert lines_of("replaceRows", []) == [(b'{"op":"replaceRows","sheet":"S","rows":[]}', 0)]


@pytest.mark.parametrize(("rows", "sent"), [("ab", b'"ab"'), (None, b"null"), (5, b"5")])
def test_gives_the_value_as_the_rows_for_a_str_and_what_is_not_iterable(
    rows: object, sent: bytes
) -> None:
    assert lines_of("rows", rows, columns="cd") == [
        (b'{"op":"rows","sheet":"S","columns":"cd","rows":' + sent + b"}", 0)
    ]


@pytest.mark.parametrize("rows", [b"ab", bytearray(b"ab")])
def test_raises_type_error_with_the_hint_for_rows_that_are_bytes(rows: object) -> None:
    with pytest.raises(TypeError) as raised:
        lines_of("rows", rows)
    name = type(rows).__name__
    assert str(raised.value) == f"Object of type {name} is not JSON serializable" + HINT


@pytest.mark.parametrize(
    ("rows", "columns", "name"),
    [
        ([{"cells": [1], "height": Decimal(1)}], None, "Decimal"),
        ([[{"value": date(2026, 12, 15)}]], None, "date"),
        ([], [{"type": Decimal(1)}], "Decimal"),
    ],
)
def test_raises_type_error_with_the_hint_for_a_value_json_cannot_write(
    rows: object, columns: object, name: str
) -> None:
    with pytest.raises(TypeError) as raised:
        lines_of("rows", rows, columns=columns)
    assert str(raised.value) == f"Object of type {name} is not JSON serializable" + HINT


def test_closes_a_line_before_the_row_that_would_take_it_past_the_limit() -> None:
    # A line of two rows is 62 bytes, one of three rows is 76.
    assert lines_of("rows", [[1], [2], [3], [4], [5]], limit=75) == [
        (b'{"op":"rows","sheet":"S","rows":[{"cells":[1]},{"cells":[2]}]}', 0),
        (b'{"op":"rows","sheet":"S","rows":[{"cells":[3]},{"cells":[4]}]}', 2),
        (b'{"op":"rows","sheet":"S","rows":[{"cells":[5]}]}', 4),
    ]


def test_keeps_a_line_of_exactly_the_limit_and_splits_at_one_byte_less() -> None:
    assert first_items([[1], [2], [3]], limit=62) == [0, 2]
    assert first_items([[1], [2], [3]], limit=61) == [0, 1, 2]


def test_gives_a_row_larger_than_the_limit_a_line_of_its_own() -> None:
    assert lines_of("rows", [[1], ["x" * 40], [2]], limit=60) == [
        (b'{"op":"rows","sheet":"S","rows":[{"cells":[1]}]}', 0),
        (b'{"op":"rows","sheet":"S","rows":[{"cells":["' + b"x" * 40 + b'"]}]}', 1),
        (b'{"op":"rows","sheet":"S","rows":[{"cells":[2]}]}', 2),
    ]


def test_gives_no_line_without_rows_before_a_first_row_larger_than_the_limit() -> None:
    assert lines_of("rows", [["x" * 40], [1]], limit=60) == [
        (b'{"op":"rows","sheet":"S","rows":[{"cells":["' + b"x" * 40 + b'"]}]}', 0),
        (b'{"op":"rows","sheet":"S","rows":[{"cells":[1]}]}', 1),
    ]


@pytest.mark.parametrize(("columns", "sent"), [([], b"[]"), ("", b'""')])
def test_keeps_the_columns_key_for_columns_that_are_empty(columns: object, sent: bytes) -> None:
    assert lines_of("rows", [], columns=columns) == [
        (b'{"op":"rows","sheet":"S","columns":' + sent + b',"rows":[]}', 0)
    ]


def test_counts_the_limit_in_bytes_not_characters() -> None:
    # A line of one row of "あ" (3 bytes) is 52 bytes, one of two rows 70.
    assert first_items([["あ"], ["あ"]], limit=69) == [0, 1]
    assert first_items([["あ"], ["あ"]], limit=70) == [0]


def test_reads_one_row_past_the_line_yielded_and_no_more() -> None:
    reads: list[int] = []

    def rows() -> Iterator[Any]:
        for number in range(1000):
            reads.append(number)
            yield [number]

    lines = rows_op_lines.lines("rows", "S", rows(), None, 62)
    assert next(lines) == (b'{"op":"rows","sheet":"S","rows":[{"cells":[0]},{"cells":[1]}]}', 0)
    assert reads == [0, 1, 2]


def test_gives_the_lines_before_a_cell_that_cell_json_refuses_then_raises_type_error() -> None:
    lines = rows_op_lines.lines("rows", "S", [[1], [2], [3], [object()]], None, 62)
    assert next(lines) == (b'{"op":"rows","sheet":"S","rows":[{"cells":[1]},{"cells":[2]}]}', 0)
    with pytest.raises(TypeError) as raised:
        next(lines)
    assert str(raised.value) == (
        "a cell is None, a str, an int, a float, a bool, a datetime, a date, a time, "
        "a timedelta, a CellError or a Mapping, not object"
    )
