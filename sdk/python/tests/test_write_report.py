from __future__ import annotations

import pytest

from xlsx_graft import Diagnostic, Error, Result, write_report

OK_JSON = (
    b'{"ok":true,"failOn":"error","counts":{},"carriedCounts":{},"error":null,'
    b'"diagnostics":[],"carriedDiagnostics":[],"stylesPart":null,"sheets":[]}'
)
RECORD = (
    '{"code":"cell_truncated","severity":"warn","message":"cut","args":{"sheet":"Data"},'
    '"location":{"line":3,"pointer":"/rows/0/cells/0"},"decidedBy":null,"fix":null}'
)


def failed_json(*, error: str = "null", records: str = RECORD) -> bytes:
    return (
        '{"ok":false,"failOn":"error","counts":{},"carriedCounts":{},'
        f'"error":{error},"diagnostics":[{records}],'
        '"carriedDiagnostics":[],"stylesPart":null,"sheets":[]}'
    ).encode()


CUT = Diagnostic(
    code="cell_truncated",
    severity="warn",
    message="cut",
    args={"sheet": "Data"},
    location={"line": 3, "pointer": "/rows/0/cells/0"},
    decided_by=None,
    fix=None,
)


def test_succeeds_with_the_workbook_of_a_session_in_memory() -> None:
    assert write_report.call(0, OK_JSON, b"PK-bytes") == Result(
        success=True, value=b"PK-bytes", diagnostics=(), error=None
    )


def test_succeeds_with_no_value_for_a_session_that_wrote_a_file() -> None:
    assert write_report.call(0, OK_JSON, None) == Result(
        success=True, value=None, diagnostics=(), error=None
    )


def test_succeeds_with_the_warnings_of_the_engine_as_the_diagnostics() -> None:
    data = OK_JSON.replace(b'"diagnostics":[]', f'"diagnostics":[{RECORD}]'.encode())
    assert write_report.call(0, data, b"PK") == Result(
        success=True, value=b"PK", diagnostics=(CUT,), error=None
    )


def test_fails_with_the_engines_diagnostics_and_no_error_or_value_when_ok_is_false() -> None:
    assert write_report.call(0, failed_json(), b"PK") == Result(
        success=False, value=None, diagnostics=(CUT,), error=None
    )


def test_fails_with_the_engines_error_when_the_engine_says_it_is_not_ok() -> None:
    data = failed_json(error='{"code":"io","message":"disk full"}', records="")
    assert write_report.call(0, data, None) == Result(
        success=False,
        value=None,
        diagnostics=(),
        error=Diagnostic(code="io", severity="error", message="disk full"),
    )


@pytest.mark.parametrize(
    ("status", "code", "message"),
    [
        (1, "null_arg", "the engine was passed a null pointer"),
        (2, "panic", "the engine panicked; the call did not complete"),
        (99, "unknown_status", "the engine returned status 99, which this package does not know"),
    ],
)
def test_fails_with_an_error_naming_a_status_other_than_ok_and_invalid_arg(
    status: int, code: str, message: str
) -> None:
    assert write_report.call(status, b"", None) == Result(
        success=False,
        value=None,
        diagnostics=(),
        error=Diagnostic(code=code, severity="error", message=message),
    )


def test_raises_error_for_invalid_arg() -> None:
    with pytest.raises(Error, match=r"status 4.*a bug of the package"):
        write_report.call(4, b"", None)


@pytest.mark.parametrize(
    ("data", "reason"),
    [
        (b"nope", "Expecting value: line 1 column 1 (char 0)"),
        (b'{"diagnostics":[]}', "'ok'"),
    ],
)
def test_fails_with_diagnostics_unreadable_and_no_value_for_json_it_cannot_read(
    data: bytes, reason: str
) -> None:
    assert write_report.call(0, data, b"PK") == Result(
        success=False,
        value=None,
        diagnostics=(),
        error=Diagnostic(
            code="diagnostics_unreadable",
            severity="error",
            message=f"the engine's result could not be read: {reason}",
        ),
    )
