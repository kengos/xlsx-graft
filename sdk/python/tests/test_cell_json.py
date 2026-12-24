from __future__ import annotations

import re
from datetime import date, datetime, time, timedelta, timezone
from decimal import Decimal
from enum import IntEnum, StrEnum
from fractions import Fraction
from types import MappingProxyType
from typing import Any

import pytest

from xlsx_graft import CellError, cell_json, op_json

PLUS_9 = timezone(timedelta(hours=9))


class Stamp(datetime):
    pass


class Day(date):
    pass


class Span(timedelta):
    pass


class Code(IntEnum):
    SEVEN = 7


class Name(StrEnum):
    DATA = "Data"


class Ratio(float):
    pass


class TestCall:
    @pytest.mark.parametrize("value", [None, "007", 0, 3, 1.5, True, False])
    def test_returns_a_plain_value_without_converting_it(self, value: Any) -> None:
        assert cell_json.call(value) is value

    @pytest.mark.parametrize(
        ("value", "line"),
        [(Code.SEVEN, b"7"), (Name.DATA, b'"Data"'), (Ratio(1.5), b"1.5")],
    )
    def test_writes_a_subclass_of_a_plain_type_as_that_type(self, value: Any, line: bytes) -> None:
        assert op_json.line(cell_json.call(value)) == line

    def test_writes_an_aware_datetime_in_its_wall_clock_time_truncated(self) -> None:
        value = datetime(2026, 12, 15, 9, 5, 7, 250_999, tzinfo=PLUS_9)
        assert cell_json.call(value) == {"datetime": "2026-12-15T09:05:07.250"}

    def test_pads_the_year_of_a_datetime_to_four_digits(self) -> None:
        assert cell_json.call(datetime(5, 1, 2)) == {"datetime": "0005-01-02T00:00:00.000"}

    def test_writes_a_date(self) -> None:
        assert cell_json.call(date(2026, 1, 5)) == {"date": "2026-01-05"}
        assert cell_json.call(date(5, 1, 2)) == {"date": "0005-01-02"}

    def test_writes_a_time_without_its_time_zone_truncated(self) -> None:
        value = time(7, 5, 3, 9_999, tzinfo=PLUS_9)
        assert cell_json.call(value) == {"time": "07:05:03.009"}

    @pytest.mark.parametrize(
        ("value", "text"),
        [
            (timedelta(hours=36, milliseconds=250), "36:00:00.250"),
            (timedelta(seconds=-1.5), "-0:00:01.500"),
            (timedelta(microseconds=999), "0:00:00.000"),
            (timedelta(microseconds=-500), "0:00:00.000"),
            (timedelta(microseconds=-1_999), "-0:00:00.001"),
            (timedelta(0), "0:00:00.000"),
            (timedelta(hours=100_000_000, minutes=2, seconds=3), "100000000:02:03.000"),
        ],
    )
    def test_writes_a_timedelta_truncated_toward_zero(self, value: timedelta, text: str) -> None:
        assert cell_json.call(value) == {"duration": text}
        assert cell_json.duration_text(value) == text

    def test_writes_a_cell_error(self) -> None:
        assert cell_json.call(CellError("#N/A")) == {"error": "#N/A"}

    def test_writes_a_subclass_of_a_datetime_a_date_or_a_timedelta_under_the_tag_of_the_type(
        self,
    ) -> None:
        assert cell_json.call(Stamp(2026, 12, 15, 1, 2, 3)) == {
            "datetime": "2026-12-15T01:02:03.000"
        }
        assert cell_json.call(Day(2026, 12, 15)) == {"date": "2026-12-15"}
        assert cell_json.call(Span(seconds=1)) == {"duration": "0:00:01.000"}

    def test_writes_the_keys_of_a_mapping_in_camel_case(self) -> None:
        expected = {"numberFormat": 1}
        assert cell_json.call({"number_format": 1}) == expected
        assert cell_json.call({"numberFormat": 1}) == expected
        assert cell_json.call(MappingProxyType({"number_format": 1})) == expected

    def test_writes_nested_keys_in_camel_case_without_converting_the_values(self) -> None:
        day = date(2026, 12, 15)
        value = {"a_b": [{"c_d": day}], "e_f": {"g_h": "i_j"}}
        assert cell_json.call(value) == {"aB": [{"cD": day}], "eF": {"gH": "i_j"}}

    def test_does_not_change_the_dicts_of_the_caller(self) -> None:
        inner = {"c_d": 1}
        value = {"a_b": inner}
        written = cell_json.call(value)
        assert written is not value
        assert value == {"a_b": {"c_d": 1}}
        assert inner == {"c_d": 1}

    @pytest.mark.parametrize(
        ("value", "name"),
        [
            (Decimal("1.5"), "Decimal"),
            (Fraction(1, 3), "Fraction"),
            (b"a", "bytes"),
            ([1], "list"),
            ((1,), "tuple"),
        ],
    )
    def test_raises_type_error_for_a_type_the_table_of_cell_json_does_not_list(
        self, value: Any, name: str
    ) -> None:
        message = (
            "a cell is None, a str, an int, a float, a bool, a datetime, a date, "
            f"a time, a timedelta, a CellError or a Mapping, not {name}"
        )
        with pytest.raises(TypeError, match=f"^{re.escape(message)}$"):
            cell_json.call(value)
