"""Writes workbooks through the C ABI: a session that creates a workbook or
opens one, takes the ops the caller writes in a ``build`` function, and saves
it, under the host's policy and the rules of the caller.
"""

from __future__ import annotations

import inspect
import os
from typing import TYPE_CHECKING, Any, cast

from xlsx_graft import quoted, report_errors, session_lines, status_diagnostic, write_report
from xlsx_graft.errors import Error
from xlsx_graft.library import Library
from xlsx_graft.policy import camelized, checked, rules
from xlsx_graft.result import Result
from xlsx_graft.verify_call import VerifyCall
from xlsx_graft.write_call import WriteCall
from xlsx_graft.write_handle import WriteHandle, line_bytes_within
from xlsx_graft.write_output import WriteOutput
from xlsx_graft.write_session import WriteSession

if TYPE_CHECKING:
    from collections.abc import Callable, Mapping, Sequence
    from datetime import datetime

    StrOrBytesPath = str | bytes | os.PathLike[str] | os.PathLike[bytes]


class Writer:
    """Writes workbooks under the host's policy (given to the constructor,
    which has the engine check it) and the rules of the caller (given to each
    call).

    A writer does not change once it is made, so one may be shared by any
    number of threads, each making sessions of its own.

    Example::

        import sys
        from datetime import datetime, timezone

        def build(book):
            book.add_sheet("Sheet1")
            book.rows("Sheet1", [["a", 1]])

        writer = xlsx_graft.Writer()
        created = datetime(2026, 12, 15, tzinfo=timezone.utc)
        result = writer.create("out.xlsx", build, created=created)
        for d in result.diagnostics:
            print(f"{d.severity} {d.code}: {d.message}", file=sys.stderr)
        if result.error:
            print(result.error.message, file=sys.stderr)
    """

    def __init__(
        self, policy: Mapping[str, Any] | None = None, *, library: str | None = None
    ) -> None:
        """``policy`` is the host's policy, as for :class:`~xlsx_graft.Verifier`.
        It is copied as JSON now: changing ``policy`` after changes nothing.

        ``library`` is the engine library's path, used when
        ``XLSX_GRAFT_LIBRARY`` is not set.

        Raises :class:`~xlsx_graft.PolicyInvalidError` when the engine does
        not take the policy, :class:`~xlsx_graft.LibraryNotFoundError` when
        no engine library is found, ``TypeError`` for a policy that is not a
        mapping or holds a value JSON cannot write, ``ValueError`` for a
        NaN, an infinity, or a string (a key or a value) of the policy
        holding a lone surrogate, and ``RecursionError`` for dicts and lists
        nested past Python's recursion limit.
        """
        found = Library.open(path=library)
        self._call = WriteCall(found)
        self._options = f'{{"policy":{checked(VerifyCall(found), policy)}}}'.encode()
        # The engine has checked the policy, maxOpsLineBytes included.
        maximum = None if policy is None else camelized(policy).get("maxOpsLineBytes")
        self._line_bytes = line_bytes_within(maximum)

    def create(
        self,
        output: StrOrBytesPath,
        build: Callable[[WriteSession], None],
        /,
        *,
        default: Mapping[str, Any] | None = None,
        created: datetime | str | None = None,
        modified: datetime | str | None = None,
        targets: Sequence[str] | None = None,
        best_effort: Sequence[str] | None = None,
        allow_functions: Sequence[str] | None = None,
        allow_parts: Sequence[str] | None = None,
        fail_on: str | None = None,
    ) -> Result[WriteOutput]:
        """Creates a workbook from the engine's built-in blank one, calls
        ``build(session)`` to write the ops, and saves it to the file at
        ``output``, replaced whole or not at all.

        How ``build`` ends decides whether the session is saved. When it
        returns (also from the middle of it with ``return``), the session is
        saved: its last op is ``save``, made from ``created`` and
        ``modified``. When it
        raises (a ``BaseException``, such as ``KeyboardInterrupt``), nothing
        is saved, and the exception is the caller's. When it returns a
        coroutine, a generator, an async generator or another awaitable,
        nothing is saved and ``TypeError`` is raised: ``build`` is called as
        a plain function, so the body of the coroutine or generator it
        returns is not executed. When it returns after it caught an exception
        that interrupted the session (a ``KeyboardInterrupt``), nothing is
        saved and :class:`~xlsx_graft.SessionInterruptedError` is raised.

        ``default`` is the ``default`` of the ``create`` op
        (``{"font": {"name": "Yu Gothic", "size": 11}, "row_height": 20}``);
        its keys are snake_case or camelCase, and its values are not changed.
        ``created`` and ``modified`` are the workbook's dates: an aware
        ``datetime`` is written in UTC to the second (anything finer is cut
        off), a ``str`` as it is. ``targets``, ``best_effort``,
        ``allow_functions``, ``allow_parts`` and ``fail_on`` are the rules, as
        for :meth:`Verifier.verify <xlsx_graft.Verifier.verify>`.

        The result is successful when the engine's ``ok`` is true; its
        diagnostics are the engine's. It fails with ``error`` set when the
        session's handle could not be made (``io``, and ``build`` is not
        called) or the host or the engine failed, and without when an op was
        not valid or the workbook did not verify: then no file is written and
        the diagnostics say why. Its value is a :class:`WriteOutput
        <xlsx_graft.WriteOutput>`, also for a failure, whose ``workbook`` is
        ``None`` for a session that wrote a file; the value is ``None`` only
        when the handle could not be made, the finish of the session returned
        a status other than ``XLSX_GRAFT_OK``, or the package could not read
        the engine's result.

        Raises ``TypeError`` for a ``build`` that is not callable or returns
        pending work, for a date that is neither a ``datetime`` nor a ``str``,
        and for a value JSON cannot write; ``ValueError`` for an ``output``
        that is not UTF-8 (the engine takes no other path, and the package
        cannot read the output file and send its bytes as :class:`Verifier
        <xlsx_graft.Verifier>` does for an input, since the output is a file
        to be written), a naive ``datetime``, a ``datetime`` whose year in UTC
        is outside 1 to 9999,
        and a NaN, an infinity or a lone surrogate in a value;
        :class:`~xlsx_graft.SessionInterruptedError` when ``build`` caught an
        exception that came while the session held or sent an op, and then
        returned; and
        :class:`~xlsx_graft.Error` when the engine refuses the call with
        ``XLSX_GRAFT_ERR_INVALID_ARG``, a bug of the package.
        """
        _callable(build)
        given = rules(targets, best_effort, allow_functions, allow_parts, fail_on)
        first = session_lines.create_line(default, given)
        save = session_lines.save_line(created=created, modified=modified)
        return self._session("path", b"", _utf8(output, "output"), first, save, build)

    def create_bytes(
        self,
        build: Callable[[WriteSession], None],
        /,
        *,
        default: Mapping[str, Any] | None = None,
        created: datetime | str | None = None,
        modified: datetime | str | None = None,
        targets: Sequence[str] | None = None,
        best_effort: Sequence[str] | None = None,
        allow_functions: Sequence[str] | None = None,
        allow_parts: Sequence[str] | None = None,
        fail_on: str | None = None,
    ) -> Result[WriteOutput]:
        """As :meth:`create`, the workbook being returned in memory: the
        ``workbook`` of the value of the result is its bytes.
        """
        _callable(build)
        given = rules(targets, best_effort, allow_functions, allow_parts, fail_on)
        first = session_lines.create_line(default, given)
        save = session_lines.save_line(created=created, modified=modified)
        return self._session("bytes", b"", b"", first, save, build)

    def open(
        self,
        path: StrOrBytesPath,
        output: StrOrBytesPath,
        build: Callable[[WriteSession], None],
        /,
        *,
        modified: datetime | str | None = None,
        targets: Sequence[str] | None = None,
        best_effort: Sequence[str] | None = None,
        allow_functions: Sequence[str] | None = None,
        allow_parts: Sequence[str] | None = None,
        fail_on: str | None = None,
    ) -> Result[WriteOutput]:
        """Opens the workbook at ``path``, calls ``build(session)`` to write
        the ops and saves it to the file at ``output``, as :meth:`create`
        does. The workbook keeps its created date; ``modified`` sets its
        modified date. There is no ``created``: passing one raises
        ``TypeError``.

        A file that cannot be read is an ``io`` ``error`` of the result, and
        ``build`` is called all the same: the session reads the input itself.

        Raises as :meth:`create`, and ``ValueError`` for a ``path`` that is
        not UTF-8.
        """
        _callable(build)
        given = rules(targets, best_effort, allow_functions, allow_parts, fail_on)
        first = session_lines.open_line(given)
        save = session_lines.save_line(modified=modified)
        source = _utf8(path, "input")
        return self._session("path", source, _utf8(output, "output"), first, save, build)

    def open_bytes(
        self,
        data: bytes | bytearray | memoryview,
        build: Callable[[WriteSession], None],
        /,
        *,
        modified: datetime | str | None = None,
        targets: Sequence[str] | None = None,
        best_effort: Sequence[str] | None = None,
        allow_functions: Sequence[str] | None = None,
        allow_parts: Sequence[str] | None = None,
        fail_on: str | None = None,
    ) -> Result[WriteOutput]:
        """As :meth:`open`, the workbook being the bytes of ``data``, copied
        now (changing ``data`` during the call changes nothing), and the
        workbook written being returned in memory, as :meth:`create_bytes`
        does.

        Raises ``TypeError`` for what is not bytes-like (anything
        ``memoryview`` takes is read), and as :meth:`create`.
        """
        _callable(build)
        given = rules(targets, best_effort, allow_functions, allow_parts, fail_on)
        first = session_lines.open_line(given)
        save = session_lines.save_line(modified=modified)
        copy = memoryview(data).tobytes()
        return self._session("bytes", copy, b"", first, save, build)

    # The c_void_p that holds the handle exists before the library writes the
    # handle into it (as Book's does), and the handle is closed in ``finally``
    # however the session ends, so an exception, a KeyboardInterrupt included,
    # never leaves one open. A close before finish saves nothing.
    def _session(
        self,
        how: str,
        source: bytes,
        output: bytes,
        first: bytes,
        save: bytes,
        build: Callable[[WriteSession], None],
    ) -> Result[WriteOutput]:
        handle = WriteHandle(self._call, first, line_bytes=self._line_bytes)
        try:
            status = handle.start(how, source, output, self._options)
            if status != status_diagnostic.OK:
                return self._refused(status)
            # cast: mypy refuses to use the value of a function that is
            # typed to return None, and the return value of build is read.
            returned = cast("Callable[[WriteSession], object]", build)(WriteSession(handle))
            _not_pending(returned)
            return write_report.call(*handle.finish(save), handle)
        finally:
            handle.close()

    # The engine did not make the handle. Read the host's reason at once: it is
    # kept per thread, and the next failing call on the same thread replaces
    # it.
    def _refused(self, status: int) -> Result[WriteOutput]:
        if status == status_diagnostic.INVALID_ARG:
            raise Error(report_errors.bug(status))
        message, detail = None, None
        if status == status_diagnostic.IO:
            message, detail = self._call.error_message(), self._call.error_detail()
        return Result.failure((), status_diagnostic.call(status, message, detail))


def _callable(build: object) -> None:
    if not callable(build):
        message = f"build: is a function to call with the session, not {type(build).__name__}"
        raise TypeError(message)


# build is called as a plain function: the body of a coroutine, a generator or
# an awaitable it returns is not executed, and the session would be saved
# without what that body writes. A coroutine is closed so Python does not warn
# that it was never awaited.
def _not_pending(returned: object) -> None:
    if inspect.iscoroutine(returned):
        returned.close()
        raise _pending("coroutine")
    if inspect.isgenerator(returned):
        returned.close()
        raise _pending("generator")
    if inspect.isasyncgen(returned):
        raise _pending("async generator")
    if inspect.isawaitable(returned):
        raise _pending("awaitable")


def _pending(kind: str) -> TypeError:
    message = (
        f"build: returned a {kind}, whose body is not executed; "
        "build is called as a plain function and must do its writing before it returns"
    )
    return TypeError(message)


def _utf8(path: StrOrBytesPath, what: str) -> bytes:
    encoded = os.fsencode(path)
    try:
        encoded.decode("utf-8")
    except UnicodeDecodeError:
        shown = quoted.of(repr(path))
        message = f"{what}: {shown} is not UTF-8, which the engine needs for a path"
        raise ValueError(message) from None
    return encoded
