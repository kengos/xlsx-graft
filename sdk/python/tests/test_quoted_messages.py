"""The text of the caller in the message of an exception: on one line, without
control characters, and cut at 200 characters.
"""

from __future__ import annotations

from pathlib import Path
from typing import Any

import pytest

from xlsx_graft import Writer, WriteSession, XlsxReader

TABLE = Path(__file__).resolve().parents[3] / "fixtures" / "table.xlsx"
SHEET = "a sheet is a name or an index from 0, not "


class Shown:
    """A value whose ``repr`` is the text given."""

    def __init__(self, text: str) -> None:
        self.text = text

    def __repr__(self) -> str:
        return self.text


class ShownInt(int):
    """An int whose ``repr`` is not its digits."""

    def __repr__(self) -> str:
        return "I\n" + "表" * 300


class ShownPath:
    """A path that is not UTF-8, whose ``repr`` is the text given."""

    def __init__(self, text: str) -> None:
        self.text = text

    def __fspath__(self) -> bytes:
        return b"\xff.xlsx"

    def __repr__(self) -> str:
        return self.text


def nothing(book: WriteSession) -> None:
    pass


def message(which: Any, error: type[Exception], engine_library: str) -> str:
    with (
        XlsxReader.open(TABLE, library=engine_library) as book,
        pytest.raises(error) as raised,
    ):
        book.sheet(which)
    return str(raised.value)


class TestSheet:
    @pytest.mark.parametrize(
        ("which", "shown"),
        [
            pytest.param(Shown("I\nJ"), "I J", id="a line break"),
            pytest.param(Shown(" a \x1b\u202eb "), " a  b ", id="hidden characters"),
            pytest.param(["x" * 196], f"['{'x' * 196}']", id="200 characters"),
            pytest.param(["x" * 197], f"['{'x' * 197}'...", id="201 characters"),
            pytest.param(["表" * 300], f"['{'表' * 198}...", id="long"),
            pytest.param(["x" * 197 + "😀y"], f"['{'x' * 197}😀...", id="200th is 😀"),
        ],
    )
    def test_of_another_type_is_on_one_line_and_cut(
        self, engine_library: str, which: Any, shown: str
    ) -> None:
        assert message(which, TypeError, engine_library) == SHEET + shown

    def test_of_an_index_out_of_range_is_on_one_line_and_cut(self, engine_library: str) -> None:
        shown = f"I {'表' * 198}..."
        assert message(ShownInt(-1), ValueError, engine_library) == SHEET + shown


class TestPathThatIsNotUtf8:
    @pytest.mark.parametrize(
        ("path", "shown"),
        [
            pytest.param(ShownPath("I\r\nJ"), "I J", id="a line break"),
            pytest.param(ShownPath("x" * 200), "x" * 200, id="200 characters"),
            pytest.param(ShownPath("x" * 199 + "😀y"), f"{'x' * 199}😀...", id="200th is 😀"),
            pytest.param(b"\xff" + b"a" * 300, f"b'\\xff{'a' * 194}...", id="long bytes"),
        ],
    )
    def test_is_on_one_line_and_cut_as_output_and_as_input(
        self, writer: Writer, tmp_path: Path, path: Any, shown: str
    ) -> None:
        rest = " is not UTF-8, which the engine needs for a path"
        with pytest.raises(ValueError, match="UTF-8") as output:
            writer.create(path, nothing)
        assert str(output.value) == f"output: {shown}{rest}"
        with pytest.raises(ValueError, match="UTF-8") as source:
            writer.open(path, tmp_path / "out.xlsx", nothing)
        assert str(source.value) == f"input: {shown}{rest}"
