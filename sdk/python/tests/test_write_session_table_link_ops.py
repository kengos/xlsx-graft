"""The op methods of tables, filters, links and notes: the lines they send, the
workbook the engine saves, and what is refused.
"""

from __future__ import annotations

from collections import UserList
from collections.abc import Callable, Iterator
from io import BytesIO
from types import MappingProxyType
from typing import Any
from zipfile import ZipFile

import pytest

from test_write_session import (
    ADD_SHEET1,
    CREATE,
    CREATED_SAVE,
    DEC_15,
    assert_stopped,
    create,
    shape,
)
from write_spy import Spy
from xlsx_graft import ClosedError, Result, Writer, WriteSession


def on_sheet(writer: Writer, build: Callable[[WriteSession], None]) -> Result[Any]:
    def with_sheet(book: WriteSession) -> None:
        book.add_sheet("Sheet1")
        build(book)

    return create(writer, with_sheet)


def sent_by(spy: Spy) -> list[str]:
    lines = spy.lines()
    assert lines[:2] == [CREATE, ADD_SHEET1]
    assert lines[-1] == CREATED_SAVE
    return lines[2:-1]


def parts_of(workbook: bytes) -> dict[str, str]:
    with ZipFile(BytesIO(workbook)) as archive:
        return {name: archive.read(name).decode() for name in archive.namelist()}


@pytest.mark.parametrize(
    ("method", "parameters"),
    [
        ("auto_filter", ["sheet", "range"]),
        (
            "add_table",
            [
                "sheet",
                "name",
                "at",
                "columns",
                ("*", "last_row", None),
                ("*", "table_style", None),
                ("*", "filter_buttons", None),
            ],
        ),
        (
            "hyperlink",
            [
                "sheet",
                "range",
                ("*", "url", None),
                ("*", "target", None),
                ("*", "defined_name", None),
                ("*", "tooltip", None),
            ],
        ),
        ("note", ["sheet", "at", "text", ("*", "author", None)]),
    ],
)
def test_the_parameters_of_an_op_method(method: str, parameters: list[object]) -> None:
    assert shape(method) == parameters


def test_auto_filter_sends_the_range_and_null_for_none(writer: Writer, spy: Spy) -> None:
    def build(book: WriteSession) -> None:
        book.auto_filter("Sheet1", "A1:B4")
        book.auto_filter("Sheet1", None)

    assert on_sheet(writer, build).success
    assert sent_by(spy) == [
        '{"op":"autoFilter","sheet":"Sheet1","range":"A1:B4"}',
        '{"op":"autoFilter","sheet":"Sheet1","range":null}',
    ]


def test_add_table_leaves_out_the_keywords_that_are_none(writer: Writer, spy: Spy) -> None:
    def build(book: WriteSession) -> None:
        book.add_table("Sheet1", "Sales", "A1", ["Item", "Amount"])
        book.add_table(
            "Sheet1",
            "Other",
            "D1",
            ("a",),
            last_row=None,
            table_style=None,
            filter_buttons=None,
        )

    assert on_sheet(writer, build).success
    assert sent_by(spy) == [
        '{"op":"addTable","sheet":"Sheet1","name":"Sales","at":"A1","columns":["Item","Amount"]}',
        '{"op":"addTable","sheet":"Sheet1","name":"Other","at":"D1","columns":["a"]}',
    ]


def test_add_table_sends_the_keywords_that_are_given(writer: Writer, spy: Spy) -> None:
    def build(book: WriteSession) -> None:
        book.add_table(
            "Sheet1", "T", "A1", ["a"], last_row=4, table_style="none", filter_buttons=False
        )

    assert on_sheet(writer, build).success
    assert sent_by(spy) == [
        '{"op":"addTable","sheet":"Sheet1","name":"T","at":"A1","columns":["a"],"lastRow":4,'
        '"tableStyle":"none","filterButtons":false}'
    ]


def test_add_table_writes_a_sequence_that_is_not_a_list_as_an_array(
    writer: Writer, spy: Spy
) -> None:
    def build(book: WriteSession) -> None:
        book.add_table("Sheet1", "T", "A1", UserList(["a"]))

    assert on_sheet(writer, build).success
    assert sent_by(spy) == [
        '{"op":"addTable","sheet":"Sheet1","name":"T","at":"A1","columns":["a"]}'
    ]


def test_hyperlink_sends_each_destination_and_leaves_out_what_is_none(
    writer: Writer, spy: Spy
) -> None:
    def build(book: WriteSession) -> None:
        book.add_sheet("My Data")
        book.set_defined_name("Total", "'My Data'!$B$2")
        book.hyperlink("Sheet1", "A1", url="https://example.com/", tooltip="t")
        book.hyperlink("Sheet1", "A2:B2", target={"sheet": "My Data", "range": "B2"})
        book.hyperlink("Sheet1", "A3", defined_name="Total")
        book.hyperlink("Sheet1", "A4", target=MappingProxyType({"sheet": "My Data"}))
        book.hyperlink(
            "Sheet1",
            "A5",
            url="https://example.com/",
            target=None,
            defined_name=None,
            tooltip=None,
        )

    assert on_sheet(writer, build).success
    assert sent_by(spy)[2:] == [
        '{"op":"hyperlink","sheet":"Sheet1","range":"A1","url":"https://example.com/",'
        '"tooltip":"t"}',
        '{"op":"hyperlink","sheet":"Sheet1","range":"A2:B2",'
        '"target":{"sheet":"My Data","range":"B2"}}',
        '{"op":"hyperlink","sheet":"Sheet1","range":"A3","definedName":"Total"}',
        '{"op":"hyperlink","sheet":"Sheet1","range":"A4","target":{"sheet":"My Data"}}',
        '{"op":"hyperlink","sheet":"Sheet1","range":"A5","url":"https://example.com/"}',
    ]


def test_note_sends_the_author_only_when_it_is_given(writer: Writer, spy: Spy) -> None:
    def build(book: WriteSession) -> None:
        book.note("Sheet1", "B2", "a\nb", author="Kim")
        book.note("Sheet1", "B3", "c", author=None)
        book.note("Sheet1", "B4", "d")

    assert on_sheet(writer, build).success
    assert sent_by(spy) == [
        '{"op":"note","sheet":"Sheet1","at":"B2","text":"a\\nb","author":"Kim"}',
        '{"op":"note","sheet":"Sheet1","at":"B3","text":"c"}',
        '{"op":"note","sheet":"Sheet1","at":"B4","text":"d"}',
    ]


def test_empty_and_zero_values_and_every_destination_given_are_sent(
    writer: Writer, spy: Spy
) -> None:
    def build(book: WriteSession) -> None:
        book.add_table("S", "T", "A1", ["a"], last_row=0, table_style="", filter_buttons=False)
        book.hyperlink("S", "A1", url="", target={}, defined_name="", tooltip="")
        book.note("S", "A1", "a", author="")

    on_sheet(writer, build)
    assert sent_by(spy) == [
        '{"op":"addTable","sheet":"S","name":"T","at":"A1","columns":["a"],"lastRow":0,'
        '"tableStyle":"","filterButtons":false}',
        '{"op":"hyperlink","sheet":"S","range":"A1","url":"","target":{},"definedName":"",'
        '"tooltip":""}',
        '{"op":"note","sheet":"S","at":"A1","text":"a","author":""}',
    ]


def test_a_none_for_every_value_the_op_needs_is_sent_as_null(writer: Writer, spy: Spy) -> None:
    nothing: Any = None

    def build(book: WriteSession) -> None:
        book.add_table(nothing, nothing, nothing, nothing)
        book.hyperlink(nothing, nothing)
        book.note(nothing, nothing, nothing)

    on_sheet(writer, build)
    assert sent_by(spy) == [
        '{"op":"addTable","sheet":null,"name":null,"at":null,"columns":null}',
        '{"op":"hyperlink","sheet":null,"range":null}',
        '{"op":"note","sheet":null,"at":null,"text":null}',
    ]


def test_a_key_of_a_target_that_is_not_known_is_sent_in_camel_case(
    writer: Writer, spy: Spy
) -> None:
    on_sheet(writer, lambda book: book.hyperlink("Sheet1", "A1", target={"sheet": "S", "a_b": 1}))

    assert sent_by(spy) == [
        '{"op":"hyperlink","sheet":"Sheet1","range":"A1","target":{"sheet":"S","aB":1}}'
    ]


def test_a_call_of_add_table_whose_columns_raise_is_counted(writer: Writer) -> None:
    class Columns(UserList[str]):
        def __iter__(self) -> Iterator[str]:
            raise LookupError

    def build(book: WriteSession) -> None:
        with pytest.raises(LookupError):
            book.add_table("S", "T", "A1", Columns(["a"]))
        book.add_sheet("")

    result = create(writer, build)

    assert result.value is not None
    assert result.value.stop is not None
    assert result.value.stop.call == 1


def test_the_engine_saves_a_table_a_note_a_filter_and_a_link_and_removes_the_filter(
    writer: Writer,
) -> None:
    def build(book: WriteSession) -> None:
        book.add_sheet("S")
        book.add_sheet("My Data")
        book.set_defined_name("Total", "'My Data'!$B$2")
        book.add_table("S", "Sales", "A1", ["Item", "Amount"])
        book.rows("S", [["a", 1]])
        book.hyperlink("S", "D1", url="https://example.com/")
        book.hyperlink("S", "D3:E3", target={"sheet": "My Data", "range": "B2"})
        book.hyperlink("S", "D4", defined_name="Total")
        book.note("S", "D2", "Check this", author="Kim")
        book.add_sheet("F")
        book.rows("F", [["h"], [1]])
        book.auto_filter("F", "A1:A2")

    result = create(writer, build)
    assert result.value is not None
    workbook = result.value.workbook
    assert workbook is not None
    parts = parts_of(workbook)
    assert 'name="Sales"' in parts["xl/tables/table1.xml"]
    assert 'ref="A1:B2"' in parts["xl/tables/table1.xml"]
    assert "Check this" in parts["xl/comments1.xml"]
    assert "Kim" in parts["xl/comments1.xml"]
    links = parts["xl/worksheets/sheet2.xml"]
    assert '<hyperlink ref="D1" r:id=' in links
    assert '<hyperlink ref="D3:E3" location="\'My Data\'!B2"' in links
    assert '<hyperlink ref="D4" location="Total"' in links
    assert "https://example.com/" in parts["xl/worksheets/_rels/sheet2.xml.rels"]
    assert '<autoFilter ref="A1:A2"' in parts["xl/worksheets/sheet4.xml"]

    edited = writer.open_bytes(workbook, lambda book: book.auto_filter("F", None), modified=DEC_15)
    assert edited.success
    assert edited.value is not None
    assert edited.value.workbook is not None
    assert "autoFilter" not in parts_of(edited.value.workbook)["xl/worksheets/sheet4.xml"]


def test_a_hyperlink_with_no_destination_is_required_url(writer: Writer) -> None:
    result = on_sheet(writer, lambda book: book.hyperlink("Sheet1", "A1"))

    assert_stopped(
        result,
        1,
        "the op has no `url`",
        reason="required",
        op="hyperlink",
        hint="url",
        line=3,
    )


@pytest.mark.parametrize(
    ("columns", "style", "reason", "pointer"),
    [
        ([], None, "out_of_range", "/columns"),
        ("Item", None, "wrong_type", "/columns"),
        (["a"], "None", "unknown_value", "/tableStyle"),
    ],
)
def test_a_table_the_engine_does_not_take_stops_the_session(
    writer: Writer, columns: Any, style: str | None, reason: str, pointer: str
) -> None:
    result = on_sheet(
        writer,
        lambda book: book.add_table("Sheet1", "T", "A1", columns, table_style=style),
    )

    assert result.value is not None
    assert result.value.stop is not None
    assert result.value.stop.call == 1
    (diagnostic,) = result.diagnostics
    assert diagnostic.code == "op_invalid"
    assert diagnostic.args["reason"] == reason
    assert diagnostic.location == {"line": 3, "pointer": pointer}


@pytest.mark.parametrize("columns", [b"a", bytearray(b"a")])
def test_columns_that_are_bytes_raise(writer: Writer, columns: Any) -> None:
    def build(book: WriteSession) -> None:
        with pytest.raises(TypeError, match="JSON"):
            book.add_table("Sheet1", "T", "A1", columns)

    on_sheet(writer, build)


def test_a_value_json_cannot_write_and_an_ended_session_raise(writer: Writer) -> None:
    kept: list[WriteSession] = []

    def build(book: WriteSession) -> None:
        kept.append(book)
        with pytest.raises(ValueError, match="JSON"):
            book.note("Sheet1", "A1", float("nan"))  # type: ignore[arg-type]

    on_sheet(writer, build)
    with pytest.raises(ClosedError):
        kept[0].auto_filter("Sheet1", None)
