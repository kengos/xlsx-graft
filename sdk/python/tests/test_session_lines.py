from __future__ import annotations

from datetime import UTC, date, datetime, timedelta, timezone, tzinfo
from typing import Any

import pytest

from xlsx_graft import session_lines

PLUS_9 = timezone(timedelta(hours=9))
MINUS_5 = timezone(timedelta(hours=-5))
PLUS_1 = timezone(timedelta(hours=1))


class TestCreateLine:
    def test_is_the_op_alone_without_a_default_or_rules(self) -> None:
        assert session_lines.create_line(None, {}) == b'{"op":"create"}'

    def test_writes_the_default_in_camel_case_and_the_rules_as_given(self) -> None:
        line = session_lines.create_line(
            {"row_height": 20, "font": {"name": "游ゴシック", "size": 11}},
            {"targets": ["excel >= 2016"], "failOn": "warn"},
        )
        expected = (
            '{"op":"create","default":{"rowHeight":20,"font":{"name":"游ゴシック","size":11}},'
            '"rules":{"targets":["excel >= 2016"],"failOn":"warn"}}'
        )
        assert line == expected.encode()

    def test_writes_a_default_that_is_not_a_dict_as_it_is_for_the_engine_to_refuse(self) -> None:
        line = session_lines.create_line([{"a_b": 1}], {})
        assert line == b'{"op":"create","default":[{"aB":1}]}'

    def test_writes_an_empty_default_but_no_default_that_is_none(self) -> None:
        assert session_lines.create_line({}, {}) == b'{"op":"create","default":{}}'

    def test_raises_type_error_for_a_default_json_cannot_write(self) -> None:
        with pytest.raises(TypeError, match="not JSON serializable"):
            session_lines.create_line({"font": object()}, {})


class TestOpenLine:
    def test_is_the_op_alone_without_rules(self) -> None:
        assert session_lines.open_line({}) == b'{"op":"open"}'

    def test_holds_the_rules(self) -> None:
        assert session_lines.open_line({"parts": {"allow": ["macro"]}}) == (
            b'{"op":"open","rules":{"parts":{"allow":["macro"]}}}'
        )


class TestSaveLine:
    def test_is_the_op_alone_without_a_date(self) -> None:
        assert session_lines.save_line() == b'{"op":"save"}'

    def test_holds_the_dates_that_are_given(self) -> None:
        created = datetime(2026, 12, 15, 1, 2, 3, tzinfo=UTC)
        assert session_lines.save_line(created=created) == (
            b'{"op":"save","properties":{"created":"2026-12-15T01:02:03Z"}}'
        )
        assert session_lines.save_line(modified="2026-12-16") == (
            b'{"op":"save","properties":{"modified":"2026-12-16"}}'
        )
        assert session_lines.save_line(created=created, modified=created) == (
            b'{"op":"save","properties":{"created":"2026-12-15T01:02:03Z",'
            b'"modified":"2026-12-15T01:02:03Z"}}'
        )

    @pytest.mark.parametrize(
        ("moment", "written"),
        [
            (datetime(2026, 12, 15, 9, 0, tzinfo=PLUS_9), "2026-12-15T00:00:00Z"),
            (datetime(2026, 12, 15, 0, 0, tzinfo=MINUS_5), "2026-12-15T05:00:00Z"),
            (datetime(2026, 1, 1, 0, 30, tzinfo=PLUS_1), "2025-12-31T23:30:00Z"),
            (datetime(2026, 12, 15, 0, 0, 0, 999999, tzinfo=UTC), "2026-12-15T00:00:00Z"),
            (datetime(1, 2, 3, 4, 5, 6, tzinfo=UTC), "0001-02-03T04:05:06Z"),
        ],
    )
    def test_writes_an_aware_datetime_in_utc_to_the_second(
        self, moment: datetime, written: str
    ) -> None:
        assert session_lines.save_line(modified=moment) == (
            f'{{"op":"save","properties":{{"modified":"{written}"}}}}'.encode()
        )

    @pytest.mark.parametrize(
        ("moment", "written"),
        [
            (datetime(1, 1, 1, 9, tzinfo=PLUS_9), "0001-01-01T00:00:00Z"),
            (datetime(9999, 12, 31, 18, 59, 59, 999999, tzinfo=MINUS_5), "9999-12-31T23:59:59Z"),
        ],
    )
    def test_writes_the_first_and_the_last_moment_of_the_years_1_to_9999_in_utc(
        self, moment: datetime, written: str
    ) -> None:
        assert (
            session_lines.save_line(created=moment, modified=moment)
            == (
                f'{{"op":"save","properties":{{"created":"{written}","modified":"{written}"}}}}'
            ).encode()
        )

    @pytest.mark.parametrize(
        "moment",
        [
            datetime(1, 1, 1, 8, 59, 59, 999999, tzinfo=PLUS_9),
            datetime(9999, 12, 31, 19, tzinfo=MINUS_5),
        ],
    )
    def test_raises_value_error_for_a_year_outside_1_to_9999_in_utc_naming_the_date(
        self, moment: datetime
    ) -> None:
        for name in ("created", "modified"):
            with pytest.raises(ValueError, match=r"in a year outside") as error:
                session_lines.save_line(**{name: moment})
            assert str(error.value) == f"{name}: is in a year outside 1 to 9999 in UTC"
            assert error.value.__cause__ is None
            assert error.value.__suppress_context__

    def test_raises_the_overflow_error_of_a_time_zone_that_raises_it_as_it_is(self) -> None:
        class Overflowing(tzinfo):
            def utcoffset(self, _: datetime | None) -> timedelta | None:
                raise OverflowError("mine")

            def dst(self, _: datetime | None) -> timedelta | None:
                return None

            def tzname(self, _: datetime | None) -> str | None:
                return None

        with pytest.raises(OverflowError, match="mine"):
            session_lines.save_line(created=datetime(2026, 12, 15, tzinfo=Overflowing()))

    def test_raises_another_error_of_a_time_zone_in_the_conversion_as_it_is(self) -> None:
        class FailsTheSecondTime(tzinfo):
            calls = 0

            def utcoffset(self, _: datetime | None) -> timedelta | None:
                self.calls += 1
                if self.calls > 1:
                    raise ValueError("mine")
                return timedelta(0)

            def dst(self, _: datetime | None) -> timedelta | None:
                return None

            def tzname(self, _: datetime | None) -> str | None:
                return None

        with pytest.raises(ValueError, match=r"\Amine\Z"):
            session_lines.save_line(created=datetime(2026, 12, 15, tzinfo=FailsTheSecondTime()))

    def test_raises_value_error_for_a_naive_datetime_naming_the_date(self) -> None:
        naive = datetime(2026, 12, 15)
        message = r"%s: is a naive datetime, which has no time zone; give an aware one"
        with pytest.raises(ValueError, match=message % "created"):
            session_lines.save_line(created=naive)
        with pytest.raises(ValueError, match=message % "modified"):
            session_lines.save_line(modified=naive)

    @pytest.mark.parametrize("value", [date(2026, 12, 15), 1, 1.5, b"2026", ["x"]])
    def test_raises_type_error_for_what_is_neither_a_datetime_nor_a_str(self, value: Any) -> None:
        with pytest.raises(TypeError, match=r"created: is a datetime or a str, not"):
            session_lines.save_line(created=value)
        with pytest.raises(TypeError, match=r"modified: is a datetime or a str, not"):
            session_lines.save_line(modified=value)
