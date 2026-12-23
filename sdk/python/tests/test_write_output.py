from __future__ import annotations

import dataclasses

import pytest

from xlsx_graft import Diagnostic
from xlsx_graft.write_output import (
    WriteOutput,
    WriteOutputSheet,
    WriteOutputStop,
    WriteOutputStylesPart,
)


def output(**attrs: object) -> WriteOutput:
    given: dict[str, object] = {
        "workbook": b"PK-bytes",
        "sheets": (
            WriteOutputSheet(name="Data", added=True, first_row=1, last_row=5, rows_op=None),
        ),
        "styles_part": WriteOutputStylesPart(cell_formats=3, cell_formats_added=2),
        "carried_diagnostics": (),
        "stop": WriteOutputStop(call=1, item=None),
    }
    given.update(attrs)
    return WriteOutput(**given)  # type: ignore[arg-type]


def test_repr_shows_the_workbook_as_its_length_in_bytes_only() -> None:
    assert repr(output()) == (
        "WriteOutput(workbook=<8 bytes>, "
        "sheets=(WriteOutputSheet(name='Data', added=True, first_row=1, last_row=5, "
        "rows_op=None),), "
        "styles_part=WriteOutputStylesPart(cell_formats=3, cell_formats_added=2), "
        "carried_diagnostics=(), stop=WriteOutputStop(call=1, item=None))"
    )


def test_repr_shows_a_workbook_that_is_none_as_none() -> None:
    assert repr(output(workbook=None, sheets=(), styles_part=None, stop=None)) == (
        "WriteOutput(workbook=None, sheets=(), styles_part=None, carried_diagnostics=(), stop=None)"
    )


def test_str_is_the_repr() -> None:
    assert str(output()) == repr(output())


def test_is_equal_to_an_output_with_every_attribute_equal_and_has_the_same_hash() -> None:
    assert output() == output()
    assert hash(output()) == hash(output())


@pytest.mark.parametrize(
    "changed",
    [
        {"workbook": b"PK-other"},
        {"sheets": ()},
        {"styles_part": None},
        {"carried_diagnostics": (Diagnostic(code="c", severity="warn", message="m"),)},
        {"stop": WriteOutputStop(call=2, item=None)},
        {"stop": None},
    ],
)
def test_is_not_equal_to_an_output_with_one_attribute_different(
    changed: dict[str, object],
) -> None:
    assert output() != output(**changed)


def test_cannot_be_assigned_to() -> None:
    with pytest.raises(dataclasses.FrozenInstanceError):
        output().stop = None  # type: ignore[misc]
