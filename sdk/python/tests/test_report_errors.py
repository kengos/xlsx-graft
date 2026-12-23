from __future__ import annotations

from xlsx_graft import Diagnostic, Result, report_errors


def test_bug_names_the_status_the_engine_refused_a_call_with() -> None:
    assert report_errors.bug(4) == (
        "the engine refused a call this package built (status 4): a bug of the package"
    )


def test_unreadable_is_a_failure_with_diagnostics_unreadable_and_no_value_or_diagnostics() -> None:
    assert report_errors.unreadable(KeyError("ok")) == Result(
        success=False,
        value=None,
        diagnostics=(),
        error=Diagnostic(
            code="diagnostics_unreadable",
            severity="error",
            message="the engine's result could not be read: 'ok'",
        ),
    )
