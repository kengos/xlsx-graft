from __future__ import annotations

from collections.abc import Callable
from datetime import date, datetime, time, timedelta
from typing import Any

import pytest

import xlsx_graft
from xlsx_graft import Cell

TAGS: list[tuple[Callable[..., dict[str, Any]], str, Any]] = [
    (Cell.string, "string", "007"),
    (Cell.number, "number", 3),
    (Cell.bool, "bool", True),
    (Cell.date, "date", "2026-12-15"),
    (Cell.time, "time", "13:45:30.250"),
    (Cell.datetime, "datetime", "2026-12-15T13:45:30.250"),
    (Cell.duration, "duration", "36:00:00.000"),
    (Cell.error, "error", "#N/A"),
    (Cell.value, "value", 1.5),
]


class TestTaggedFunctions:
    @pytest.mark.parametrize(("function", "tag", "value"), TAGS)
    def test_returns_the_tag_and_the_value(
        self, function: Callable[..., dict[str, Any]], tag: str, value: Any
    ) -> None:
        assert function(value) == {tag: value}
        assert function(value, style=None) == {tag: value}

    @pytest.mark.parametrize(("function", "tag", "value"), TAGS)
    def test_puts_the_style_after_the_tag(
        self, function: Callable[..., dict[str, Any]], tag: str, value: Any
    ) -> None:
        cell = function(value, style="Head")
        assert cell == {tag: value, "style": "Head"}
        assert list(cell) == [tag, "style"]

    @pytest.mark.parametrize(("function", "tag", "value"), TAGS)
    def test_keeps_a_style_that_is_an_empty_string(
        self, function: Callable[..., dict[str, Any]], tag: str, value: Any
    ) -> None:
        assert function(value, style="") == {tag: value, "style": ""}

    @pytest.mark.parametrize(("function", "tag", "value"), TAGS)
    def test_returns_a_new_dict_for_each_call(
        self, function: Callable[..., dict[str, Any]], tag: str, value: Any
    ) -> None:
        first = function(value)
        second = function(value)
        assert first is not second
        first[tag] = "changed"
        assert second == {tag: value}

    @pytest.mark.parametrize(("function", "tag", "value"), TAGS)
    def test_takes_the_style_only_as_a_keyword(
        self, function: Callable[..., dict[str, Any]], tag: str, value: Any
    ) -> None:
        with pytest.raises(TypeError):
            function(value, tag)


class TestValue:
    def test_keeps_the_tag_of_a_value_that_is_none(self) -> None:
        assert Cell.value(None) == {"value": None}

    def test_returns_a_date_without_converting_it(self) -> None:
        assert Cell.value(date(2026, 12, 15)) == {"value": date(2026, 12, 15)}


class TestNoConversion:
    @pytest.mark.parametrize(
        ("function", "tag", "value"),
        [
            (Cell.date, "date", date(2026, 12, 15)),
            (Cell.time, "time", time(7, 5, 3)),
            (Cell.datetime, "datetime", datetime(2026, 12, 15, 7, 5, 3)),
            (Cell.duration, "duration", 5),
            (Cell.string, "string", 7),
        ],
    )
    def test_returns_the_value_without_converting_it(
        self, function: Callable[..., dict[str, Any]], tag: str, value: Any
    ) -> None:
        assert function(value) == {tag: value}


class TestDuration:
    def test_writes_a_timedelta_as_hours_minutes_seconds_and_milliseconds(self) -> None:
        assert Cell.duration(timedelta(hours=36, milliseconds=250), style="Day") == {
            "duration": "36:00:00.250",
            "style": "Day",
        }


class TestFormula:
    def test_holds_only_the_formula_text_when_no_keyword_is_given(self) -> None:
        assert Cell.formula("x") == {"formula": "x"}

    def test_holds_the_result_the_array_and_the_style_in_that_order(self) -> None:
        cell = Cell.formula("x", result=6, array="A1:A3", style="H")
        assert cell == {"formula": "x", "result": 6, "array": "A1:A3", "style": "H"}
        assert list(cell) == ["formula", "result", "array", "style"]

    def test_keeps_a_result_that_is_false(self) -> None:
        assert Cell.formula("x", result=False) == {"formula": "x", "result": False}

    def test_keeps_a_style_and_an_array_that_are_empty_strings(self) -> None:
        assert Cell.formula("x", result=0, array="", style="") == {
            "formula": "x",
            "result": 0,
            "array": "",
            "style": "",
        }

    def test_returns_a_new_dict_for_each_call(self) -> None:
        assert Cell.formula("x") is not Cell.formula("x")

    def test_takes_the_keywords_only_by_name(self) -> None:
        function: Callable[..., dict[str, Any]] = Cell.formula
        with pytest.raises(TypeError):
            function("x", 6)


class TestPublicNames:
    def test_all_of_xlsx_graft_holds_cell(self) -> None:
        assert "Cell" in xlsx_graft.__all__
