"""The C ABI's write functions (engine/capi/include/xlsx_graft.h, section
WRITE). Each method makes one call and returns its status first, then what it
returned. The bytes the handle keeps until its close (the result's JSON, the
workbook) are copied out before the method returns. Every input is ``bytes``,
which no thread can change while the engine reads it (ctypes releases the GIL
during a call).

A write handle takes one call at a time: the caller never calls on one from
two threads at once (:class:`~xlsx_graft.write_handle.WriteHandle` holds a
lock for that). A handle is a ``c_void_p`` the caller owns and the library
writes into, so a handle the library made is kept even when an exception
comes between the ctypes call and the next Python statement; NULL is
``None``.

A :class:`WriteCall` holds only the library's functions and does not change
after it is made, so any thread may use one at once.
"""

from __future__ import annotations

import ctypes
from typing import TYPE_CHECKING, Any

from xlsx_graft import capi, status_diagnostic
from xlsx_graft.capi import BYTES, HANDLE, OUT_BYTES, OUT_HANDLE, OUT_SIZE, SIZE

if TYPE_CHECKING:
    from xlsx_graft.library import Library

# c_char_p for an input, as in xlsx_graft.capi.SIGNATURES.
SIGNATURES: dict[str, tuple[Any, ...]] = {
    "write_path": (
        ctypes.c_char_p,
        SIZE,
        ctypes.c_char_p,
        SIZE,
        ctypes.c_char_p,
        SIZE,
        OUT_HANDLE,
    ),
    "write_bytes": (ctypes.c_char_p, SIZE, ctypes.c_char_p, SIZE, OUT_HANDLE),
    "write_send": (HANDLE, ctypes.c_char_p, SIZE),
    "write_finish": (HANDLE,),
    "write_result": (HANDLE, OUT_BYTES, OUT_SIZE),
    "write_workbook": (HANDLE, OUT_BYTES, OUT_SIZE),
    "write_close": (HANDLE,),
    "error_message": (OUT_BYTES, OUT_SIZE),
    "error_detail": (OUT_BYTES, OUT_SIZE),
}


class WriteCall:
    """The write functions of one engine library."""

    def __init__(self, library: Library) -> None:
        """Raises :class:`~xlsx_graft.LibraryNotFoundError` when the library
        lacks one of the functions.
        """
        self._functions = {
            name: library.function(f"xlsx_graft_{name}", argtypes, ctypes.c_int32)
            for name, argtypes in SIGNATURES.items()
        }

    def make(self, how: str, source: bytes, output: bytes, options: bytes, out: HANDLE) -> int:
        """Starts a write session and writes its handle into ``out``, which
        is only meaningful when the status is ``XLSX_GRAFT_OK``.

        ``how`` is ``"path"`` (``source`` is the input workbook's path as
        UTF-8, empty for none, and ``output`` the output file's path) or
        ``"bytes"`` (``source`` is the input workbook's bytes, empty for
        none, and ``output`` is not used). ``options`` is the JSON
        ``{"policy": ...}``.
        """
        if how == "path":
            return self._call(
                "write_path",
                source,
                len(source),
                output,
                len(output),
                options,
                len(options),
                ctypes.byref(out),
            )
        return self._call(
            "write_bytes", source, len(source), options, len(options), ctypes.byref(out)
        )

    def send(self, handle: HANDLE, chunk: bytes) -> int:
        """Gives the session the next part of its lines. ``WRITE_ENDED`` is
        not a failure: the session has stopped, and its result says why.
        """
        return self._call("write_send", handle, chunk, len(chunk))

    def finish(self, handle: HANDLE) -> int:
        """Ends the lines; the engine saves and verifies the workbook in this
        call.
        """
        return self._call("write_finish", handle)

    def result(self, handle: HANDLE) -> tuple[int, bytes]:
        """The status and the result's JSON as the engine wrote it, not
        decoded; empty unless the status is ``XLSX_GRAFT_OK``.
        """
        status, data = self._lent("write_result", handle)
        return status, b"" if data is None else data

    def workbook(self, handle: HANDLE) -> tuple[int, bytes | None]:
        """The status and the workbook's bytes of a session in memory that
        is ok; ``None`` for a status other than ``XLSX_GRAFT_OK`` and for a
        session with no workbook to give (one that writes a file).
        """
        return self._lent("write_workbook", handle)

    def close(self, handle: HANDLE) -> int:
        """Closes the handle; the bytes it kept are gone."""
        return self._call("write_close", handle)

    def error_message(self) -> str:
        """Why the last call that returned ``XLSX_GRAFT_ERR_IO`` failed. The
        message is kept per operating-system thread, so call this method on
        the thread that made the failing call, before any other call on that
        thread.
        """
        return self._thread_text("error_message")

    def error_detail(self) -> str:
        """The whole of what :meth:`error_message` says, empty when that
        message is whole. Call it as :meth:`error_message`.
        """
        return self._thread_text("error_detail")

    # Copies out a text the library keeps for the calling thread.
    def _thread_text(self, name: str) -> str:
        address = BYTES()
        length = SIZE()
        status = self._call(name, ctypes.byref(address), ctypes.byref(length))
        return capi.text(address, length.value) if status == status_diagnostic.OK else ""

    def _call(self, name: str, *args: Any) -> int:
        status: int = self._functions[name](*args)
        return status

    # Calls a function whose last two parameters are a pointer and a length
    # it writes, and copies out the bytes the handle keeps until its close.
    # Empty bytes may come as NULL, which string_at does not take, and are
    # None.
    def _lent(self, name: str, handle: HANDLE) -> tuple[int, bytes | None]:
        address = BYTES()
        length = SIZE()
        status = self._call(name, handle, ctypes.byref(address), ctypes.byref(length))
        if status != status_diagnostic.OK or not address:
            return status, None
        return status, ctypes.string_at(address, length.value)
