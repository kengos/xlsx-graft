from __future__ import annotations

from typing import Any
from unittest.mock import create_autospec

import pytest

from xlsx_graft import Diagnostic, Error, Result, write_report
from xlsx_graft.write_handle import WriteHandle
from xlsx_graft.write_output import (
    WriteOutput,
    WriteOutputSheet,
    WriteOutputStop,
    WriteOutputStylesPart,
)


def record(code: str, severity: str, line: int | None) -> str:
    location = "{}" if line is None else f'{{"line":{line},"pointer":"/rows/0"}}'
    return (
        f'{{"code":"{code}","severity":"{severity}","message":"m","args":{{}},'
        f'"location":{location},"decidedBy":null,"fix":null}}'
    )


def diagnostic(code: str, severity: str, line: int | None) -> Diagnostic:
    location = {} if line is None else {"line": line, "pointer": "/rows/0"}
    return Diagnostic(
        code=code,
        severity=severity,
        message="m",
        args={},
        location=location,
        decided_by=None,
        fix=None,
    )


def report_json(
    *,
    ok: bool = True,
    error: str = "null",
    records: tuple[str, ...] = (),
    carried: tuple[str, ...] = (),
    styles: str = "null",
    sheets: str = "[]",
) -> bytes:
    return (
        f'{{"ok":{str(ok).lower()},"failOn":"error","counts":{{}},"carriedCounts":{{}},'
        f'"error":{error},"diagnostics":[{",".join(records)}],'
        f'"carriedDiagnostics":[{",".join(carried)}],"stylesPart":{styles},"sheets":{sheets}}}'
    ).encode()


SHEETS = (
    '[{"name":"Data","added":true,"firstRow":1,"lastRow":5,"rowsOp":null},'
    '{"name":"Ledger","added":false,"firstRow":341,"lastRow":345,"rowsOp":"appendRows"}]'
)


def output(**attrs: Any) -> WriteOutput:
    """A WriteOutput whose workbook and styles_part are None and whose sheets
    and carried_diagnostics are empty, but for the attributes given.
    """
    given: dict[str, Any] = {
        "workbook": None,
        "sheets": (),
        "styles_part": None,
        "carried_diagnostics": (),
        "stop": None,
    }
    given.update(attrs)
    return WriteOutput(**given)


@pytest.fixture
def handle() -> Any:
    made = create_autospec(WriteHandle, instance=True)
    made.number_at.return_value = None
    made.first_item_at.return_value = None
    return made


def test_succeeds_with_the_workbook_the_sheets_the_styles_part_and_the_carried_diagnostics(
    handle: Any,
) -> None:
    data = report_json(
        records=(record("cell_truncated", "warn", 3),),
        carried=(record("part_denied", "notice", None),),
        styles='{"cellFormats":1240,"cellFormatsAdded":37}',
        sheets=SHEETS,
    )
    assert write_report.call(0, data, b"PK-bytes", handle) == Result(
        success=True,
        value=WriteOutput(
            workbook=b"PK-bytes",
            sheets=(
                WriteOutputSheet(name="Data", added=True, first_row=1, last_row=5, rows_op=None),
                WriteOutputSheet(
                    name="Ledger",
                    added=False,
                    first_row=341,
                    last_row=345,
                    rows_op="appendRows",
                ),
            ),
            styles_part=WriteOutputStylesPart(cell_formats=1240, cell_formats_added=37),
            carried_diagnostics=(diagnostic("part_denied", "notice", None),),
            stop=None,
        ),
        diagnostics=(diagnostic("cell_truncated", "warn", 3),),
        error=None,
    )


def test_gives_none_as_the_first_row_and_last_row_of_a_sheet_the_session_wrote_no_row_to() -> None:
    sheets = '[{"name":"Notes","added":false,"firstRow":null,"lastRow":null,"rowsOp":null}]'
    handle = create_autospec(WriteHandle, instance=True)
    result = write_report.call(0, report_json(sheets=sheets), None, handle)
    assert result == Result(
        success=True,
        value=WriteOutput(
            workbook=None,
            sheets=(
                WriteOutputSheet(
                    name="Notes", added=False, first_row=None, last_row=None, rows_op=None
                ),
            ),
            styles_part=None,
            carried_diagnostics=(),
            stop=None,
        ),
        diagnostics=(),
        error=None,
    )


def test_fails_with_the_output_and_the_stop_when_an_op_made_the_engine_end_the_session(
    handle: Any,
) -> None:
    handle.number_at.return_value = 1
    data = report_json(ok=False, records=(record("op_invalid", "error", 3),))
    assert write_report.call(0, data, None, handle) == Result(
        success=False,
        value=WriteOutput(
            workbook=None,
            sheets=(),
            styles_part=None,
            carried_diagnostics=(),
            stop=WriteOutputStop(call=1, item=None),
        ),
        diagnostics=(diagnostic("op_invalid", "error", 3),),
        error=None,
    )
    handle.number_at.assert_called_once_with(3)


def test_gives_the_workbook_it_was_passed_also_when_the_engine_is_not_ok(
    handle: Any,
) -> None:
    assert write_report.call(0, report_json(ok=False), b"PK", handle) == Result(
        success=False, value=output(workbook=b"PK"), diagnostics=(), error=None
    )


def test_fails_with_the_output_when_ok_is_not_a_boolean_true(handle: Any) -> None:
    data = report_json().replace(b'"ok":true', b'"ok":null')
    assert write_report.call(0, data, b"PK", handle) == Result(
        success=False, value=output(workbook=b"PK"), diagnostics=(), error=None
    )


def test_takes_the_stop_from_the_line_of_the_first_error_diagnostic_not_of_a_warning_before_it(
    handle: Any,
) -> None:
    handle.number_at.return_value = 7
    records = (
        record("cell_truncated", "warn", 2),
        record("op_invalid", "error", 4),
        record("op_refused", "error", 6),
    )
    data = report_json(ok=False, records=records)
    assert write_report.call(0, data, None, handle) == Result(
        success=False,
        value=output(stop=WriteOutputStop(call=7, item=None)),
        diagnostics=(
            diagnostic("cell_truncated", "warn", 2),
            diagnostic("op_invalid", "error", 4),
            diagnostic("op_refused", "error", 6),
        ),
        error=None,
    )
    handle.number_at.assert_called_once_with(4)


def test_has_no_stop_for_an_error_with_no_line_and_does_not_call_number_at(
    handle: Any,
) -> None:
    data = report_json(ok=False, records=(record("part_denied", "error", None),))
    assert write_report.call(0, data, None, handle) == Result(
        success=False,
        value=output(),
        diagnostics=(diagnostic("part_denied", "error", None),),
        error=None,
    )
    handle.number_at.assert_not_called()


def test_has_no_stop_when_no_diagnostic_is_an_error(handle: Any) -> None:
    data = report_json(ok=False, records=(record("cell_truncated", "warn", 2),))
    assert write_report.call(0, data, None, handle) == Result(
        success=False,
        value=output(),
        diagnostics=(diagnostic("cell_truncated", "warn", 2),),
        error=None,
    )
    handle.number_at.assert_not_called()


def test_has_no_stop_when_number_at_returns_none_for_the_line_of_the_error(handle: Any) -> None:
    data = report_json(ok=False, records=(record("op_invalid", "error", 9),))
    assert write_report.call(0, data, None, handle) == Result(
        success=False,
        value=output(),
        diagnostics=(diagnostic("op_invalid", "error", 9),),
        error=None,
    )
    handle.number_at.assert_called_once_with(9)


def test_fails_with_the_engines_error_and_an_empty_write_output(
    handle: Any,
) -> None:
    data = report_json(ok=False, error='{"code":"io","message":"disk full","detail":"all of it"}')
    assert write_report.call(0, data, None, handle) == Result(
        success=False,
        value=WriteOutput(
            workbook=None, sheets=(), styles_part=None, carried_diagnostics=(), stop=None
        ),
        diagnostics=(),
        error=Diagnostic("io", "error", "disk full", detail="all of it"),
    )


@pytest.mark.parametrize(
    ("status", "code", "message"),
    [
        (1, "null_arg", "the engine was passed a null pointer"),
        (2, "panic", "the engine panicked; the call did not complete"),
        (99, "unknown_status", "the engine returned status 99, which this package does not know"),
    ],
)
def test_fails_with_an_error_naming_a_status_other_than_ok_and_invalid_arg_and_no_value(
    handle: Any, status: int, code: str, message: str
) -> None:
    assert write_report.call(status, b"", None, handle) == Result(
        success=False,
        value=None,
        diagnostics=(),
        error=Diagnostic(code=code, severity="error", message=message),
    )


def test_raises_error_for_invalid_arg(handle: Any) -> None:
    expected = "the engine refused a call this package built (status 4): a bug of the package"
    with pytest.raises(Error) as raised:
        write_report.call(4, b"", None, handle)
    assert str(raised.value) == expected


@pytest.mark.parametrize(
    ("data", "reason"),
    [
        (b"nope", "Expecting value: line 1 column 1 (char 0)"),
        (b'{"diagnostics":[]}', "'sheets'"),
        (report_json().replace(b'"ok":true,', b""), "'ok'"),
        (report_json().replace(b'"carriedDiagnostics"', b'"x"'), "'carriedDiagnostics'"),
        (report_json().replace(b'"stylesPart"', b'"x"'), "'stylesPart'"),
        (report_json().replace(b'"sheets":[]', b'"x":[]'), "'sheets'"),
        (report_json(styles='{"cellFormats":1}'), "'cellFormatsAdded'"),
        (
            report_json(ok=False, records=(record("op_invalid", "error", 1),)).replace(
                b'"location":{"line":1,"pointer":"/rows/0"}', b'"location":[]'
            ),
            "'list' object has no attribute 'get'",
        ),
    ],
)
def test_fails_with_diagnostics_unreadable_and_no_value_for_json_it_cannot_read(
    handle: Any, data: bytes, reason: str
) -> None:
    assert write_report.call(0, data, b"PK", handle) == Result(
        success=False,
        value=None,
        diagnostics=(),
        error=Diagnostic(
            code="diagnostics_unreadable",
            severity="error",
            message=f"the engine's result could not be read: {reason}",
        ),
    )


def stop_of(handle: Any, location: str, first_item: int | None) -> WriteOutputStop | None:
    """The stop for an error on line 7, written by call 4, at ``location``."""
    handle.number_at.return_value = 4
    handle.first_item_at.return_value = first_item
    error = (
        '{"code":"op_invalid","severity":"error","message":"m","args":{},'
        f'"location":{location},"decidedBy":null,"fix":null}}'
    )
    data = report_json(ok=False, records=(error,))
    result = write_report.call(0, data, None, handle)
    assert result.value is not None
    handle.first_item_at.assert_called_with(7)
    return result.value.stop


@pytest.mark.parametrize(
    ("pointer", "first_item", "item"),
    [("/rows/3/cells/0", 100, 103), ("/rows/3", 100, 103), ("/rows/12", 0, 12)],
)
def test_gives_the_item_as_the_first_item_of_the_line_plus_the_number_in_the_pointer(
    handle: Any, pointer: str, first_item: int, item: int
) -> None:
    location = f'{{"line":7,"pointer":"{pointer}"}}'
    assert stop_of(handle, location, first_item) == WriteOutputStop(call=4, item=item)


@pytest.mark.parametrize(
    "location",
    [
        '{"line":7,"pointer":"/rows/3x"}',
        '{"line":7,"pointer":"/rows"}',
        '{"line":7,"pointer":"/rows/"}',
        '{"line":7,"pointer":"/rowsX/1"}',
        '{"line":7,"pointer":"/rows/\\u0663"}',
        '{"line":7,"pointer":"/columns/0"}',
        '{"line":7,"pointer":""}',
        '{"line":7,"pointer":null}',
        '{"line":7}',
    ],
)
def test_has_no_item_for_a_pointer_that_is_not_in_a_row(handle: Any, location: str) -> None:
    assert stop_of(handle, location, 100) == WriteOutputStop(call=4, item=None)


def test_has_no_item_for_a_line_that_holds_no_rows(handle: Any) -> None:
    location = '{"line":7,"pointer":"/rows/3/cells/0"}'
    assert stop_of(handle, location, None) == WriteOutputStop(call=4, item=None)
