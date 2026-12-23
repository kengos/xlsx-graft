from __future__ import annotations

import json
import threading
from pathlib import Path

import pytest

from xlsx_graft.capi import HANDLE, Capi
from xlsx_graft.library import Library
from xlsx_graft.write_call import WriteCall

TABLE = Path(__file__).resolve().parents[3] / "fixtures" / "table.xlsx"
OPTIONS = b'{"policy":null}'
OPS = (
    b'{"op":"create"}\n{"op":"addSheet","name":"Sheet1"}\n'
    b'{"op":"save","properties":{"created":"2026-12-15T00:00:00Z"}}\n'
)
RESULT = (
    b'{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},'
    b'"carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"diagnostics":[],'
    b'"carriedDiagnostics":[],"stylesPart":{"cellFormats":1,"cellFormatsAdded":0},'
    b'"sheets":[{"name":"Sheet1","added":true,"firstRow":null,"lastRow":null,"rowsOp":null}]}'
)


@pytest.fixture
def call(engine_library: str) -> WriteCall:
    return WriteCall(Library.open(env={"XLSX_GRAFT_LIBRARY": engine_library}))


def test_runs_a_session_in_memory_and_lends_its_result_and_workbook(call: WriteCall) -> None:
    handle = HANDLE()
    assert call.make("bytes", b"", b"", OPTIONS, handle) == 0
    assert handle.value is not None
    assert call.send(handle, OPS) == 0
    assert call.finish(handle) == 0
    assert call.result(handle) == (0, RESULT)
    status, workbook = call.workbook(handle)
    assert (status, workbook is not None and workbook[:2]) == (0, b"PK")
    assert call.close(handle) == 0


def test_writes_a_file_for_a_session_over_paths_and_then_has_no_workbook_to_lend(
    call: WriteCall, tmp_path: Path
) -> None:
    output = tmp_path / "out.xlsx"
    handle = HANDLE()
    assert call.make("path", b"", str(output).encode(), OPTIONS, handle) == 0
    assert call.send(handle, OPS) == 0
    assert call.finish(handle) == 0
    assert call.workbook(handle) == (0, None)
    assert call.close(handle) == 0
    assert output.read_bytes()[:2] == b"PK"


def test_takes_the_input_workbook_as_a_path_or_as_bytes(call: WriteCall, tmp_path: Path) -> None:
    ops = b'{"op":"open"}\n{"op":"save"}\n'
    by_bytes = HANDLE()
    assert call.make("bytes", TABLE.read_bytes(), b"", OPTIONS, by_bytes) == 0
    assert (call.send(by_bytes, ops), call.finish(by_bytes)) == (0, 0)
    status, workbook = call.workbook(by_bytes)
    assert (status, workbook is not None and workbook[:2]) == (0, b"PK")
    call.close(by_bytes)
    by_path = HANDLE()
    output = tmp_path / "out.xlsx"
    assert call.make("path", str(TABLE).encode(), str(output).encode(), OPTIONS, by_path) == 0
    assert (call.send(by_path, ops), call.finish(by_path)) == (0, 0)
    call.close(by_path)
    assert output.read_bytes()[:2] == b"PK"


def test_returns_write_ended_to_the_chunk_that_holds_the_op_that_stops_the_session(
    call: WriteCall,
) -> None:
    handle = HANDLE()
    call.make("bytes", b"", b"", OPTIONS, handle)
    assert call.send(handle, b'{"op":"create"}\n{"op":"addSheet"}\n') == 12
    assert call.send(handle, b'{"op":"save"}\n') == 12
    assert call.finish(handle) == 0
    status, data = call.result(handle)
    report = json.loads(data)
    # ``origin`` names the engine's source line that made the diagnostic, which
    # the SDK does not keep (docs/sdk.md, "`origin` aside"), so it is dropped.
    for record in report["diagnostics"]:
        del record["origin"]
    assert status == 0
    assert report == {
        "ok": False,
        "failOn": "error",
        "counts": {"error": 1, "warn": 0, "notice": 0},
        "carriedCounts": {"error": 0, "warn": 0, "notice": 0},
        "error": None,
        "diagnostics": [
            {
                "code": "op_invalid",
                "severity": "error",
                "message": "the op has no `name`",
                "args": {"reason": "required", "op": "addSheet", "hint": "name"},
                "location": {"line": 2, "pointer": ""},
                "decidedBy": None,
                "fix": None,
            }
        ],
        "carriedDiagnostics": [],
        "stylesPart": None,
        "sheets": [],
    }
    assert call.workbook(handle) == (0, None)
    call.close(handle)


def test_takes_an_empty_chunk_and_lends_nothing_before_the_session_is_finished(
    call: WriteCall,
) -> None:
    handle = HANDLE()
    call.make("bytes", b"", b"", OPTIONS, handle)
    assert call.send(handle, b"") == 0
    assert call.result(handle) == (13, b"")
    assert call.workbook(handle) == (13, None)
    call.close(handle)


def test_returns_the_status_and_writes_no_handle_for_options_the_engine_refuses(
    call: WriteCall,
) -> None:
    handle = HANDLE()
    assert call.make("bytes", b"", b"", b"[]", handle) == 4
    assert handle.value is None


def test_reads_the_message_of_a_failure_on_the_same_thread_after_a_call_that_returned_io(
    call: WriteCall, engine_library: str
) -> None:
    capi = Capi(Library.open(env={"XLSX_GRAFT_LIBRARY": engine_library}))
    book = HANDLE()
    assert capi.book_open_path(b"/nowhere/in.xlsx", book) == 3
    assert call.error_message() == "/nowhere/in.xlsx: No such file or directory (os error 2)"


def test_reads_an_empty_message_on_a_thread_that_made_no_failing_call(call: WriteCall) -> None:
    messages: list[str] = []
    thread = threading.Thread(target=lambda: messages.append(call.error_message()))
    thread.start()
    thread.join()
    assert messages == [""]
