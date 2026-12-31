"""The ``detail`` of a diagnostic (docs/sdk.md, "The `detail` of an error"):
the whole of a message that quotes a text in less than the whole of it, and
``None`` otherwise.
"""

from __future__ import annotations

import copy
import dataclasses
import json
import os
import random
from pathlib import Path
from typing import Any

import pytest

from xlsx_graft import (
    Diagnostic,
    Result,
    Verifier,
    Viewer,
    Writer,
    WriteSession,
    XlsxReader,
    path_input,
    status_diagnostic,
)
from xlsx_graft.capi import Capi
from xlsx_graft.write_call import WriteCall

TABLE = Path(__file__).resolve().parents[3] / "fixtures" / "table.xlsx"
MISSING = ": No such file or directory (os error 2)"
NOT_OPENED = " could not be opened: No such file or directory (os error 2)"
READ = "the file could not be read: "


def missing(length: int) -> str:
    """A path of ``length`` characters that names nothing, of names no longer
    than a file system takes.
    """
    path = "/nonexistent" + ("/" + "a" * 49) * (length // 50 + 1)
    return path[: length - 1] + "b"


def nothing(book: WriteSession) -> None:
    pass


def a_sheet(book: WriteSession) -> None:
    book.add_sheet("Data")


def io(message: str, detail: str | None = None) -> Diagnostic:
    return Diagnostic(code="io", severity="error", message=message, detail=detail)


class TestDiagnostic:
    def test_has_no_detail_unless_given_one(self) -> None:
        assert Diagnostic("io", "error", "m").detail is None
        assert Diagnostic("io", "error", "m", {}, {}, None, None, "d").detail == "d"

    def test_compares_hashes_copies_and_prints_its_detail(self) -> None:
        cut = Diagnostic("io", "error", "m", detail="d")
        assert cut != Diagnostic("io", "error", "m")
        assert cut != Diagnostic("io", "error", "m", detail="e")
        assert hash(cut) == hash(Diagnostic("io", "error", "m", detail="d"))
        assert hash(cut) != hash(Diagnostic("io", "error", "m"))
        assert copy.copy(cut) == cut
        assert dataclasses.replace(cut, message="n").detail == "d"
        assert "detail='d'" in repr(cut)


class TestOfTheEngine:
    """A file the engine cannot open, through each entry point."""

    ENTRIES = ("read", "verify", "tree", "describe_sheet", "write input", "write output")
    OPENING = ENTRIES[:-1]

    def error(self, entry: str, path: str, engine_library: str, tmp_path: Path) -> Diagnostic:
        result: Result[Any]
        if entry == "read":
            with XlsxReader.open(path, library=engine_library) as book:
                pass
            result = book.result
        elif entry == "verify":
            result = Verifier(library=engine_library).verify(path)
        elif entry == "tree":
            result = Viewer(library=engine_library).tree(path)
        elif entry == "describe_sheet":
            result = Viewer(library=engine_library).describe_sheet(path)
        elif entry == "write input":
            result = Writer(library=engine_library).open(path, tmp_path / "out.xlsx", nothing)
        else:
            result = Writer(library=engine_library).create(path, a_sheet)
        assert result.error is not None
        assert result.error.code == "io"
        return result.error

    def test_of_a_long_output_path_quotes_the_error_of_the_temporary_file(
        self, engine_library: str, tmp_path: Path
    ) -> None:
        path = missing(400)
        error = self.error("write output", path, engine_library, tmp_path)
        assert error.detail is not None
        # The operating system's sentence, which names the temporary file
        # beside the output, is what is quoted.
        assert error.message.endswith("\u2026")
        assert error.detail.startswith(error.message[:-1])
        assert f"{Path(path).parent}/.xlsx-graft-" in error.detail

    @pytest.mark.parametrize("entry", ENTRIES)
    def test_of_a_short_path_has_no_detail(
        self, entry: str, engine_library: str, tmp_path: Path
    ) -> None:
        assert self.error(entry, missing(60), engine_library, tmp_path).detail is None

    @pytest.mark.parametrize("entry", OPENING)
    @pytest.mark.parametrize(
        ("path", "quoted", "detail"),
        [
            pytest.param(missing(200), missing(200), None, id="200 characters"),
            pytest.param(
                missing(201), missing(201)[:200] + "\u2026", missing(201), id="201 characters"
            ),
            pytest.param(
                "/nonexistent/a\nb", "/nonexistent/ab", "/nonexistent/a\nb", id="a line feed"
            ),
        ],
    )
    def test_of_a_file_that_cannot_be_opened_is_the_whole_of_a_cut_message(
        self,
        entry: str,
        path: str,
        quoted: str,
        detail: str | None,
        engine_library: str,
        tmp_path: Path,
    ) -> None:
        # The C ABI's book says the reason after a colon; the results of the
        # other entry points say that the file could not be opened.
        reason = MISSING if entry == "read" else NOT_OPENED
        whole = None if detail is None else detail + reason
        assert self.error(entry, path, engine_library, tmp_path) == io(quoted + reason, whole)

    def test_of_an_earlier_failure_of_the_thread_is_not_kept(self, engine_library: str) -> None:
        with XlsxReader.open(missing(400), library=engine_library) as long:
            pass
        with XlsxReader.open("/nonexistent/a", library=engine_library) as short:
            pass
        assert long.result.error is not None
        assert long.result.error.detail is not None
        assert short.result.error == io(f"/nonexistent/a{MISSING}")

    @pytest.mark.parametrize("entry", ["read", "describe_sheet"])
    def test_of_a_sheet_the_workbook_does_not_have_is_the_whole_sentence(
        self, entry: str, engine_library: str
    ) -> None:
        name = "n" * 201
        result: Result[Any]
        if entry == "read":
            with XlsxReader.open(TABLE, library=engine_library) as book:
                list(book.sheet(name).rows())
            result = book.result
        else:
            result = Viewer(library=engine_library).describe_sheet(TABLE, sheet=name)
        assert result.error == Diagnostic(
            code="sheet_not_found",
            severity="error",
            message=f'no sheet is named "{"n" * 200}\u2026"',
            detail=f'no sheet is named "{name}"',
        )


class TestThreadFailure:
    """``XLSX_GRAFT_ERR_IO``, whose reason the engine keeps for the thread."""

    def test_is_not_read_for_another_status(
        self, engine_library: str, monkeypatch: pytest.MonkeyPatch
    ) -> None:
        with XlsxReader.open(missing(400), library=engine_library):
            pass
        monkeypatch.setattr(Capi, "rows_open", lambda *_: 2)
        with XlsxReader.open(TABLE, library=engine_library) as book:
            list(book.sheet().rows())
        assert book.result.error == Diagnostic(
            "panic", "error", "the engine panicked; the call did not complete"
        )

    @pytest.mark.parametrize(
        ("lent", "detail"), [("short\nand more", "short\nand more"), ("", None)]
    )
    def test_of_a_book_is_read_beside_the_message(
        self,
        engine_library: str,
        monkeypatch: pytest.MonkeyPatch,
        lent: str,
        detail: str | None,
    ) -> None:
        monkeypatch.setattr(Capi, "rows_open", lambda *_: 3)
        monkeypatch.setattr(Capi, "error_message", lambda *_: "short")
        monkeypatch.setattr(Capi, "error_detail", lambda *_: lent)
        with XlsxReader.open(TABLE, library=engine_library) as book:
            list(book.sheet().rows())
        assert book.result.error == io("short", detail)

    @pytest.mark.parametrize(
        ("lent", "detail"), [("short\nand more", "short\nand more"), ("", None)]
    )
    def test_of_a_write_session_is_read_beside_the_message(
        self,
        writer: Writer,
        monkeypatch: pytest.MonkeyPatch,
        lent: str,
        detail: str | None,
    ) -> None:
        monkeypatch.setattr(WriteCall, "make", lambda *_: 3)
        monkeypatch.setattr(WriteCall, "error_message", lambda *_: "short")
        monkeypatch.setattr(WriteCall, "error_detail", lambda *_: lent)
        assert writer.create_bytes(nothing).error == io("short", detail)

    def test_is_lent_by_the_engine_for_a_write_as_for_a_book(self, engine_library: str) -> None:
        with XlsxReader.open(missing(201), library=engine_library):
            pass
        writer = Writer(library=engine_library)
        assert writer._call.error_detail() == f"{missing(201)}{MISSING}"


class TestFileThePackageReads:
    """A path that is not UTF-8, whose file the package reads itself."""

    def failed(self) -> Diagnostic:
        result: Result[None] = path_input.call(b"\xff.xlsx", lambda *_: Result.ok(None))
        assert result.error is not None
        return result.error

    @pytest.mark.parametrize(
        ("text", "quoted", "detail"),
        [
            pytest.param("gone", "gone", None, id="short"),
            pytest.param("x" * 200, "x" * 200, None, id="200 characters"),
            pytest.param("x" * 201, "x" * 200 + "...", "x" * 201, id="201 characters"),
            pytest.param("a\r\nb", "a b", "a\r\nb", id="line breaks"),
            pytest.param("a\udcffb", "a b", "a\ufffdb", id="a lone surrogate"),
        ],
    )
    def test_quotes_the_error_and_has_the_whole_of_a_cut_one(
        self,
        monkeypatch: pytest.MonkeyPatch,
        text: str,
        quoted: str,
        detail: str | None,
    ) -> None:
        def read_bytes(_path: Path) -> bytes:
            raise OSError(text)

        monkeypatch.setattr(Path, "read_bytes", read_bytes)
        whole = None if detail is None else READ + detail
        assert self.failed() == io(READ + quoted, whole)

    @pytest.mark.parametrize("entry", ["verify", "tree", "describe_sheet"])
    def test_of_a_long_path_has_the_path_whole_in_the_detail(
        self, entry: str, engine_library: str, tmp_path: Path
    ) -> None:
        path = os.fsencode(tmp_path) + (b"/" + b"d" * 100) * 3 + b"/\xff.xlsx"
        result: Result[Any]
        if entry == "verify":
            result = Verifier(library=engine_library).verify(path)
        elif entry == "tree":
            result = Viewer(library=engine_library).tree(path)
        else:
            result = Viewer(library=engine_library).describe_sheet(path)
        text = f"[Errno 2] No such file or directory: {os.fsdecode(path)!r}"
        assert result.error == io(f"{READ}{text[:200]}...", READ + text)


class TestQuoting:
    def test_keeps_the_message_on_one_line_and_loses_nothing(self) -> None:
        source = random.Random(428)
        alphabet = "a b\n\r\t\x1b\u202e\u2028\udcff表😀"
        for _ in range(2000):
            text = "".join(source.choices(alphabet, k=source.choice((0, 3, 199, 200, 201, 450))))
            text = text if source.random() < 0.5 else "x" * len(text)
            made = status_diagnostic.quoting("io", text, lambda t: f"<{t}>")
            assert len(made.message.splitlines()) == 1
            assert len(made.message) <= 205
            if made.detail is None:
                assert made.message == f"<{text}>"
            else:
                assert made.detail != made.message
                assert made.detail == f"<{text}>".replace("\udcff", "\ufffd")
                json.dumps(made.detail, ensure_ascii=False).encode("utf-8")


class TestUnreadable:
    """What the engine wrote may hold text of the workbook, so its whole is
    not given.
    """

    def test_of_a_report_is_cut_with_no_detail(
        self, engine_library: str, monkeypatch: pytest.MonkeyPatch
    ) -> None:
        verifier = Verifier(library=engine_library)
        data = b'{"ok":false,"error":null,"diagnostics":[{}]}'
        monkeypatch.setattr("xlsx_graft.verify_call.VerifyCall.verify_bytes", lambda *_: (0, data))

        # No JSON makes Python say more than 200 characters, so reading a
        # diagnostic of it is what raises here.
        def unreadable(_record: Any) -> Any:
            raise KeyError("k" * 300 + "\n")

        monkeypatch.setattr("xlsx_graft.engine_diagnostics.diagnostic", unreadable)
        assert verifier.verify_bytes(b"").error == Diagnostic(
            code="diagnostics_unreadable",
            severity="error",
            message=f"the engine's result could not be read: '{'k' * 199}...",
        )

    def test_of_a_book_is_cut_with_no_detail(
        self, engine_library: str, monkeypatch: pytest.MonkeyPatch
    ) -> None:
        def unreadable(_text: str) -> Any:
            raise KeyError("k" * 300)

        monkeypatch.setattr("xlsx_graft.engine_diagnostics.call", unreadable)
        with XlsxReader.open(TABLE, library=engine_library) as book:
            pass
        assert book.result.error == Diagnostic(
            code="diagnostics_unreadable",
            severity="error",
            message=f"the engine's diagnostics could not be read: '{'k' * 199}...",
        )
