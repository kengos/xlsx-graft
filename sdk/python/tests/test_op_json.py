from __future__ import annotations

import pytest

from xlsx_graft import op_json


def test_writes_compact_json_in_utf8_keeping_the_order_of_the_keys() -> None:
    assert op_json.line({"op": "addSheet", "name": "売上", "at": [1, 2.5, None, True]}) == (
        '{"op":"addSheet","name":"売上","at":[1,2.5,null,true]}'.encode()
    )


def test_writes_a_character_outside_ascii_as_itself_not_as_an_escape() -> None:
    assert op_json.line("\U0001f600") == b'"\xf0\x9f\x98\x80"'


def test_raises_type_error_for_a_value_json_cannot_write() -> None:
    with pytest.raises(TypeError, match="not JSON serializable"):
        op_json.line({"v": object()})


@pytest.mark.parametrize("value", [float("nan"), float("inf"), float("-inf")])
def test_raises_value_error_for_a_nan_or_an_infinity(value: float) -> None:
    with pytest.raises(ValueError, match="not JSON compliant"):
        op_json.line({"v": value})


def test_raises_value_error_naming_the_lone_surrogate_of_a_key_or_a_value() -> None:
    message = r"the op holds a lone surrogate \(U\+%s\), which UTF-8 cannot encode"
    with pytest.raises(ValueError, match=message % "D800"):
        op_json.line({"v": "a\ud800"})
    with pytest.raises(ValueError, match=message % "DC00"):
        op_json.line({"a\udc00": 1})
