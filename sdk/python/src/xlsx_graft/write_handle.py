"""One write session's handle. The handle holds the lines of the session until
64 KiB are held, sends them to the engine in one chunk, and records whether the
engine has ended the session. The handle keeps the number of the call that
wrote each line it holds and, after the engine ended the session, the number
for each line of the chunk the engine ended it in, so the memory the handle
uses does not grow with the number of lines sent.

Only :class:`~xlsx_graft.writer.Writer` closes the handle; the
:class:`~xlsx_graft.WriteSession` the caller gets can only pass lines to the
handle.
"""

from __future__ import annotations

import threading
from typing import TYPE_CHECKING

from xlsx_graft import status_diagnostic
from xlsx_graft.capi import HANDLE
from xlsx_graft.errors import ClosedError

if TYPE_CHECKING:
    from xlsx_graft.write_call import WriteCall

_CHUNK_BYTES = 64 << 10
_CLOSED = "the write session has ended"


class WriteHandle:
    """The handle of one write session.

    Every method that calls the library or changes what the handle holds
    runs under the handle's own lock: ctypes releases the GIL during a call
    into the library, and the library takes no two calls on one handle at once
    (nor a call on a handle that was closed meanwhile), so the library gets
    the calls on one handle one at a time, even when two threads use the
    session. :meth:`number_at` only reads the call numbers that :meth:`_flush`
    kept when the engine ended the session, and is called after
    :meth:`finish`.
    """

    def __init__(self, call: WriteCall, first: bytes) -> None:
        """``first`` is the ``create`` or ``open`` line, without a line break.
        The ``c_void_p`` that holds the handle is made here, before
        :meth:`start` writes the handle into it, so an exception after the
        library wrote the handle still finds it to close.
        """
        self._call = call
        self._address = HANDLE()
        self._lock = threading.Lock()
        self._buffer = bytearray()
        self._numbers: list[int | None] = []
        # How many lines the engine took, and the call numbers of the lines
        # of the chunk the engine ended the session in.
        self._sent = 0
        self._ended_numbers: list[int | None] = []
        self._stopped = False
        self._closed = False
        self._calls = 0
        self._hold(first, None)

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

    def line(self, json: bytes, number: int | None = None) -> None:
        """Holds a line, and sends the lines held when they are 64 KiB or
        more. Does nothing when the engine has ended the session.

        ``json`` is a line without a line break and ``number`` the number of
        the call that wrote it.

        Raises :class:`~xlsx_graft.ClosedError` once closed.
        """
        with self._lock:
            self._check_open()
            if self._stopped:
                return
            self._hold(json, number)
            if len(self._buffer) >= _CHUNK_BYTES:
                self._flush()

    @property
    def stopped(self) -> bool:
        """Whether the engine has ended the session. Sends the lines held
        first.

        Raises :class:`~xlsx_graft.ClosedError` once closed.
        """
        with self._lock:
            self._check_open()
            self._flush()
            return self._stopped

    def next_number(self) -> int:
        """The number of the next call of the ``build`` function's op methods,
        counted from 0, and counts it. Every call takes a number, one that
        raises included. Does not raise :class:`~xlsx_graft.ClosedError` after
        the handle is closed (once ``build`` has returned);
        :meth:`line`, which the op method calls next with the line it wrote,
        raises :class:`~xlsx_graft.ClosedError`.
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
        index = line - self._sent - 1
        if 0 <= index < len(self._ended_numbers):
            return self._ended_numbers[index]
        return None

    def finish(self, save: bytes) -> tuple[int, bytes, bytes | None]:
        """Sends the ``save`` line and what is held, and ends the session's
        lines.

        Returns the status, the result's JSON and the workbook's bytes
        (``None`` for a session that wrote a file), or the status of the
        first call that was not OK, an empty ``bytes`` and ``None``. A session
        the engine ended before gets no ``save`` line.

        Raises :class:`~xlsx_graft.ClosedError` once closed.
        """
        with self._lock:
            self._check_open()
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

    def _check_open(self) -> None:
        if self._closed:
            raise ClosedError(_CLOSED)

    def _hold(self, json: bytes, number: int | None) -> None:
        self._buffer += json + b"\n"
        self._numbers.append(number)

    # Sends the lines held, if any. A status other than OK (the engine ended
    # the session, or panicked) means no more is sent; the numbers of the
    # lines of this chunk are kept.
    def _flush(self) -> None:
        if not self._buffer:
            return
        status = self._call.send(self._address, bytes(self._buffer))
        if status == status_diagnostic.OK:
            self._sent += len(self._numbers)
        else:
            self._stopped = True
            self._ended_numbers = self._numbers
        self._buffer = bytearray()
        self._numbers = []
