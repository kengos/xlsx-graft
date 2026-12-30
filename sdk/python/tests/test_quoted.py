"""``quoted.of``, how a message quotes text of the caller: on one line, and
cut.
"""

from __future__ import annotations

import random
import unicodedata

import pytest

from xlsx_graft import quoted

X = "x"


@pytest.mark.parametrize(
    "text",
    [
        pytest.param("a\x1bb", id="a control character"),
        pytest.param("a\r\n\tb", id="a run of line breaks and a tab"),
        pytest.param("a\x7fb", id="DEL"),
        pytest.param("a\x85b", id="a C1 control character"),
        pytest.param("a\u202eb", id="a format character"),
        pytest.param("a\u200db", id="a zero width joiner"),
        pytest.param("a\ue000b", id="a private use character"),
        pytest.param("a\u0378b", id="an unassigned character"),
        pytest.param("a\ud800b", id="a lone surrogate"),
        pytest.param("a\udcffb", id="a byte that is not UTF-8, as os.fsdecode gives it"),
        pytest.param("a\u2028b", id="a line separator"),
        pytest.param("a\u2029b", id="a paragraph separator"),
        pytest.param("a\n\x7f\u202e\ue000\u0378\ud800\u2028\u2029b", id="a run of all"),
    ],
)
def test_writes_a_run_of_hidden_characters_as_one_space(text: str) -> None:
    assert quoted.of(text) == "a b"


@pytest.mark.parametrize(
    "text",
    [
        pytest.param("", id="nothing"),
        pytest.param("  a  b ", id="spaces at both ends and two inside"),
        pytest.param("\xa0a\u3000", id="spaces that are not the ASCII one"),
        pytest.param("表 é e\u0301 😀 'a' \"b\" \\n", id="characters of names"),
        pytest.param(X * 200, id="200 characters"),
        pytest.param("😀" * 200, id="200 characters past U+FFFF"),
    ],
)
def test_leaves_a_text_as_it_is(text: str) -> None:
    assert quoted.of(text) == text


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        pytest.param(X * 201, f"{X * 200}...", id="201 characters"),
        pytest.param("表" * 1000, f"{'表' * 200}...", id="a long text"),
        pytest.param(f"{X * 199}😀y", f"{X * 199}😀...", id="a 200th character past U+FFFF"),
        pytest.param("😀" * 201, f"{'😀' * 200}...", id="201 characters past U+FFFF"),
        pytest.param(f"{X * 199}e\u0301", f"{X * 199}e...", id="a mark after the 200th"),
        pytest.param(f" {X * 199} ", f" {X * 199}...", id="spaces at both ends"),
        pytest.param("a" + "\n" * 300 + "b", "a b", id="a long run that becomes one space"),
        pytest.param("a\r\n" * 150, f"{'a ' * 100}...", id="line breaks before the cut"),
    ],
)
def test_cuts_after_200_characters(text: str, expected: str) -> None:
    assert quoted.of(text) == expected


PLAIN = ["a", " ", "表", "é", "😀", "."]
HIDDEN = ["\n", "\r", "\x00", "\x1b", "\x7f", "\u202e", "\u2028", "\u0378", "\ud800", "\udcff"]


def texts(alphabet: list[str]) -> list[str]:
    """500 texts of the characters given, the same in every run."""
    source = random.Random(404)
    return ["".join(source.choices(alphabet, k=source.randrange(500))) for _ in range(500)]


def test_of_any_text_is_one_line_of_at_most_203_characters() -> None:
    for text in texts(PLAIN + HIDDEN):
        out = quoted.of(text)
        assert not [c for c in out if unicodedata.category(c)[0] == "C" or c in "\u2028\u2029"]
        assert len(out) <= 203


def test_of_a_plain_text_is_the_text_or_its_start() -> None:
    for text in texts(PLAIN):
        assert quoted.of(text) == (text if len(text) <= 200 else f"{text[:200]}...")
