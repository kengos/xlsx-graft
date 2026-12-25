"""What this package raises.

A call into the engine never raises; it returns a :class:`~xlsx_graft.Result`.
What raises is a setup that cannot reach the engine, a policy the engine does
not take (given to :class:`~xlsx_graft.Verifier` or :class:`~xlsx_graft.Writer`
when it is made), a book used outside its ``with`` block, a
:class:`~xlsx_graft.WriteSession` used after its ``build`` function returned, or
one an exception interrupted. A call made wrongly raises Python's own
``TypeError`` or ``ValueError``.
"""

from __future__ import annotations

from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from xlsx_graft.diagnostic import Diagnostic


class Error(Exception):
    """The root of what this package raises."""


class LibraryNotFoundError(Error):
    """No engine library could be found or loaded.

    A configuration mistake, not a failed call, so it is raised rather than
    returned as a :class:`~xlsx_graft.Result`.
    """


class ClosedError(Error, ValueError):
    """A :class:`~xlsx_graft.Book` or its sheets used outside the book's
    ``with`` block: before it opened the book, or after it closed it; or a
    :class:`~xlsx_graft.WriteSession` used after the ``build`` function that
    was given it returned. A ``ValueError`` too, as an I/O operation on a
    closed file is.
    """


class SessionInterruptedError(Error):
    """An exception (a ``KeyboardInterrupt``, or one a signal handler raised)
    interrupted a :class:`~xlsx_graft.WriteSession` while it held or sent an op,
    and ``build`` caught it. The package cannot tell whether the engine took the
    op, so the session saves nothing: each op after that raises this, and so
    does the :class:`~xlsx_graft.Writer`'s call when ``build`` returns. Running
    the whole write again is safe. ``__cause__`` is the exception that
    interrupted the session.
    """


class PolicyInvalidError(Error, ValueError):
    """The engine does not take the policy given to
    :class:`~xlsx_graft.Verifier` or :class:`~xlsx_graft.Writer`. A
    ``ValueError`` too: the caller's policy is a value that is wrong.

    ``diagnostics`` says what is wrong, a ``policy_invalid`` diagnostic for
    each key. It is also raised when the check of the policy itself failed
    (``panic``, ``null_arg``, ``unknown_status``,
    ``diagnostics_unreadable``): the first of
    ``diagnostics`` is then that error, before any ``policy_invalid``
    diagnostic.
    """

    def __init__(self, diagnostics: tuple[Diagnostic, ...]) -> None:
        messages = "; ".join(diagnostic.message for diagnostic in diagnostics)
        super().__init__(f"the policy is not valid: {messages}")
        self.diagnostics = diagnostics
