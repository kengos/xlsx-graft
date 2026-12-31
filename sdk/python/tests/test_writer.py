from __future__ import annotations

import inspect
import os
from datetime import UTC, date, datetime, timedelta, timezone
from decimal import Decimal
from io import BytesIO
from pathlib import Path
from types import MappingProxyType
from typing import TYPE_CHECKING, Any
from unittest.mock import create_autospec
from zipfile import ZipFile

import pytest

import xlsx_graft
from write_spy import Spy, written
from xlsx_graft import (
    ClosedError,
    Diagnostic,
    Error,
    PolicyInvalidError,
    Result,
    SessionInterruptedError,
    Writer,
    WriteSession,
    XlsxReader,
)
from xlsx_graft.write_call import WriteCall
from xlsx_graft.write_handle import WriteHandle
from xlsx_graft.write_output import (
    WriteOutput,
    WriteOutputSheet,
    WriteOutputStop,
    WriteOutputStylesPart,
)

if TYPE_CHECKING:
    from collections.abc import Callable, Iterator

TABLE = Path(__file__).resolve().parents[3] / "fixtures" / "table.xlsx"
DEC_15 = datetime(2026, 12, 15, tzinfo=UTC)


@pytest.fixture
def output(tmp_path: Path) -> Path:
    return tmp_path / "out.xlsx"


def nothing(book: WriteSession) -> None:
    pass


def add_sheet_and_row(book: WriteSession) -> None:
    book.raw_op({"op": "addSheet", "name": "Sheet1"})
    book.raw_op({"op": "rows", "sheet": "Sheet1", "rows": [{"cells": ["a", 1]}]})


def core_properties(workbook: bytes) -> str:
    with ZipFile(BytesIO(workbook)) as archive:
        return archive.read("docProps/core.xml").decode()


def rows_of(workbook: Path | bytes, sheet: str) -> list[tuple[Any, ...]]:
    if isinstance(workbook, Path):
        book = XlsxReader.open(workbook)
    else:
        book = XlsxReader.open_bytes(workbook)
    with book:
        return [row.values for row in book.sheet(sheet).rows()]


class TestCreate:
    def test_sends_the_create_the_ops_and_the_save_in_one_chunk_and_writes_the_file(
        self, writer: Writer, spy: Spy, output: Path
    ) -> None:
        result = writer.create(output, add_sheet_and_row, created=DEC_15)
        assert result == Result(
            success=True,
            value=written(
                sheets=(
                    WriteOutputSheet(
                        name="Sheet1", added=True, first_row=1, last_row=1, rows_op=None
                    ),
                ),
                styles_part=WriteOutputStylesPart(cell_formats=1, cell_formats_added=0),
            ),
            diagnostics=(),
            error=None,
        )
        assert spy.chunks == [
            b'{"op":"create"}\n'
            b'{"op":"addSheet","name":"Sheet1"}\n'
            b'{"op":"rows","sheet":"Sheet1","rows":[{"cells":["a",1]}]}\n'
            b'{"op":"save","properties":{"created":"2026-12-15T00:00:00Z"}}\n'
        ]
        assert rows_of(output, "Sheet1") == [("a", 1.0)]

    def test_takes_the_output_as_a_str_a_path_like_or_bytes(
        self, writer: Writer, tmp_path: Path
    ) -> None:
        first, second, third = (tmp_path / name for name in ("a.xlsx", "b.xlsx", "c.xlsx"))
        cases: list[tuple[Any, Path]] = [
            (str(first), first),
            (second, second),
            (os.fsencode(third), third),
        ]
        for given, path in cases:
            assert writer.create(given, add_sheet_and_row).success
            assert rows_of(path, "Sheet1") == [("a", 1.0)]

    def test_stops_sending_once_the_engine_ended_the_session_and_stopped_says_so(
        self, writer: Writer, spy: Spy, output: Path
    ) -> None:
        stopped: list[bool] = []

        def build(book: WriteSession) -> None:
            stopped.append(book.stopped)
            book.raw_op({"op": "addSheet"})
            stopped.append(book.stopped)
            add_sheet_and_row(book)
            stopped.append(book.stopped)

        result = writer.create(output, build)
        assert stopped == [False, True, True]
        assert spy.chunks == [b'{"op":"create"}\n', b'{"op":"addSheet"}\n']
        assert result == Result(
            success=False,
            value=written(stop=WriteOutputStop(call=0, item=None)),
            diagnostics=(
                Diagnostic(
                    code="op_invalid",
                    severity="error",
                    message="the op has no `name`",
                    args={"hint": "name", "op": "addSheet", "reason": "required"},
                    location={"line": 2, "pointer": ""},
                    decided_by=None,
                    fix=None,
                ),
            ),
            error=None,
        )
        assert not output.exists()

    def test_names_the_call_whose_op_the_engine_stopped_at_counting_every_call(
        self, writer: Writer
    ) -> None:
        def build(book: WriteSession) -> None:
            book.raw_op({"op": "addSheet", "name": "Sheet1"})
            book.raw_op({"op": "addSheet"})
            book.raw_op({"op": "addSheet", "name": "Sheet2"})

        assert writer.create_bytes(build) == Result(
            success=False,
            value=written(stop=WriteOutputStop(call=1, item=None)),
            diagnostics=(
                Diagnostic(
                    code="op_invalid",
                    severity="error",
                    message="the op has no `name`",
                    args={"hint": "name", "op": "addSheet", "reason": "required"},
                    location={"line": 3, "pointer": ""},
                    decided_by=None,
                    fix=None,
                ),
            ),
            error=None,
        )

    def test_has_no_stop_for_a_fault_the_engine_finds_when_the_session_ends(
        self, writer: Writer
    ) -> None:
        def build(book: WriteSession) -> None:
            book.raw_op({"op": "addSheet", "name": "Sheet1"})
            book.raw_op({"op": "merge", "sheet": "Sheet1", "range": "A1:B2"})
            book.raw_op({"op": "merge", "sheet": "Sheet1", "range": "B2:C3"})

        assert writer.create_bytes(build) == Result(
            success=False,
            value=written(),
            diagnostics=(
                Diagnostic(
                    code="op_refused",
                    severity="error",
                    message="the range overlaps the range `A1:B2`, which is merged before it",
                    args={"reason": "merge_overlap", "op": "merge", "hint": "A1:B2"},
                    location={"line": 4, "pointer": "/range"},
                    decided_by=None,
                    fix=None,
                ),
            ),
            error=None,
        )

    def test_has_no_stop_when_the_engine_stopped_at_the_save_line(self, writer: Writer) -> None:
        result = writer.create_bytes(add_sheet_and_row, created="not a date")
        assert result == Result(
            success=False,
            value=written(),
            diagnostics=(
                Diagnostic(
                    code="op_invalid",
                    severity="error",
                    message="the op has a date that is not written as YYYY-MM-DDThh:mm:ssZ",
                    args={"reason": "not_date", "op": "save", "hint": "YYYY-MM-DDThh:mm:ssZ"},
                    location={"line": 4, "pointer": "/properties/created"},
                    decided_by=None,
                    fix=None,
                ),
            ),
            error=None,
        )

    def test_puts_the_rules_and_the_default_in_the_create_line(
        self, writer: Writer, spy: Spy
    ) -> None:
        writer.create_bytes(
            nothing,
            targets=["excel >= 2016"],
            default={"row_height": 20, "font": {"name": "游ゴシック"}},
        )
        assert spy.lines()[0] == (
            '{"op":"create","default":{"rowHeight":20,"font":{"name":"游ゴシック"}},'
            '"rules":{"targets":["excel >= 2016"]}}'
        )

    def test_puts_every_rule_in_the_create_line_by_the_engines_names(
        self, writer: Writer, spy: Spy
    ) -> None:
        writer.create_bytes(
            nothing,
            targets=("excel >= 2016",),
            best_effort=["excel 2019"],
            allow_functions=["SEQUENCE"],
            allow_parts=["macro"],
            fail_on="warn",
        )
        assert spy.lines()[0] == (
            '{"op":"create","rules":{"targets":["excel >= 2016"],"bestEffort":["excel 2019"],'
            '"functions":{"allow":["SEQUENCE"]},"parts":{"allow":["macro"]},"failOn":"warn"}}'
        )


class TestCreateBytes:
    def test_returns_the_workbook_as_bytes_in_the_value(self, writer: Writer, spy: Spy) -> None:
        result = writer.create_bytes(add_sheet_and_row, created=DEC_15)
        assert result.value is not None
        workbook = result.value.workbook
        assert workbook is not None
        assert workbook[:2] == b"PK"
        assert result == Result(
            success=True,
            value=written(
                workbook=workbook,
                sheets=(
                    WriteOutputSheet(
                        name="Sheet1", added=True, first_row=1, last_row=1, rows_op=None
                    ),
                ),
                styles_part=WriteOutputStylesPart(cell_formats=1, cell_formats_added=0),
            ),
            diagnostics=(),
            error=None,
        )
        assert rows_of(workbook, "Sheet1") == [("a", 1.0)]
        assert spy.made == ["bytes"]


class TestOpen:
    def test_edits_a_workbook_from_a_path_into_a_file(
        self, writer: Writer, spy: Spy, output: Path
    ) -> None:
        result = writer.open(TABLE, output, nothing, modified=DEC_15)
        assert result == Result(
            success=True,
            value=written(
                sheets=(
                    WriteOutputSheet(
                        name="Data", added=False, first_row=None, last_row=None, rows_op=None
                    ),
                ),
                styles_part=WriteOutputStylesPart(cell_formats=1, cell_formats_added=0),
            ),
            diagnostics=(),
            error=None,
        )
        assert spy.chunks == [
            b'{"op":"open"}\n{"op":"save","properties":{"modified":"2026-12-15T00:00:00Z"}}\n'
        ]
        assert output.read_bytes()[:2] == b"PK"

    def test_edits_a_workbook_from_bytes_into_bytes(self, writer: Writer, spy: Spy) -> None:
        result = writer.open_bytes(bytearray(TABLE.read_bytes()), nothing)
        assert result.value is not None
        workbook = result.value.workbook
        assert workbook is not None
        assert workbook[:2] == b"PK"
        assert result == Result(
            success=True,
            value=written(
                workbook=workbook,
                sheets=(
                    WriteOutputSheet(
                        name="Data", added=False, first_row=None, last_row=None, rows_op=None
                    ),
                ),
                styles_part=WriteOutputStylesPart(cell_formats=1, cell_formats_added=0),
            ),
            diagnostics=(),
            error=None,
        )
        assert spy.chunks == [b'{"op":"open"}\n{"op":"save"}\n']

    def test_puts_the_rules_in_the_open_line(self, writer: Writer, spy: Spy) -> None:
        writer.open_bytes(TABLE.read_bytes(), nothing, fail_on="warn", allow_parts=["macro"])
        assert spy.lines()[0] == (
            '{"op":"open","rules":{"parts":{"allow":["macro"]},"failOn":"warn"}}'
        )

    def test_raises_type_error_for_created_which_an_opened_workbook_keeps(
        self, writer: Writer, output: Path
    ) -> None:
        with pytest.raises(TypeError, match="created"):
            writer.open(TABLE, output, nothing, created=DEC_15)  # type: ignore[call-arg]

    def test_calls_build_and_fails_with_an_io_error_for_an_input_that_cannot_be_read(
        self, writer: Writer, output: Path
    ) -> None:
        called: list[bool] = []

        def build(_book: WriteSession) -> None:
            called.append(True)

        result = writer.open("/nowhere/in.xlsx", output, build)
        assert called == [True]
        assert result == Result(
            success=False,
            value=written(),
            diagnostics=(),
            error=Diagnostic(
                code="io",
                severity="error",
                message=(
                    "/nowhere/in.xlsx could not be opened: No such file or directory (os error 2)"
                ),
            ),
        )
        assert not output.exists()

    def test_raises_value_error_for_an_input_or_an_output_that_is_not_utf8(
        self, writer: Writer, spy: Spy, output: Path
    ) -> None:
        with pytest.raises(ValueError, match="input"):
            writer.open(b"\xff.xlsx", output, nothing)
        with pytest.raises(ValueError, match="output"):
            writer.open(TABLE, b"\xff.xlsx", nothing)
        with pytest.raises(ValueError, match="output"):
            writer.create(b"\xff.xlsx", nothing)
        assert spy.made == []


class TestHowBuildEnds:
    def test_saves_when_build_returns_also_from_the_middle_of_it(
        self, writer: Writer, spy: Spy, output: Path
    ) -> None:
        def build(book: WriteSession) -> None:
            book.raw_op({"op": "addSheet", "name": "Sheet1"})
            if not book.stopped:
                return
            book.raw_op({"op": "addSheet", "name": "Never"})

        assert writer.create(output, build).success
        assert spy.lines() == [
            '{"op":"create"}',
            '{"op":"addSheet","name":"Sheet1"}',
            '{"op":"save"}',
        ]
        assert spy.finished == 1
        assert output.read_bytes()[:2] == b"PK"

    def test_saves_when_build_returns_a_value_that_is_not_pending_work(
        self, writer: Writer, spy: Spy, output: Path
    ) -> None:
        def build(book: WriteSession) -> Any:
            book.raw_op({"op": "addSheet", "name": "Sheet1"})
            return 1

        assert writer.create(output, build).success
        assert spy.finished == 1
        assert output.exists()

    @pytest.mark.parametrize("raised", [ValueError("boom"), KeyboardInterrupt()])
    def test_raises_what_build_raised_and_saves_nothing(
        self, writer: Writer, spy: Spy, output: Path, raised: BaseException
    ) -> None:
        def build(book: WriteSession) -> None:
            book.raw_op({"op": "addSheet", "name": "Sheet1"})
            raise raised

        with pytest.raises(type(raised)) as caught:
            writer.create(output, build)
        assert caught.value is raised
        assert spy.finished == 0
        assert not output.exists()

    def test_raises_type_error_and_closes_the_coroutine_of_an_async_build(
        self, writer: Writer, spy: Spy, output: Path
    ) -> None:
        coroutines: list[Any] = []

        async def run(book: WriteSession) -> None:
            pass

        def build(book: WriteSession) -> Any:
            coroutines.append(run(book))
            return coroutines[0]

        with pytest.raises(TypeError, match="coroutine"):
            writer.create(output, build)
        assert inspect.getcoroutinestate(coroutines[0]) == "CORO_CLOSED"
        assert spy.finished == 0
        assert not output.exists()

    def test_raises_type_error_for_a_build_that_returns_pending_work(
        self, writer: Writer, spy: Spy, output: Path
    ) -> None:
        class Awaitable:
            def __await__(self) -> Iterator[None]:
                yield

        generators: list[Any] = []

        def numbers() -> Iterator[int]:
            yield 1

        def generator(_book: WriteSession) -> Any:
            generators.append(numbers())
            return generators[0]

        async def async_generator(_book: WriteSession) -> Any:
            yield 1

        def awaitable(_book: WriteSession) -> Any:
            return Awaitable()

        builds: list[tuple[Any, str]] = [
            (generator, "generator"),
            (async_generator, "async generator"),
            (awaitable, "awaitable"),
        ]
        for build, kind in builds:
            with pytest.raises(TypeError, match=kind):
                writer.create(output, build)
        assert inspect.getgeneratorstate(generators[0]) == "GEN_CLOSED"
        assert spy.finished == 0
        assert not output.exists()

    @pytest.mark.parametrize("build", [None, "x", 1])
    def test_raises_type_error_for_a_build_that_is_not_callable_and_makes_no_handle(
        self, writer: Writer, spy: Spy, output: Path, build: Any
    ) -> None:
        with pytest.raises(TypeError, match="build"):
            writer.create(output, build)
        with pytest.raises(TypeError, match="build"):
            writer.create_bytes(build)
        with pytest.raises(TypeError, match="build"):
            writer.open(TABLE, output, build)
        with pytest.raises(TypeError, match="build"):
            writer.open_bytes(b"", build)
        assert spy.made == []

    def test_raises_closed_error_for_a_session_used_after_build_returned(
        self, writer: Writer
    ) -> None:
        sessions: list[WriteSession] = []
        writer.create_bytes(sessions.append)
        with pytest.raises(ClosedError):
            sessions[0].raw_op({"op": "addSheet", "name": "Sheet1"})
        with pytest.raises(ClosedError):
            _ = sessions[0].stopped


class TestInterruptedSend:
    """A KeyboardInterrupt comes out of the call that sends lines to the engine
    after the engine took them. Here the second send of a session raises one at
    that point.
    """

    interrupt = KeyboardInterrupt()

    @pytest.fixture(autouse=True)
    def interrupted(self, spy: Spy, monkeypatch: pytest.MonkeyPatch) -> None:
        send = WriteCall.send

        def interrupted_send(call: WriteCall, handle: Any, chunk: bytes) -> int:
            status = send(call, handle, chunk)
            if len(spy.chunks) == 2:
                raise self.interrupt
            return status

        monkeypatch.setattr(WriteCall, "send", interrupted_send)

    def create(self, writer: Writer, output: Path, late: Callable[[WriteSession], None]) -> None:
        """Interrupts the send of an addSheet op, catches the interrupt, then calls ``late``."""

        def build(book: WriteSession) -> None:
            assert not book.stopped
            book.add_sheet("S")
            with pytest.raises(KeyboardInterrupt):
                _ = book.stopped
            late(book)

        writer.create(output, build)

    def test_raises_session_interrupted_error_when_build_caught_the_interrupt_and_returned(
        self, writer: Writer, spy: Spy, output: Path
    ) -> None:
        with pytest.raises(
            SessionInterruptedError, match="nothing is saved; run the whole write again"
        ) as caught:
            self.create(writer, output, nothing)
        assert caught.value.__cause__ is self.interrupt
        assert spy.chunks == [b'{"op":"create"}\n', b'{"op":"addSheet","name":"S"}\n']
        assert spy.events == ["close"]
        assert not output.exists()

    def test_raises_for_each_op_after_the_interrupt_reads_no_rows_and_sends_nothing(
        self, writer: Writer, spy: Spy, output: Path
    ) -> None:
        read: list[int] = []

        def rows() -> Iterator[list[object]]:
            read.append(1)
            yield ["a"]

        def late(book: WriteSession) -> None:
            with pytest.raises(SessionInterruptedError):
                book.add_sheet("T")
            with pytest.raises(SessionInterruptedError):
                book.rows("S", rows())
            with pytest.raises(SessionInterruptedError):
                book.raw_op({"op": "addSheet"})
            assert [book.stopped, book.stopped] == [True, True]

        with pytest.raises(SessionInterruptedError):
            self.create(writer, output, late)
        assert read == []
        assert len(spy.chunks) == 2

    def test_a_row_method_raises_when_the_op_of_another_thread_was_interrupted_after_it_sent_a_line(
        self,
    ) -> None:
        handle = create_autospec(WriteHandle, instance=True, line_bytes=1000, stopped=True)
        handle.ended.side_effect = [False, SessionInterruptedError]
        with pytest.raises(SessionInterruptedError):
            WriteSession(handle).rows("S", [["a"]])
        handle.line.assert_called_once()

    def test_raises_the_interrupt_itself_when_build_does_not_catch_it(
        self, writer: Writer, spy: Spy, output: Path
    ) -> None:
        def build(book: WriteSession) -> None:
            assert not book.stopped
            book.add_sheet("S")
            _ = book.stopped

        with pytest.raises(KeyboardInterrupt) as caught:
            writer.create(output, build)
        assert caught.value is self.interrupt
        assert spy.events == ["close"]


class TestHandleIsClosed:
    def test_closes_the_handle_once_after_the_finish_when_build_returns(
        self, writer: Writer, spy: Spy
    ) -> None:
        assert writer.create_bytes(add_sheet_and_row).success
        assert spy.closed == 1
        assert spy.events == ["finish", "close"]

    def test_closes_the_handle_once_without_a_finish_when_build_raises(
        self, writer: Writer, spy: Spy
    ) -> None:
        def build(_book: WriteSession) -> None:
            raise ValueError("boom")

        with pytest.raises(ValueError, match="boom"):
            writer.create_bytes(build)
        assert (spy.closed, spy.finished, spy.events) == (1, 0, ["close"])

    def test_closes_the_handle_once_without_a_finish_when_build_returns_a_coroutine(
        self, writer: Writer, spy: Spy
    ) -> None:
        async def run() -> None:
            pass

        def build(_book: WriteSession) -> Any:
            return run()

        with pytest.raises(TypeError, match="coroutine"):
            writer.create_bytes(build)
        assert (spy.closed, spy.finished, spy.events) == (1, 0, ["close"])


class TestArguments:
    def test_takes_build_by_position_only(self, writer: Writer, output: Path) -> None:
        with pytest.raises(TypeError, match="build"):
            writer.create(output, build=nothing)  # type: ignore[call-arg]

    def test_copies_the_data_of_open_bytes_when_it_is_called(self, writer: Writer) -> None:
        data = bytearray(TABLE.read_bytes())

        def build(_book: WriteSession) -> None:
            data[:4] = b"XXXX"

        result = writer.open_bytes(data, build)
        assert result.value is not None
        workbook = result.value.workbook
        assert workbook is not None
        assert workbook[:2] == b"PK"
        assert result == Result(
            success=True,
            value=written(
                workbook=workbook,
                sheets=(
                    WriteOutputSheet(
                        name="Data", added=False, first_row=None, last_row=None, rows_op=None
                    ),
                ),
                styles_part=WriteOutputStylesPart(cell_formats=1, cell_formats_added=0),
            ),
            diagnostics=(),
            error=None,
        )


class TestDates:
    @pytest.mark.parametrize(
        ("value", "sent"),
        [
            (DEC_15, "2026-12-15T00:00:00Z"),
            (
                datetime(2026, 12, 15, 9, 30, 15, 987654, tzinfo=timezone(timedelta(hours=9))),
                "2026-12-15T00:30:15Z",
            ),
            ("2026-12-15T09:00:00+09:00", "2026-12-15T09:00:00+09:00"),
        ],
    )
    def test_sends_an_aware_datetime_in_utc_to_the_second_and_a_str_as_it_is(
        self, writer: Writer, spy: Spy, value: datetime | str, sent: str
    ) -> None:
        writer.create_bytes(nothing, created=value, modified=value)
        assert spy.lines()[-1] == (
            f'{{"op":"save","properties":{{"created":"{sent}","modified":"{sent}"}}}}'
        )

    def test_sends_no_properties_when_neither_date_is_given(self, writer: Writer, spy: Spy) -> None:
        writer.create_bytes(nothing)
        assert spy.lines()[-1] == '{"op":"save"}'

    def test_sends_the_date_that_is_given_alone(self, writer: Writer, spy: Spy) -> None:
        writer.create_bytes(nothing, modified="2026-12-16T00:00:00Z")
        assert spy.lines()[-1] == ('{"op":"save","properties":{"modified":"2026-12-16T00:00:00Z"}}')

    def test_raises_value_error_for_a_naive_datetime_before_it_makes_a_handle(
        self, writer: Writer, spy: Spy, output: Path
    ) -> None:
        naive = datetime(2026, 12, 15)
        with pytest.raises(ValueError, match=r"created.*naive"):
            writer.create(output, nothing, created=naive)
        with pytest.raises(ValueError, match=r"modified.*naive"):
            writer.open(TABLE, output, nothing, modified=naive)
        assert spy.made == []

    def test_has_the_engine_write_the_first_and_the_last_moment_of_the_years_1_to_9999(
        self, writer: Writer
    ) -> None:
        first = datetime(1, 1, 1, tzinfo=UTC)
        last = datetime(9999, 12, 31, 23, 59, 59, 999999, tzinfo=UTC)

        made = writer.create_bytes(add_sheet_and_row, created=first, modified=last)
        assert made.success
        assert made.value is not None
        assert made.value.workbook is not None
        edited = writer.open_bytes(made.value.workbook, nothing, modified=first)
        assert edited.success
        assert edited.value is not None
        assert edited.value.workbook is not None

        created = core_properties(made.value.workbook)
        assert ">0001-01-01T00:00:00Z</dcterms:created>" in created
        assert ">9999-12-31T23:59:59Z</dcterms:modified>" in created
        assert ">0001-01-01T00:00:00Z</dcterms:modified>" in core_properties(edited.value.workbook)

    def test_raises_value_error_for_a_year_outside_1_to_9999_in_utc_before_it_makes_a_handle(
        self, writer: Writer, spy: Spy, output: Path
    ) -> None:
        early = datetime(1, 1, 1, tzinfo=timezone(timedelta(hours=9)))
        late = datetime(9999, 12, 31, 20, tzinfo=timezone(timedelta(hours=-9)))
        message = "%s: is in a year outside 1 to 9999 in UTC"
        with pytest.raises(ValueError, match=message % "created"):
            writer.create(output, nothing, created=early)
        with pytest.raises(ValueError, match=message % "modified"):
            writer.create_bytes(nothing, modified=late)
        with pytest.raises(ValueError, match=message % "modified"):
            writer.open(TABLE, output, nothing, modified=early)
        with pytest.raises(ValueError, match=message % "modified"):
            writer.open_bytes(b"", nothing, modified=late)
        assert spy.made == []
        assert not output.exists()

    @pytest.mark.parametrize("value", [date(2026, 12, 15), 20261215, 1.5])
    def test_raises_type_error_for_a_date_that_is_neither_a_datetime_nor_a_str(
        self, writer: Writer, spy: Spy, output: Path, value: Any
    ) -> None:
        with pytest.raises(TypeError, match="created"):
            writer.create(output, nothing, created=value)
        with pytest.raises(TypeError, match="modified"):
            writer.create_bytes(nothing, modified=value)
        assert spy.made == []


class TestEngineRefusals:
    def test_fails_with_an_io_result_and_does_not_call_build_for_a_handle_that_cannot_be_made(
        self, writer: Writer, monkeypatch: pytest.MonkeyPatch, output: Path
    ) -> None:
        monkeypatch.setattr(WriteCall, "make", lambda *_: 3)
        monkeypatch.setattr(WriteCall, "error_message", lambda *_: "no thread")
        monkeypatch.setattr(WriteCall, "error_detail", lambda *_: "")
        called: list[bool] = []

        def build(_book: WriteSession) -> None:
            called.append(True)

        result = writer.create(output, build)
        assert called == []
        assert result == Result(
            success=False,
            value=None,
            diagnostics=(),
            error=Diagnostic(code="io", severity="error", message="no thread"),
        )

    def test_fails_with_a_panic_result_for_a_handle_the_engine_panicked_making(
        self, writer: Writer, monkeypatch: pytest.MonkeyPatch
    ) -> None:
        monkeypatch.setattr(WriteCall, "make", lambda *_: 2)
        monkeypatch.setattr(WriteCall, "error_message", lambda *_: "no thread")
        result = writer.create_bytes(nothing)
        assert result == Result(
            success=False,
            value=None,
            diagnostics=(),
            error=Diagnostic(
                code="panic",
                severity="error",
                message="the engine panicked; the call did not complete",
            ),
        )

    def test_raises_error_for_invalid_arg_and_does_not_call_build(
        self, writer: Writer, monkeypatch: pytest.MonkeyPatch
    ) -> None:
        monkeypatch.setattr(WriteCall, "make", lambda *_: 4)
        called: list[bool] = []

        def build(_book: WriteSession) -> None:
            called.append(True)

        with pytest.raises(Error, match=r"status 4.*a bug of the package"):
            writer.create_bytes(build)
        assert called == []


class TestPolicy:
    def test_raises_policy_invalid_error_for_a_policy_the_engine_does_not_take(
        self, engine_library: str
    ) -> None:
        with pytest.raises(PolicyInvalidError, match="policy is not valid"):
            Writer({"max_ops_line_bytes": 0}, library=engine_library)

    def test_applies_the_max_ops_line_bytes_of_the_policy_and_has_no_stop_at_the_create_line(
        self, engine_library: str
    ) -> None:
        limited = Writer({"max_ops_line_bytes": 10}, library=engine_library)
        result = limited.create_bytes(add_sheet_and_row)
        assert result == Result(
            success=False,
            value=written(),
            diagnostics=(
                Diagnostic(
                    code="op_invalid",
                    severity="error",
                    message="the line is longer than the 10 bytes an op may take",
                    args={"hint": "10", "op": "", "reason": "too_large"},
                    location={"line": 1},
                    decided_by=None,
                    fix=None,
                ),
            ),
            error=None,
        )


class TestRawOp:
    @pytest.mark.parametrize("value", [object(), Decimal(1), {1, 2}])
    def test_raises_type_error_for_a_value_json_cannot_write(
        self, writer: Writer, output: Path, value: object
    ) -> None:
        def build(book: WriteSession) -> None:
            book.raw_op({"op": "x", "v": value})

        with pytest.raises(TypeError, match="not JSON serializable"):
            writer.create(output, build)
        assert not output.exists()

    @pytest.mark.parametrize("value", [float("nan"), float("inf")])
    def test_raises_value_error_for_a_nan_or_an_infinity(
        self, writer: Writer, value: float
    ) -> None:
        def build(book: WriteSession) -> None:
            book.raw_op({"op": "x", "v": value})

        with pytest.raises(ValueError, match="Out of range float values are not JSON compliant"):
            writer.create_bytes(build)

    def test_raises_value_error_for_a_lone_surrogate(self, writer: Writer) -> None:
        def build(book: WriteSession) -> None:
            book.raw_op({"op": "x", "v": "\ud800"})

        message = r"the op holds a lone surrogate \(U\+D800\), which UTF-8 cannot encode"
        with pytest.raises(ValueError, match=message):
            writer.create_bytes(build)

    def test_sends_the_text_as_utf8_and_the_keys_as_given(self, writer: Writer, spy: Spy) -> None:
        def build(book: WriteSession) -> None:
            book.raw_op({"op": "addSheet", "name": "売上_data"})

        writer.create_bytes(build)
        assert spy.lines()[1] == '{"op":"addSheet","name":"売上_data"}'

    def test_sends_a_value_that_is_not_a_mapping_as_it_is_for_the_engine_to_refuse(
        self, writer: Writer, spy: Spy
    ) -> None:
        pairs: Any = [("op", "addSheet")]

        def build(book: WriteSession) -> None:
            book.raw_op(pairs)

        result = writer.create_bytes(build)
        assert spy.lines()[1] == '[["op","addSheet"]]'
        assert result == Result(
            success=False,
            value=written(stop=WriteOutputStop(call=0, item=None)),
            diagnostics=(
                Diagnostic(
                    code="op_invalid",
                    severity="error",
                    message="the op is not a JSON object",
                    args={"reason": "not_object", "op": "", "hint": ""},
                    location={"line": 2, "pointer": ""},
                    decided_by=None,
                    fix=None,
                ),
            ),
            error=None,
        )

    def test_takes_any_mapping_not_only_a_dict(self, writer: Writer, spy: Spy) -> None:
        def build(book: WriteSession) -> None:
            book.raw_op(MappingProxyType({"op": "addSheet", "name": "Sheet1"}))

        assert writer.create_bytes(build).success
        assert spy.lines()[1] == '{"op":"addSheet","name":"Sheet1"}'


def test_the_package_exports_writer_and_write_session() -> None:
    assert (xlsx_graft.Writer, xlsx_graft.WriteSession) == (Writer, WriteSession)
    assert {"SessionInterruptedError", "Writer", "WriteSession"} <= set(xlsx_graft.__all__)


def test_the_package_exports_the_classes_of_the_value_of_a_write_result() -> None:
    assert (
        xlsx_graft.WriteOutput,
        xlsx_graft.WriteOutputSheet,
        xlsx_graft.WriteOutputStylesPart,
        xlsx_graft.WriteOutputStop,
    ) == (WriteOutput, WriteOutputSheet, WriteOutputStylesPart, WriteOutputStop)
    assert {
        "WriteOutput",
        "WriteOutputSheet",
        "WriteOutputStylesPart",
        "WriteOutputStop",
    } <= set(xlsx_graft.__all__)
