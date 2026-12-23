"""The op methods of a write session: the line each sends and the Result of the
session.
"""

from __future__ import annotations

import inspect
from collections.abc import Callable
from datetime import UTC, date, datetime, time, timedelta
from decimal import Decimal
from pathlib import Path
from types import MappingProxyType
from typing import Any

import pytest

from write_spy import Spy, written
from xlsx_graft import (
    Cell,
    CellError,
    ClosedError,
    Diagnostic,
    Result,
    Writer,
    WriteSession,
)
from xlsx_graft.write_output import (
    WriteOutputSheet,
    WriteOutputStop,
    WriteOutputStylesPart,
)

MERGED = Path(__file__).resolve().parents[3] / "fixtures" / "merged.xlsx"
DEC_15 = datetime(2026, 12, 15, tzinfo=UTC)

CREATE = '{"op":"create"}'
CREATED_SAVE = '{"op":"save","properties":{"created":"2026-12-15T00:00:00Z"}}'
OPEN = '{"op":"open"}'
OPENED_SAVE = '{"op":"save","properties":{"modified":"2026-12-15T00:00:00Z"}}'
ADD_SHEET1 = '{"op":"addSheet","name":"Sheet1"}'
HINT = (
    "; a value inside a mapping is not converted: give a date, a time, a datetime or a "
    "timedelta as the value of the cell itself, or as text in Cell.date(...), "
    "Cell.time(...), Cell.datetime(...) or Cell.duration(...)"
)

Build = Callable[[WriteSession], None]


def create(writer: Writer, build: Build) -> Result[Any]:
    return writer.create_bytes(build, created=DEC_15)


def open_merged(writer: Writer, build: Build) -> Result[Any]:
    return writer.open_bytes(MERGED.read_bytes(), build, modified=DEC_15)


def added(name: str, first_row: int | None = None, last_row: int | None = None) -> WriteOutputSheet:
    return WriteOutputSheet(
        name=name, added=True, first_row=first_row, last_row=last_row, rows_op=None
    )


def existing(
    first_row: int | None = None, last_row: int | None = None, rows_op: str | None = None
) -> WriteOutputSheet:
    return WriteOutputSheet(
        name="Sheet1", added=False, first_row=first_row, last_row=last_row, rows_op=rows_op
    )


def assert_accepted(
    result: Result[Any],
    sheets: tuple[WriteOutputSheet, ...],
    cell_formats: int = 1,
    cell_formats_added: int = 0,
) -> None:
    assert result.value is not None
    workbook = result.value.workbook
    assert workbook is not None
    assert workbook[:2] == b"PK"
    styles = WriteOutputStylesPart(cell_formats=cell_formats, cell_formats_added=cell_formats_added)
    assert result == Result(
        success=True,
        value=written(workbook=workbook, sheets=sheets, styles_part=styles),
        diagnostics=(),
        error=None,
    )


def assert_stopped(
    result: Result[Any],
    call: int,
    message: str,
    *,
    reason: str,
    op: str,
    hint: str,
    line: int,
    pointer: str = "",
) -> None:
    assert result == Result(
        success=False,
        value=written(stop=WriteOutputStop(call=call, item=None)),
        diagnostics=(
            Diagnostic(
                code="op_invalid",
                severity="error",
                message=message,
                args={"reason": reason, "op": op, "hint": hint},
                location={"line": line, "pointer": pointer},
                decided_by=None,
                fix=None,
            ),
        ),
        error=None,
    )


class TestWorkbookOps:
    def test_add_rename_move_and_activate_sheet(self, writer: Writer, spy: Spy) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.add_sheet("Two", position=1)
            book.rename_sheet("Two", "Second")
            book.move_sheet("Second", 2)
            book.activate_sheet("Sheet1")

        assert_accepted(create(writer, build), (added("Sheet1"), added("Second")))
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            '{"op":"addSheet","name":"Two","position":1}',
            '{"op":"renameSheet","sheet":"Two","name":"Second"}',
            '{"op":"moveSheet","sheet":"Second","position":2}',
            '{"op":"activateSheet","sheet":"Sheet1"}',
            CREATED_SAVE,
        ]

    def test_set_sheet_state_and_delete_sheet(self, writer: Writer, spy: Spy) -> None:
        def build(book: WriteSession) -> None:
            for name in ("Sheet1", "Two", "Three"):
                book.add_sheet(name)
            book.set_sheet_state("Two", "hidden")
            book.delete_sheet("Three")

        assert_accepted(create(writer, build), (added("Sheet1"), added("Two")))
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            '{"op":"addSheet","name":"Two"}',
            '{"op":"addSheet","name":"Three"}',
            '{"op":"setSheetState","sheet":"Two","state":"hidden"}',
            '{"op":"deleteSheet","sheet":"Three"}',
            CREATED_SAVE,
        ]

    def test_set_and_remove_defined_name_send_the_scope_only_when_given(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.set_defined_name("Total", "Sheet1!$A$1")
            book.set_defined_name("Local", "Sheet1!$B$1", scope="Sheet1")
            book.remove_defined_name("Total")
            book.remove_defined_name("Local", scope="Sheet1")

        assert_accepted(create(writer, build), (added("Sheet1"),))
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            '{"op":"setDefinedName","name":"Total","formula":"Sheet1!$A$1"}',
            '{"op":"setDefinedName","name":"Local","formula":"Sheet1!$B$1","scope":"Sheet1"}',
            '{"op":"removeDefinedName","name":"Total"}',
            '{"op":"removeDefinedName","name":"Local","scope":"Sheet1"}',
            CREATED_SAVE,
        ]

    def test_style_sends_the_keys_of_the_groups_in_camel_case(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.style(
                "Head",
                font={"bold": True, "vertical_align": "superscript"},
                fill={"pattern": "solid", "foreground": "#FFFF00"},
                number_format="0.00",
                alignment={"wrap_text": True},
                protection={"locked": False},
            )
            book.style("Edge", border={"bottom": {"style": "thin"}, "diagonal_up": True})
            book.add_sheet("Sheet1")

        assert_accepted(create(writer, build), (added("Sheet1"),))
        assert spy.lines() == [
            CREATE,
            '{"op":"style","name":"Head","font":{"bold":true,"verticalAlign":"superscript"},'
            '"fill":{"pattern":"solid","foreground":"#FFFF00"},"numberFormat":"0.00",'
            '"alignment":{"wrapText":true},"protection":{"locked":false}}',
            '{"op":"style","name":"Edge","border":{"bottom":{"style":"thin"},"diagonalUp":true}}',
            ADD_SHEET1,
            CREATED_SAVE,
        ]


class TestContentOpsOnAnAddedSheet:
    def test_merge_column_width_freeze_panes_and_protect_sheet(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.merge("Sheet1", "D1:E1")
            book.column_width("Sheet1", "A:B", 20)
            book.freeze_panes("Sheet1", rows=1)
            book.freeze_panes("Sheet1", columns=2)
            book.protect_sheet("Sheet1", allow={"format_cells": True})

        assert_accepted(create(writer, build), (added("Sheet1"),))
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            '{"op":"merge","sheet":"Sheet1","range":"D1:E1"}',
            '{"op":"columnWidth","sheet":"Sheet1","columns":"A:B","width":20}',
            '{"op":"freezePanes","sheet":"Sheet1","rows":1}',
            '{"op":"freezePanes","sheet":"Sheet1","columns":2}',
            '{"op":"protectSheet","sheet":"Sheet1","allow":{"formatCells":true}}',
            CREATED_SAVE,
        ]

    def test_protect_sheet_sends_the_password_the_salt_and_the_spin_count(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.protect_sheet(
                "Sheet1", password="pw", salt="AAAAAAAAAAAAAAAAAAAAAA==", spin_count=1000
            )

        assert_accepted(create(writer, build), (added("Sheet1"),))
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            '{"op":"protectSheet","sheet":"Sheet1","password":"pw",'
            '"salt":"AAAAAAAAAAAAAAAAAAAAAA==","spinCount":1000}',
            CREATED_SAVE,
        ]

    def test_leaves_out_every_keyword_that_is_none(self, writer: Writer, spy: Spy) -> None:
        def build(book: WriteSession) -> None:
            book.style(
                "Plain",
                font=None,
                fill=None,
                border=None,
                number_format=None,
                alignment=None,
                protection=None,
            )
            book.add_sheet("Sheet1", position=None)
            book.set_defined_name("Total", "Sheet1!$A$1", scope=None)
            book.remove_defined_name("Total", scope=None)
            book.rows("Sheet1", [[1]], columns=None)
            book.cell("Sheet1", "A2", 1, style=None, replace_format=None)
            book.merge("Sheet1", "D1:E1", clear_values=None)
            book.freeze_panes("Sheet1", rows=None, columns=None)
            book.protect_sheet("Sheet1", password=None, salt=None, spin_count=None, allow=None)

        assert_accepted(create(writer, build), (added("Sheet1", 1, 2),))
        assert spy.lines() == [
            CREATE,
            '{"op":"style","name":"Plain"}',
            ADD_SHEET1,
            '{"op":"setDefinedName","name":"Total","formula":"Sheet1!$A$1"}',
            '{"op":"removeDefinedName","name":"Total"}',
            '{"op":"rows","sheet":"Sheet1","rows":[{"cells":[1]}]}',
            '{"op":"cell","sheet":"Sheet1","at":"A2","value":1}',
            '{"op":"merge","sheet":"Sheet1","range":"D1:E1"}',
            '{"op":"freezePanes","sheet":"Sheet1"}',
            '{"op":"protectSheet","sheet":"Sheet1"}',
            CREATED_SAVE,
        ]


class TestContentOpsOnAnOpenedSheet:
    def test_unmerge_row_height_unprotect_and_a_width_and_a_height_of_none(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.unmerge("Sheet1", "A1:C1")
            book.column_width("Sheet1", "B", None)
            book.row_height("Sheet1", 2, 30)
            book.row_height("Sheet1", 3, None)
            book.unprotect_sheet("Sheet1")

        assert_accepted(open_merged(writer, build), (existing(),), 4)
        assert spy.lines() == [
            OPEN,
            '{"op":"unmerge","sheet":"Sheet1","range":"A1:C1"}',
            '{"op":"columnWidth","sheet":"Sheet1","columns":"B","width":null}',
            '{"op":"rowHeight","sheet":"Sheet1","row":2,"height":30}',
            '{"op":"rowHeight","sheet":"Sheet1","row":3,"height":null}',
            '{"op":"unprotectSheet","sheet":"Sheet1"}',
            OPENED_SAVE,
        ]

    def test_cell_of_none_replace_format_and_merge_with_clear_values(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.style("Head", font={"bold": True})
            book.cell("Sheet1", "AA1", None)
            book.cell("Sheet1", "AB1", style="Head", replace_format=True)
            book.merge("Sheet1", "AA2:AB3", clear_values=True)

        assert_accepted(open_merged(writer, build), (existing(),), 5, 1)
        assert spy.lines() == [
            OPEN,
            '{"op":"style","name":"Head","font":{"bold":true}}',
            '{"op":"cell","sheet":"Sheet1","at":"AA1","value":null}',
            '{"op":"cell","sheet":"Sheet1","at":"AB1","style":"Head","replaceFormat":true}',
            '{"op":"merge","sheet":"Sheet1","range":"AA2:AB3","clearValues":true}',
            OPENED_SAVE,
        ]

    def test_append_rows(self, writer: Writer, spy: Spy) -> None:
        def build(book: WriteSession) -> None:
            book.append_rows("Sheet1", [["x", 1]], columns=[{"type": "string"}])

        sheets = (existing(9, 9, "appendRows"),)
        assert_accepted(open_merged(writer, build), sheets, 4)
        assert spy.lines() == [
            OPEN,
            '{"op":"appendRows","sheet":"Sheet1","columns":[{"type":"string"}],'
            '"rows":[{"cells":["x",1]}]}',
            OPENED_SAVE,
        ]

    def test_replace_rows(self, writer: Writer, spy: Spy) -> None:
        def build(book: WriteSession) -> None:
            book.replace_rows("Sheet1", [["a"]])

        sheets = (existing(1, 1, "replaceRows"),)
        assert_accepted(open_merged(writer, build), sheets, 4)
        assert spy.lines() == [
            OPEN,
            '{"op":"replaceRows","sheet":"Sheet1","rows":[{"cells":["a"]}]}',
            OPENED_SAVE,
        ]


class TestCell:
    def test_sends_a_value_a_style_a_formula_and_a_mapping(self, writer: Writer, spy: Spy) -> None:
        def build(book: WriteSession) -> None:
            book.style("Head", font={"bold": True})
            book.add_sheet("Sheet1")
            book.cell("Sheet1", "A1", "x")
            book.cell("Sheet1", "B1", 2, style="Head")
            book.cell("Sheet1", "C1", style="Head")
            book.cell("Sheet1", "D1", Cell.formula("SUM(A1:C1)", result=2))
            book.cell("Sheet1", "E1", {"string": "007", "style": "Head"})
            book.cell("Sheet1", "F1", date(2026, 12, 15))

        assert_accepted(create(writer, build), (added("Sheet1", 1, 1),), 2, 1)
        assert spy.lines() == [
            CREATE,
            '{"op":"style","name":"Head","font":{"bold":true}}',
            ADD_SHEET1,
            '{"op":"cell","sheet":"Sheet1","at":"A1","value":"x"}',
            '{"op":"cell","sheet":"Sheet1","at":"B1","value":2,"style":"Head"}',
            '{"op":"cell","sheet":"Sheet1","at":"C1","style":"Head"}',
            '{"op":"cell","sheet":"Sheet1","at":"D1","formula":"SUM(A1:C1)","result":2}',
            '{"op":"cell","sheet":"Sheet1","at":"E1","string":"007","style":"Head"}',
            '{"op":"cell","sheet":"Sheet1","at":"F1","date":"2026-12-15"}',
            CREATED_SAVE,
        ]

    def test_sends_no_value_when_value_and_style_are_left_out(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.cell("Sheet1", "A1")

        assert_stopped(
            create(writer, build),
            1,
            "the op has no `value`",
            reason="required",
            op="cell",
            hint="value",
            line=3,
        )
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            '{"op":"cell","sheet":"Sheet1","at":"A1"}',
            CREATED_SAVE,
        ]

    @pytest.mark.parametrize("key", ["op", "sheet", "at"])
    def test_raises_value_error_for_a_mapping_with_a_key_the_cell_op_sets(
        self, writer: Writer, spy: Spy, key: str
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            with pytest.raises(ValueError, match="cell") as raised:
                book.cell("Sheet1", "A1", {"number": 1, key: "x"})
            assert str(raised.value) == f"the cell has the key '{key}', which the cell op sets"

        assert_accepted(create(writer, build), (added("Sheet1"),))
        assert spy.lines() == [CREATE, ADD_SHEET1, CREATED_SAVE]

    def test_raises_type_error_for_a_style_in_the_mapping_and_in_the_keyword(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            with pytest.raises(TypeError) as raised:
                book.cell("Sheet1", "A1", {"string": "a", "style": "X"}, style="Y")
            assert str(raised.value) == (
                "the cell has a style and style= is given too; give one of them"
            )

        assert_accepted(create(writer, build), (added("Sheet1"),))
        assert spy.lines() == [CREATE, ADD_SHEET1, CREATED_SAVE]

    def test_raises_type_error_with_a_hint_for_a_date_inside_a_mapping(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            with pytest.raises(TypeError) as raised:
                book.cell("Sheet1", "A1", {"value": date(2026, 12, 15)})
            assert str(raised.value) == "Object of type date is not JSON serializable" + HINT

        assert_accepted(create(writer, build), (added("Sheet1"),))
        assert spy.lines() == [CREATE, ADD_SHEET1, CREATED_SAVE]

    def test_does_not_wrap_the_value_error_of_a_nan(self, writer: Writer, spy: Spy) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            with pytest.raises(ValueError, match="JSON compliant") as raised:
                book.cell("Sheet1", "A1", float("nan"))
            # The end of json's message differs by version: 3.11 does not name
            # the value, a later version ends it with ": nan".
            assert str(raised.value).startswith("Out of range float values are not JSON compliant")
            assert "Cell.date" not in str(raised.value)

        assert_accepted(create(writer, build), (added("Sheet1"),))
        assert spy.lines() == [CREATE, ADD_SHEET1, CREATED_SAVE]


def test_wraps_the_type_error_of_a_method_other_than_cell(writer: Writer, spy: Spy) -> None:
    def build(book: WriteSession) -> None:
        book.add_sheet("Sheet1")
        with pytest.raises(TypeError) as raised:
            book.style("Head", font={"size": Decimal(1)})
        assert str(raised.value) == "Object of type Decimal is not JSON serializable" + HINT

    assert_accepted(create(writer, build), (added("Sheet1"),))
    assert spy.lines() == [CREATE, ADD_SHEET1, CREATED_SAVE]


class TestRows:
    def test_sends_list_tuple_and_mapping_rows_with_the_columns(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.rows(
                "Sheet1",
                [
                    ["a", 1],
                    {"row": 5, "height": 30, "cells": (date(2026, 12, 15), None)},
                    (datetime(2026, 12, 15, 9, 5, 7),),
                    [time(7, 5, 3), timedelta(hours=36), CellError("#N/A")],
                    {"cells": [Cell.string("007")]},
                ],
                columns=({"type": "string"}, {"type": "number"}),
            )

        assert_accepted(create(writer, build), (added("Sheet1", 1, 8),))
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            '{"op":"rows","sheet":"Sheet1","columns":[{"type":"string"},{"type":"number"}],'
            '"rows":[{"cells":["a",1]},'
            '{"row":5,"height":30,"cells":[{"date":"2026-12-15"},null]},'
            '{"cells":[{"datetime":"2026-12-15T09:05:07.000"}]},'
            '{"cells":[{"time":"07:05:03.000"},{"duration":"36:00:00.000"},{"error":"#N/A"}]},'
            '{"cells":[{"string":"007"}]}]}',
            CREATED_SAVE,
        ]

    def test_sends_the_keys_of_the_columns_and_of_a_mapping_row_in_camel_case(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.rows(
                "Sheet1",
                [{"row_height": 3, "cells": [1]}],
                columns=({"type": "string", "number_format": "0"},),
            )

        assert_stopped(
            create(writer, build),
            1,
            "the op has a key it does not take",
            reason="unknown_key",
            op="rows",
            hint="",
            line=3,
            pointer="/columns/0/numberFormat",
        )
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            '{"op":"rows","sheet":"Sheet1","columns":[{"type":"string","numberFormat":"0"}],'
            '"rows":[{"rowHeight":3,"cells":[1]}]}',
            CREATED_SAVE,
        ]

    def test_reads_a_generator_and_sends_empty_rows(self, writer: Writer, spy: Spy) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.add_sheet("Two")
            book.rows("Sheet1", ([number] for number in (1, 2)))
            book.rows("Two", [])

        sheets = (added("Sheet1", 1, 2), added("Two"))
        assert_accepted(create(writer, build), sheets)
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            '{"op":"addSheet","name":"Two"}',
            '{"op":"rows","sheet":"Sheet1","rows":[{"cells":[1]},{"cells":[2]}]}',
            '{"op":"rows","sheet":"Two","rows":[]}',
            CREATED_SAVE,
        ]

    @pytest.mark.parametrize(("rows", "sent"), [("abc", '"abc"'), (None, "null"), (5, "5")])
    def test_sends_rows_that_are_not_rows_unchanged(
        self, writer: Writer, spy: Spy, rows: Any, sent: str
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.rows("Sheet1", rows)

        assert_stopped(
            create(writer, build),
            1,
            "the op has a value that is not an array",
            reason="wrong_type",
            op="rows",
            hint="an array",
            line=3,
            pointer="/rows",
        )
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            f'{{"op":"rows","sheet":"Sheet1","rows":{sent}}}',
            CREATED_SAVE,
        ]

    @pytest.mark.parametrize("rows", [b"ab", bytearray(b"ab")])
    def test_raises_type_error_with_the_hint_for_rows_that_are_bytes(
        self, writer: Writer, spy: Spy, rows: Any
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            with pytest.raises(TypeError) as raised:
                book.rows("Sheet1", rows)
            name = type(rows).__name__
            assert str(raised.value) == f"Object of type {name} is not JSON serializable" + HINT

        assert_accepted(create(writer, build), (added("Sheet1"),))
        assert spy.lines() == [CREATE, ADD_SHEET1, CREATED_SAVE]

    @pytest.mark.parametrize(("row", "sent"), [("abc", '"abc"'), (None, "null")])
    def test_sends_a_row_that_is_neither_cells_nor_a_mapping_unchanged(
        self, writer: Writer, spy: Spy, row: Any, sent: str
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.rows("Sheet1", [row])

        assert_stopped(
            create(writer, build),
            1,
            "the op is not a JSON object",
            reason="not_object",
            op="rows",
            hint="",
            line=3,
            pointer="/rows/0",
        )
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            f'{{"op":"rows","sheet":"Sheet1","rows":[{sent}]}}',
            CREATED_SAVE,
        ]

    def test_sends_the_cells_of_a_mapping_row_that_are_not_cells_unchanged(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.rows("Sheet1", [{"cells": None}])

        assert_stopped(
            create(writer, build),
            1,
            "the op has a value that is not an array",
            reason="wrong_type",
            op="rows",
            hint="an array",
            line=3,
            pointer="/rows/0/cells",
        )
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            '{"op":"rows","sheet":"Sheet1","rows":[{"cells":null}]}',
            CREATED_SAVE,
        ]

    def test_sends_a_mapping_row_that_has_no_cells(self, writer: Writer, spy: Spy) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.rows("Sheet1", [MappingProxyType({"row": 2, "height": 30})])

        assert_stopped(
            create(writer, build),
            1,
            "the op has no `cells`",
            reason="required",
            op="rows",
            hint="cells",
            line=3,
            pointer="/rows/0",
        )
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            '{"op":"rows","sheet":"Sheet1","rows":[{"row":2,"height":30}]}',
            CREATED_SAVE,
        ]

    def test_sends_the_keys_of_a_mapping_row_that_has_no_cells_in_camel_case(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.rows("Sheet1", [{"row_height": 3}])

        assert_stopped(
            create(writer, build),
            1,
            "the op has a key it does not take",
            reason="unknown_key",
            op="rows",
            hint="",
            line=3,
            pointer="/rows/0/rowHeight",
        )
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            '{"op":"rows","sheet":"Sheet1","rows":[{"rowHeight":3}]}',
            CREATED_SAVE,
        ]

    def test_sends_columns_that_are_a_str_unchanged(self, writer: Writer, spy: Spy) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.rows("Sheet1", [[1]], columns="ab")  # type: ignore[arg-type]

        assert_stopped(
            create(writer, build),
            1,
            "the op has a value that is not an array",
            reason="wrong_type",
            op="rows",
            hint="an array",
            line=3,
            pointer="/columns",
        )
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            '{"op":"rows","sheet":"Sheet1","columns":"ab","rows":[{"cells":[1]}]}',
            CREATED_SAVE,
        ]

    def test_sends_an_op_line_longer_than_the_64_kib_chunk_the_handle_sends_at_once(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.rows("Sheet1", [["x" * 100]] * 1000)

        assert_accepted(create(writer, build), (added("Sheet1", 1, 1000),))
        row = '{"cells":["' + "x" * 100 + '"]}'
        assert spy.lines() == [
            CREATE,
            ADD_SHEET1,
            '{"op":"rows","sheet":"Sheet1","rows":[' + ",".join([row] * 1000) + "]}",
            CREATED_SAVE,
        ]


class TestAfterTheSessionEnded:
    def test_sends_nothing_for_an_op_method_after_the_engine_ended_the_session(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.raw_op({"op": "addSheet"})
            assert book.stopped
            book.add_sheet("Two")
            book.cell("Sheet1", "A1", 1)
            book.rows("Sheet1", [[1]])

        assert_stopped(
            create(writer, build),
            1,
            "the op has no `name`",
            reason="required",
            op="addSheet",
            hint="name",
            line=3,
        )
        assert spy.lines() == [CREATE, ADD_SHEET1, '{"op":"addSheet"}']

    def test_counts_the_calls_of_op_methods_and_raw_op_in_one_number(self, writer: Writer) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            book.rename_sheet("Sheet1", "Two")
            book.raw_op({"op": "addSheet"})

        assert_stopped(
            create(writer, build),
            2,
            "the op has no `name`",
            reason="required",
            op="addSheet",
            hint="name",
            line=4,
        )

    def test_counts_a_call_of_an_op_method_that_raised(self, writer: Writer, spy: Spy) -> None:
        def build(book: WriteSession) -> None:
            book.add_sheet("Sheet1")
            with pytest.raises(TypeError):
                book.cell("Sheet1", "A1", object())
            book.raw_op({"op": "addSheet"})

        assert_stopped(
            create(writer, build),
            2,
            "the op has no `name`",
            reason="required",
            op="addSheet",
            hint="name",
            line=3,
        )
        assert spy.lines() == [CREATE, ADD_SHEET1, '{"op":"addSheet"}', CREATED_SAVE]

    def test_raises_closed_error_for_an_op_method_after_build_returned(
        self, writer: Writer, spy: Spy
    ) -> None:
        sessions: list[WriteSession] = []
        writer.create_bytes(sessions.append)
        with pytest.raises(ClosedError):
            sessions[0].add_sheet("Sheet1")
        assert spy.lines() == [CREATE, '{"op":"save"}']


def shape(method: str) -> list[object]:
    """The parameters of a method after ``self``: a name alone for a required
    positional one, ``(name, "has a default")`` for a positional one with a default,
    ``("*", name, default)`` for a keyword-only one.
    """
    parameters = list(inspect.signature(getattr(WriteSession, method)).parameters.values())[1:]
    shapes: list[object] = []
    for parameter in parameters:
        default = parameter.default
        if parameter.kind is inspect.Parameter.KEYWORD_ONLY:
            shapes.append(("*", parameter.name, default))
        elif default is inspect.Parameter.empty:
            assert parameter.kind is inspect.Parameter.POSITIONAL_OR_KEYWORD
            shapes.append(parameter.name)
        else:
            assert parameter.kind is inspect.Parameter.POSITIONAL_OR_KEYWORD
            shapes.append((parameter.name, "has a default"))
    return shapes


@pytest.mark.parametrize(
    ("method", "parameters"),
    [
        ("add_sheet", ["name", ("*", "position", None)]),
        ("rename_sheet", ["sheet", "name"]),
        ("delete_sheet", ["sheet"]),
        ("move_sheet", ["sheet", "position"]),
        ("set_sheet_state", ["sheet", "state"]),
        ("activate_sheet", ["sheet"]),
        ("set_defined_name", ["name", "formula", ("*", "scope", None)]),
        ("remove_defined_name", ["name", ("*", "scope", None)]),
        (
            "style",
            [
                "name",
                ("*", "font", None),
                ("*", "fill", None),
                ("*", "border", None),
                ("*", "number_format", None),
                ("*", "alignment", None),
                ("*", "protection", None),
            ],
        ),
        ("rows", ["sheet", "rows", ("*", "columns", None)]),
        ("append_rows", ["sheet", "rows", ("*", "columns", None)]),
        ("replace_rows", ["sheet", "rows", ("*", "columns", None)]),
        (
            "cell",
            [
                "sheet",
                "at",
                ("value", "has a default"),
                ("*", "style", None),
                ("*", "replace_format", None),
            ],
        ),
        ("merge", ["sheet", "range", ("*", "clear_values", None)]),
        ("unmerge", ["sheet", "range"]),
        ("column_width", ["sheet", "columns", "width"]),
        ("row_height", ["sheet", "row", "height"]),
        ("freeze_panes", ["sheet", ("*", "rows", None), ("*", "columns", None)]),
        (
            "protect_sheet",
            [
                "sheet",
                ("*", "password", None),
                ("*", "salt", None),
                ("*", "spin_count", None),
                ("*", "allow", None),
            ],
        ),
        ("unprotect_sheet", ["sheet"]),
    ],
)
def test_the_parameters_of_an_op_method(method: str, parameters: list[object]) -> None:
    assert shape(method) == parameters


def test_the_signature_of_cell_shows_the_value_that_is_left_out() -> None:
    assert str(inspect.signature(WriteSession.cell)) == (
        "(self, sheet: 'str', at: 'str', value: 'object' = <omitted>, *, "
        "style: 'str | None' = None, replace_format: 'bool | None' = None) -> 'None'"
    )
