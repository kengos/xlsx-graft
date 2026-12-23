"""The row methods of a write session: the rows are read one at a time and sent
as the lines of one or more ops.
"""

from __future__ import annotations

import json
from collections.abc import Callable, Iterable, Iterator
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

import pytest

from write_spy import Spy, written
from xlsx_graft import ClosedError, Diagnostic, Result, Writer, WriteSession
from xlsx_graft.write_output import (
    WriteOutputSheet,
    WriteOutputStop,
    WriteOutputStylesPart,
)

MERGED = Path(__file__).resolve().parents[3] / "fixtures" / "merged.xlsx"
DEC_15 = datetime(2026, 12, 15, tzinfo=UTC)

CREATE = '{"op":"create"}'
CREATED_SAVE = '{"op":"save","properties":{"created":"2026-12-15T00:00:00Z"}}'
ADD_SHEET1 = '{"op":"addSheet","name":"Sheet1"}'
ROW_METHODS = ["rows", "append_rows", "replace_rows"]

Build = Callable[[WriteSession], None]


def create(writer: Writer, build: Build) -> Result[Any]:
    return writer.create_bytes(build, created=DEC_15)


def open_merged(writer: Writer, build: Build) -> Result[Any]:
    return writer.open_bytes(MERGED.read_bytes(), build, modified=DEC_15)


def assert_accepted(
    result: Result[Any],
    name: str = "Sheet1",
    *,
    added: bool = True,
    first_row: int | None,
    last_row: int | None,
    rows_op: str | None = None,
    cell_formats: int = 1,
) -> None:
    assert result.value is not None
    workbook = result.value.workbook
    assert workbook is not None
    assert workbook[:2] == b"PK"
    sheet = WriteOutputSheet(
        name=name, added=added, first_row=first_row, last_row=last_row, rows_op=rows_op
    )
    styles = WriteOutputStylesPart(cell_formats=cell_formats, cell_formats_added=0)
    assert result == Result(
        success=True,
        value=written(workbook=workbook, sheets=(sheet,), styles_part=styles),
        diagnostics=(),
        error=None,
    )


def assert_stopped(
    result: Result[Any],
    message: str,
    *,
    args: tuple[str, str, str],
    line: int,
    pointer: str | None,
    item: int | None = None,
    call: int = 1,
) -> None:
    """The engine stopped the session at ``call``; 1 is the call after ``add_sheet``."""
    reason, op, hint = args
    location: dict[str, Any] = {"line": line}
    if pointer is not None:
        location["pointer"] = pointer
    assert result == Result(
        success=False,
        value=written(stop=WriteOutputStop(call=call, item=item)),
        diagnostics=(
            Diagnostic(
                code="op_invalid",
                severity="error",
                message=message,
                args={"reason": reason, "op": op, "hint": hint},
                location=location,
                decided_by=None,
                fix=None,
            ),
        ),
        error=None,
    )


def op_lines(spy: Spy, name: str = "rows") -> list[str]:
    """The lines of the ops named ``name`` that the session sent."""
    return [line for line in spy.lines() if line.startswith(f'{{"op":"{name}"')]


def first_cells_and_sizes(lines: list[str]) -> list[tuple[int, int]]:
    """For each op line: the first cell of its first row, and how many rows it holds."""
    parsed = [json.loads(line)["rows"] for line in lines]
    return [(rows[0]["cells"][0], len(rows)) for rows in parsed]


def counted(rows: Iterable[Any], reads: list[Any]) -> Iterator[Any]:
    for row in rows:
        reads.append(row)
        yield row


class Unreadable:
    """Rows that must not be read."""

    def __iter__(self) -> Iterator[Any]:
        message = "the rows were read"
        raise AssertionError(message)


def test_sends_100_000_rows_in_lines_of_at_most_65_536_bytes_with_the_op_sheet_and_columns_keys(
    writer: Writer, spy: Spy
) -> None:
    def build(book: WriteSession) -> None:
        book.add_sheet("Sheet1")
        book.rows("Sheet1", ([number] for number in range(100_000)), columns=[{"type": "number"}])

    assert_accepted(create(writer, build), first_row=1, last_row=100_000)
    lines = op_lines(spy)
    head = '{"op":"rows","sheet":"Sheet1","columns":[{"type":"number"}],"rows":['
    assert len(lines) == 28
    assert max(len(line.encode()) for line in lines) == 65_536
    assert [line for line in lines if not line.startswith(head)] == []
    cells = [row["cells"] for line in lines for row in json.loads(line)["rows"]]
    assert cells == [[number] for number in range(100_000)]
    assert first_cells_and_sizes(lines)[:3] == [(0, 3916), (3916, 3851), (7767, 3761)]
    assert first_cells_and_sizes(lines)[-1] == (98_816, 1184)


def rows_with_a_row_number() -> list[Any]:
    rows: list[Any] = [[number] for number in range(10_000)]
    rows[8000] = {"row": 8001, "cells": [8000]}
    return rows


@pytest.mark.parametrize("policy", [None, {"max_ops_line_bytes": 1_000_000}])
def test_numbers_rows_across_op_lines_the_same_with_no_policy_and_with_a_larger_limit(
    engine_library: str, spy: Spy, policy: dict[str, Any] | None
) -> None:
    def build(book: WriteSession) -> None:
        book.add_sheet("Sheet1")
        book.rows("Sheet1", rows_with_a_row_number())

    writer = Writer(policy, library=engine_library)
    assert_accepted(create(writer, build), first_row=1, last_row=10_000)
    lines = op_lines(spy)
    assert first_cells_and_sizes(lines) == [(0, 3918), (3918, 3852), (7770, 2230)]
    assert '{"row":8001,"cells":[8000]}' in lines[-1]


@pytest.mark.parametrize(
    ("method", "op", "first_row", "last_row"),
    [("append_rows", "appendRows", 9, 10_008), ("replace_rows", "replaceRows", 1, 10_000)],
)
def test_splits_the_rows_of_a_sheet_the_workbook_had(
    writer: Writer, spy: Spy, method: str, op: str, first_row: int, last_row: int
) -> None:
    def build(book: WriteSession) -> None:
        getattr(book, method)("Sheet1", [[number] for number in range(10_000)])

    assert_accepted(
        open_merged(writer, build),
        added=False,
        first_row=first_row,
        last_row=last_row,
        rows_op=op,
        cell_formats=4,
    )
    assert first_cells_and_sizes(op_lines(spy, op)) == [(0, 3917), (3917, 3852), (7769, 2231)]


def test_sends_one_op_without_rows_for_empty_rows_which_removes_the_rows_of_the_sheet(
    writer: Writer, spy: Spy
) -> None:
    def build(book: WriteSession) -> None:
        book.replace_rows("Sheet1", iter([]))

    assert_accepted(
        open_merged(writer, build),
        added=False,
        first_row=None,
        last_row=None,
        rows_op="replaceRows",
        cell_formats=4,
    )
    assert spy.chunks == [
        b'{"op":"open"}\n',
        b'{"op":"replaceRows","sheet":"Sheet1","rows":[]}\n',
        b'{"op":"save","properties":{"modified":"2026-12-15T00:00:00Z"}}\n',
    ]


def test_sends_a_value_that_is_not_iterable_as_the_value_of_rows(writer: Writer, spy: Spy) -> None:
    def build(book: WriteSession) -> None:
        book.add_sheet("Sheet1")
        book.rows("Sheet1", None)  # type: ignore[arg-type]

    assert_stopped(
        create(writer, build),
        "the op has a value that is not an array",
        args=("wrong_type", "rows", "an array"),
        line=3,
        pointer="/rows",
    )
    assert spy.chunks == [
        f"{CREATE}\n{ADD_SHEET1}\n".encode(),
        b'{"op":"rows","sheet":"Sheet1","rows":null}\n',
    ]


def test_reads_one_row_past_the_op_line_the_engine_stopped_at_and_gives_stop_item_0(
    writer: Writer, spy: Spy
) -> None:
    reads: list[Any] = []

    def build(book: WriteSession) -> None:
        book.add_sheet("Sheet1")
        # Bounded, so that a bug ends the test in place of running for ever.
        rows = ([{"bogus": 1}] if number == 0 else [number] for number in range(1_000_000))
        book.rows("Sheet1", counted(rows, reads))

    assert_stopped(
        create(writer, build),
        "the op has a key it does not take",
        args=("unknown_key", "rows", ""),
        line=3,
        pointer="/rows/0/cells/0",
        item=0,
    )
    assert len(reads) == 3918
    assert [len(json.loads(line)["rows"]) for line in op_lines(spy)] == [3917]


def test_says_which_element_the_engine_stopped_at_counted_over_all_the_op_lines(
    writer: Writer, spy: Spy
) -> None:
    rows: list[Any] = [[number] for number in range(6000)]
    rows[5000] = [{"bogus": 1}]

    def build(book: WriteSession) -> None:
        book.add_sheet("Sheet1")
        book.rows("Sheet1", rows)

    assert_stopped(
        create(writer, build),
        "the op has a key it does not take",
        args=("unknown_key", "rows", ""),
        line=4,
        pointer="/rows/1082/cells/0",
        item=5000,
    )
    assert first_cells_and_sizes(op_lines(spy)) == [(0, 3918), (3918, 2082)]


def test_does_not_read_rows_given_after_a_held_op_the_engine_refuses(writer: Writer) -> None:
    def build(book: WriteSession) -> None:
        book.add_sheet("Sheet1")
        book.raw_op({"op": "addSheet"})
        for method in ROW_METHODS:
            getattr(book, method)("Sheet1", Unreadable())

    assert_stopped(
        create(writer, build),
        "the op has no `name`",
        args=("required", "addSheet", "name"),
        line=3,
        pointer="",
    )


def test_sends_each_op_line_when_complete_and_reads_one_row_past_the_line_stopped_at(
    engine_library: str, spy: Spy
) -> None:
    reads: list[Any] = []

    def build(book: WriteSession) -> None:
        book.add_sheet("Sheet1")
        rows = ([{"bogus": 1}] if number == 150 else [1] for number in range(300))
        book.rows("Sheet1", counted(rows, reads))

    writer = Writer({"max_ops_line_bytes": 1000}, library=engine_library)
    assert_stopped(
        create(writer, build),
        "the op has a key it does not take",
        args=("unknown_key", "rows", ""),
        line=5,
        pointer="/rows/14/cells/0",
        item=150,
    )
    assert [len(json.loads(line)["rows"]) for line in op_lines(spy)] == [68, 68, 67]
    assert len(reads) == 204


def test_sends_a_row_larger_than_the_policys_limit_alone_and_reads_no_more(
    engine_library: str, spy: Spy
) -> None:
    reads: list[Any] = []

    def build(book: WriteSession) -> None:
        book.add_sheet("Sheet1")
        rows = [[1]] * 50 + [["x" * 2000]] + [[2]] * 5
        book.rows("Sheet1", counted(rows, reads))

    writer = Writer({"max_ops_line_bytes": 1000}, library=engine_library)
    assert_stopped(
        create(writer, build),
        "the line is longer than the 1000 bytes an op may take",
        args=("too_large", "", "1000"),
        line=4,
        pointer=None,
    )
    lines = op_lines(spy)
    assert [len(line.encode()) for line in lines] == [739, 2054]
    assert [len(json.loads(line)["rows"]) for line in lines] == [50, 1]
    assert len(reads) == 52


def bad_cell() -> Iterator[Any]:
    yield from ([number] for number in range(3950))
    yield [object()]
    yield from ([number] for number in range(3951, 4000))


def failing_source() -> Iterator[Any]:
    yield from ([number] for number in range(4000))
    message = "the source failed"
    raise RuntimeError(message)


FAILURES = [
    (
        bad_cell,
        TypeError,
        "a cell is None, a str, an int, a float, a bool, a datetime, a date, "
        "a time, a timedelta, a CellError or a Mapping, not object",
    ),
    (failing_source, RuntimeError, "the source failed"),
]


@pytest.mark.parametrize(("rows", "error", "message"), FAILURES)
def test_has_sent_the_complete_op_lines_and_saves_nothing_when_the_error_leaves_build(
    writer: Writer,
    spy: Spy,
    rows: Callable[[], Iterator[Any]],
    error: type[Exception],
    message: str,
) -> None:
    def build(book: WriteSession) -> None:
        book.add_sheet("Sheet1")
        book.rows("Sheet1", rows())

    with pytest.raises(error) as raised:
        create(writer, build)
    assert str(raised.value) == message
    ops = [[json.loads(line)["op"] for line in chunk.splitlines()] for chunk in spy.chunks]
    assert ops == [["create", "addSheet"], ["rows"]]
    assert spy.finished == 0
    given = json.loads(spy.chunks[-1])["rows"]
    assert (len(given), given[-1]) == (3918, {"cells": [3917]})


@pytest.mark.parametrize(("rows", "error", "message"), FAILURES)
def test_saves_the_complete_op_lines_and_no_later_row_when_build_catches_the_error(
    writer: Writer,
    spy: Spy,
    rows: Callable[[], Iterator[Any]],
    error: type[Exception],
    message: str,
) -> None:
    def build(book: WriteSession) -> None:
        book.add_sheet("Sheet1")
        with pytest.raises(error) as raised:
            book.rows("Sheet1", rows())
        assert str(raised.value) == message

    assert_accepted(create(writer, build), first_row=1, last_row=3918)
    assert first_cells_and_sizes(op_lines(spy)) == [(0, 3918)]


@pytest.mark.parametrize("method", ROW_METHODS)
def test_raises_closed_error_without_reading_the_rows_after_build_returned(
    writer: Writer, method: str
) -> None:
    sessions: list[WriteSession] = []

    def build(book: WriteSession) -> None:
        book.add_sheet("Sheet1")
        sessions.append(book)

    assert_accepted(create(writer, build), first_row=None, last_row=None)
    with pytest.raises(ClosedError):
        getattr(sessions[0], method)("Sheet1", Unreadable())


def test_sends_the_ops_after_a_call_with_a_value_json_cannot_write(
    writer: Writer, spy: Spy
) -> None:
    def build(book: WriteSession) -> None:
        with pytest.raises(ValueError, match="JSON compliant"):
            book.rows("Sheet1", [[float("nan")]])
        book.add_sheet("Two")

    assert_accepted(create(writer, build), "Two", first_row=None, last_row=None)
    assert spy.chunks == [
        f"{CREATE}\n".encode(),
        f'{{"op":"addSheet","name":"Two"}}\n{CREATED_SAVE}\n'.encode(),
    ]


def test_counts_a_row_method_call_that_raised_before_it_sent_a_line(
    writer: Writer, spy: Spy
) -> None:
    def build(book: WriteSession) -> None:
        book.add_sheet("Sheet1")
        with pytest.raises(TypeError):
            book.rows("Sheet1", b"ab")  # type: ignore[arg-type]
        book.raw_op({"op": "addSheet"})

    assert_stopped(
        create(writer, build),
        "the op has no `name`",
        args=("required", "addSheet", "name"),
        line=3,
        pointer="",
        call=2,
    )
    assert spy.lines() == [CREATE, ADD_SHEET1, '{"op":"addSheet"}', CREATED_SAVE]
