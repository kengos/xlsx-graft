"""One write session's handle. The handle holds the lines of the session until
64 KiB are held, sends them to the engine in one chunk, and records whether the
engine has ended the session. The handle keeps the number of the call that
wrote each line it holds and, for a line of an op that holds rows, which element
of the rows its first row is; after the engine ended the session it keeps both
for each line of the chunk the engine ended it in, so the memory the handle
uses does not grow with the number of lines sent.

Only :class:`~xlsx_graft.writer.Writer` closes the handle; the
:class:`~xlsx_graft.WriteSession` the caller gets can only pass lines to the
handle.
"""

from __future__ import annotations

import threading
from typing import TYPE_CHECKING, TypeVar

from xlsx_graft import status_diagnostic
from xlsx_graft.capi import HANDLE
from xlsx_graft.errors import ClosedError, SessionInterruptedError

if TYPE_CHECKING:
    from collections.abc import Callable

    from xlsx_graft.write_call import WriteCall

T = TypeVar("T")

_CHUNK_BYTES = 64 << 10
_CLOSED = "the write session has ended"
_INTERRUPTED = (
    "an exception interrupted the write session while it held or sent an op, "
    "so nothing is saved; run the whole write again"
)
_REENTERED = (
    "the write session is in the middle of a call on this thread; do not write in a signal handler"
)


def line_bytes_within(maximum: int | None) -> int:
    """The most bytes the package puts in a line of a row method's op: 64 KiB,
    or ``maximum``, the policy's ``maxOpsLineBytes``, when it is smaller
    (``None`` when the policy sets none). Not the engine's limit, which is the
    policy's value or 1 MiB. A row that alone makes a line longer than this is
    a line of its own.
    """
    return _CHUNK_BYTES if maximum is None else min(_CHUNK_BYTES, maximum)


class WriteHandle:
    """The handle of one write session.

    Every method that calls the library or changes what the handle holds
    runs under the handle's own lock: ctypes releases the GIL during a call
    into the library, and the library takes no two calls on one handle at once
    (nor a call on a handle that was closed meanwhile), so the library gets
    the calls on one handle one at a time, even when two threads use the
    session. The lock is reentrant, since a signal handler runs on the main
    thread in the middle of whatever the thread runs, a call that holds the lock
    included: a lock that is not would make the handler wait forever. A call that
    comes in the middle of another one this way raises ``RuntimeError``. When the
    handler catches it, the other call goes on; when it does not, the error
    leaves the other call as any exception does.

    An exception a signal handler raises (a ``KeyboardInterrupt``) can come
    between a send and the emptying of the lines held, and the handle cannot
    tell then whether the engine took the lines. The handle never sends them
    again: once an exception has left :meth:`line`, :meth:`ended` or
    :attr:`stopped` while it held or sent lines, :meth:`line`, :meth:`ended`
    and :meth:`finish` raise
    :class:`~xlsx_graft.SessionInterruptedError`.

    :meth:`number_at` and :meth:`first_item_at` only read what
    :meth:`_flush` kept when the engine ended the session, and are called after
    :meth:`finish`.
    """

    def __init__(self, call: WriteCall, first: bytes, *, line_bytes: int = _CHUNK_BYTES) -> None:
        """``first`` is the ``create`` or ``open`` line, without a line break.
        The ``c_void_p`` that holds the handle is made here, before
        :meth:`start` writes the handle into it, so an exception after the
        library wrote the handle still finds it to close. ``line_bytes`` is the
        most bytes a line of an op that holds rows may have.
        """
        self._call = call
        self._line_bytes = line_bytes
        self._address = HANDLE()
        self._lock = threading.RLock()
        self._buffer = bytearray()
        self._numbers: list[int | None] = []
        self._first_items: list[int | None] = []
        # How many lines the engine took, and the call numbers and first items
        # of the lines of the chunk the engine ended the session in.
        self._sent = 0
        self._ended_numbers: list[int | None] = []
        self._ended_first_items: list[int | None] = []
        self._stopped = False
        self._finished = False
        self._closed = False
        # Whether _run runs a body, which stays True when an exception left it;
        # and that exception.
        self._running = False
        self._interrupt: BaseException | None = None
        self._calls = 0
        self._hold(first, None)

    @property
    def line_bytes(self) -> int:
        """The most bytes a line of an op that holds rows may have; the caller
        splits the rows into lines of at most this many bytes, except that a
        row which alone makes a longer line is a line of its own.
        """
        return self._line_bytes

    def start(self, how: str, source: bytes, output: bytes, options: bytes) -> int:
        """Makes the library's handle, as :meth:`WriteCall.make` does, and
        returns its status. The handle is kept only for ``XLSX_GRAFT_OK``, the
        only status that writes it (a panic may have written half of it).
        """
        with self._lock:
            status = self._call.make(how, source, output, options, self._address)
            if status != status_diagnostic.OK:
                self._address.value = None
            return status

    def line(self, json: bytes, number: int | None = None, first_item: int | None = None) -> None:
        """Holds a line, and sends the lines held when they are 64 KiB or
        more. Does nothing when the engine has ended the session.

        ``json`` is a line without a line break, ``number`` the number of the
        call that wrote it, and ``first_item``, for a line of an op that holds
        rows, the number (from 0) of the element of the call's rows that is the
        line's first row.

        Raises :class:`~xlsx_graft.ClosedError` once :meth:`finish` was called
        or the handle is closed, :class:`~xlsx_graft.SessionInterruptedError`
        once an exception has left a method while it held or sent lines, and
        ``RuntimeError`` in the middle of another call on the same thread.
        """

        def hold_and_send() -> None:
            if self._stopped:
                return
            self._hold(json, number, first_item)
            if len(self._buffer) >= _CHUNK_BYTES:
                self._flush()

        self._run(hold_and_send)

    def ended(self) -> bool:
        """Whether the engine has ended the session. Sends the lines held
        first.

        Raises as :meth:`line`.
        """

        def send() -> bool:
            self._flush()
            return self._stopped

        return self._run(send)

    @property
    def stopped(self) -> bool:
        """As :meth:`ended`, but ``True``, with nothing sent, where
        :meth:`ended` raises :class:`~xlsx_graft.SessionInterruptedError`, so
        that a ``build`` that reads this in a ``finally`` while an exception
        leaves ``build`` still raises that exception.
        """
        try:
            return self.ended()
        except SessionInterruptedError:
            return True

    def next_number(self) -> int:
        """The number of the next call of the ``build`` function's op methods,
        counted from 0, and counts it. Every call takes a number, one that
        raises included. Does not raise :class:`~xlsx_graft.ClosedError` after
        :meth:`finish` was called or the handle is closed (once ``build`` has
        returned); :meth:`line`, which the op method calls next with the line
        it wrote, raises :class:`~xlsx_graft.ClosedError`.
        """
        with self._lock:
            number = self._calls
            self._calls += 1
            return number

    def number_at(self, line: int) -> int | None:
        """The number of the call that wrote ``line``, a line number the
        engine's diagnostic gives (from 1, the ``create`` or ``open`` line
        being 1), when it is a line of the chunk the engine ended the session
        in and a call wrote it; ``None`` for any other line.
        """
        return self._ended_at(self._ended_numbers, line)

    def first_item_at(self, line: int) -> int | None:
        """For ``line`` (as for :meth:`number_at`) of an op that holds rows in
        the chunk the engine ended the session in, the number (from 0) of the
        element of the call's rows that is the line's first row; ``None`` for
        any other line.
        """
        return self._ended_at(self._ended_first_items, line)

    def finish(self, save: bytes) -> tuple[int, bytes, bytes | None]:
        """Sends the ``save`` line and what is held, and ends the session's
        lines. Once this method has started, :meth:`line`, :meth:`ended` and
        :attr:`stopped` raise :class:`~xlsx_graft.ClosedError`; a call of them on
        another thread waits until this method returns, then raises.

        Returns the status, the result's JSON and the workbook's bytes
        (``None`` for a session that wrote a file), or the status of the
        first call that was not OK, an empty ``bytes`` and ``None``. A session
        the engine ended before gets no ``save`` line.

        Raises :class:`~xlsx_graft.ClosedError` when :meth:`finish` was
        already called or the handle is closed, and
        :class:`~xlsx_graft.SessionInterruptedError` as :meth:`line`: nothing is
        saved.
        """

        def save_and_finish() -> tuple[int, bytes, bytes | None]:
            self._finished = True
            if not self._stopped:
                self._hold(save, None)
            self._flush()
            status = self._call.finish(self._address)
            if status != status_diagnostic.OK:
                return status, b"", None
            status, data = self._call.result(self._address)
            if status != status_diagnostic.OK:
                return status, b"", None
            status, workbook = self._call.workbook(self._address)
            if status != status_diagnostic.OK:
                return status, b"", None
            return status, data, workbook

        return self._run(save_and_finish)

    def close(self) -> None:
        """Closes the handle; one closed before :meth:`finish` saves nothing.
        Does nothing when already closed or when no handle was made.
        """
        with self._lock:
            if self._closed:
                return
            self._closed = True
            address = self._address.value
            # The c_void_p is emptied before the call, so an interrupt that
            # comes in between leaves the handle unclosed and never closes it
            # twice.
            self._address.value = None
            if address is not None:
                self._call.close(HANDLE(address))

    def _run(self, body: Callable[[], T]) -> T:
        """Runs ``body``, which changes what the handle holds or calls the
        library, under the lock. An exception that leaves ``body`` leaves
        ``_running`` true, so that no later body runs.
        """
        with self._lock:
            if self._closed or self._finished:
                raise ClosedError(_CLOSED)
            if self._interrupt is not None:
                raise SessionInterruptedError(_INTERRUPTED) from self._interrupt
            if self._running:
                raise RuntimeError(_REENTERED)
            try:
                self._running = True
                value = body()
                self._running = False
                return value
            except BaseException as error:
                self._interrupt = error
                raise

    def _hold(self, json: bytes, number: int | None, first_item: int | None = None) -> None:
        self._buffer += json + b"\n"
        self._numbers.append(number)
        self._first_items.append(first_item)

    def _ended_at(self, kept: list[int | None], line: int) -> int | None:
        index = line - self._sent - 1
        return kept[index] if 0 <= index < len(kept) else None

    # Sends the lines held, if any. A status other than OK (the engine ended
    # the session, or panicked) means no more is sent; the call numbers and
    # first items of the lines of this chunk are kept.
    def _flush(self) -> None:
        if not self._buffer:
            return
        status = self._call.send(self._address, bytes(self._buffer))
        if status == status_diagnostic.OK:
            self._sent += len(self._numbers)
        else:
            self._stopped = True
            self._ended_numbers = self._numbers
            self._ended_first_items = self._first_items
        self._buffer = bytearray()
        self._numbers = []
        self._first_items = []
