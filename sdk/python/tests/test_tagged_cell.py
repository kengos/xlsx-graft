from __future__ import annotations

import re
from datetime import date
from decimal import Decimal
from typing import Any

import pytest

from xlsx_graft import Cell, tagged_cell

TWO_STYLES = "the cell has a style and style= is given too; give one of them"


class TestCall:
    @pytest.mark.parametrize(
        ("value", "cell"),
        [
            (5, {"value": 5}),
            ("a", {"value": "a"}),
            (False, {"value": False}),
            (None, {"value": None}),
            (date(2026, 12, 15), {"date": "2026-12-15"}),
            ({"formula": "x"}, {"formula": "x"}),
        ],
    )
    def test_returns_a_tagged_cell(self, value: Any, cell: dict[str, Any]) -> None:
        assert tagged_cell.call(value, None) == cell

    @pytest.mark.parametrize(
        ("value", "cell"),
        [
            (5, {"value": 5, "style": "H"}),
            (None, {"value": None, "style": "H"}),
            (date(2026, 12, 15), {"date": "2026-12-15", "style": "H"}),
            ({"number_format": "0"}, {"numberFormat": "0", "style": "H"}),
        ],
    )
    def test_adds_the_style(self, value: Any, cell: dict[str, Any]) -> None:
        assert tagged_cell.call(value, "H") == cell

    def test_does_not_change_the_mapping_of_the_caller(self) -> None:
        value = {"string": "a"}
        assert tagged_cell.call(value, "H") == {"string": "a", "style": "H"}
        assert value == {"string": "a"}

    def test_keeps_the_style_of_a_cell_when_no_style_is_given(self) -> None:
        assert tagged_cell.call(Cell.string("a", style="H"), None) == {
            "string": "a",
            "style": "H",
        }

    @pytest.mark.parametrize("value", [Cell.string("a", style="H"), {"style": None}])
    def test_raises_type_error_for_a_mapping_with_a_style_key_when_the_style_argument_is_given(
        self, value: Any
    ) -> None:
        with pytest.raises(TypeError, match=f"^{re.escape(TWO_STYLES)}$"):
            tagged_cell.call(value, "X")

    def test_raises_type_error_for_a_value_of_a_type_the_table_of_cell_json_does_not_list(
        self,
    ) -> None:
        message = (
            "a cell is None, a str, an int, a float, a bool, a datetime, a date, "
            "a time, a timedelta, a CellError or a Mapping, not Decimal"
        )
        with pytest.raises(TypeError, match=f"^{re.escape(message)}$"):
            tagged_cell.call(Decimal(1), None)
