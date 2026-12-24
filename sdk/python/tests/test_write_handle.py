from __future__ import annotations

import threading
from typing import Any, cast
from unittest.mock import create_autospec

import pytest

from xlsx_graft import ClosedError
from xlsx_graft.capi import HANDLE
from xlsx_graft.write_call import WriteCall
from xlsx_graft.write_handle import WriteHandle, line_bytes_within

CREATE = b'{"op":"create"}'
OPTIONS = b'{"policy":null}'
ADDRESS = 77


def make_writing(address: int, status: int) -> Any:
    """A WriteCall.make that writes ``address`` into the handle's ``c_void_p`` and
    returns ``status``.
    """

    def make(_how: str, _source: bytes, _output: bytes, _options: bytes, out: HANDLE) -> int:
        out.value = address
        return status

    return make


@pytest.fixture
def call() -> Any:
    double = create_autospec(WriteCall, instance=True)
    double.make.side_effect = make_writing(ADDRESS, 0)
    double.send.return_value = 0
    double.finish.return_value = 0
    double.result.return_value = (0, b'{"ok":true}')
    double.workbook.return_value = (0, None)
    double.close.return_value = 0
    return double


@pytest.fixture
def handle(call: Any) -> WriteHandle:
    started = WriteHandle(call, CREATE)
    assert started.start("bytes", b"", b"", OPTIONS) == 0
    return started


def stopped(handle: WriteHandle) -> bool:
    """What the handle says, read each time (a type checker would narrow the type to an
    earlier answer of the property).
    """
    return handle.stopped


def sent(call: Any) -> list[tuple[int | None, bytes]]:
    """Each send the double got: the handle's address and the chunk."""
    return [(args.args[0].value, args.args[1]) for args in call.send.call_args_list]


class TestLine:
    def test_holds_the_lines_until_64_kib_are_held_then_sends_them_in_one_chunk(
        self, call: Any, handle: WriteHandle
    ) -> None:
        big = b"x" * 65_000
        handle.line(b'{"a":"' + big + b'"}')
        assert sent(call) == []
        handle.line(b'{"b":"' + big + b'"}')
        assert sent(call) == [(ADDRESS, CREATE + b'\n{"a":"' + big + b'"}\n{"b":"' + big + b'"}\n')]

    def test_sends_the_lines_once_exactly_64_kib_are_held(
        self, call: Any, handle: WriteHandle
    ) -> None:
        # The create line is 15 bytes and a line break; the line added is
        # 65,519 bytes and a line break: 65,536 bytes (64 KiB) are held.
        handle.line(b"x" * 65_519)
        assert sent(call) == [(ADDRESS, CREATE + b"\n" + b"x" * 65_519 + b"\n")]

    def test_holds_the_lines_while_they_are_one_byte_short_of_64_kib(
        self, call: Any, handle: WriteHandle
    ) -> None:
        handle.line(b"x" * 65_518)
        assert sent(call) == []

    def test_sends_nothing_after_the_engine_ended_the_session(
        self, call: Any, handle: WriteHandle
    ) -> None:
        call.send.return_value = 12
        assert stopped(handle) is True
        handle.line(b'{"a":1}')
        assert stopped(handle) is True
        assert sent(call) == [(ADDRESS, CREATE + b"\n")]

    def test_raises_closed_error_once_closed(self, handle: WriteHandle) -> None:
        handle.close()
        with pytest.raises(ClosedError, match="the write session has ended"):
            handle.line(b"{}")


class TestStopped:
    def test_sends_the_held_lines_first_and_is_false_when_the_engine_took_them(
        self, call: Any, handle: WriteHandle
    ) -> None:
        handle.line(b'{"a":1}')
        assert stopped(handle) is False
        assert sent(call) == [(ADDRESS, CREATE + b'\n{"a":1}\n')]

    def test_sends_nothing_when_nothing_is_held(self, call: Any, handle: WriteHandle) -> None:
        assert stopped(handle) is False
        assert stopped(handle) is False
        assert sent(call) == [(ADDRESS, CREATE + b"\n")]

    @pytest.mark.parametrize("status", [12, 2, 1])
    def test_is_true_for_a_status_that_is_not_ok(
        self, call: Any, handle: WriteHandle, status: int
    ) -> None:
        call.send.return_value = status
        assert stopped(handle) is True

    def test_raises_closed_error_once_closed(self, handle: WriteHandle) -> None:
        handle.close()
        with pytest.raises(ClosedError, match="the write session has ended"):
            _ = handle.stopped


class TestNumberAt:
    def test_names_the_call_that_wrote_each_line_of_the_chunk_the_engine_stopped_at(
        self, call: Any, handle: WriteHandle
    ) -> None:
        handle.line(b'{"op":"a"}', 0)
        assert stopped(handle) is False
        handle.line(b'{"op":"b"}', 1)
        handle.line(b'{"op":"c"}', 2)
        call.send.return_value = 12
        assert stopped(handle) is True
        assert [handle.number_at(line) for line in range(6)] == [None, None, None, 1, 2, None]

    def test_is_none_for_a_create_line_and_for_every_line_while_the_session_runs(
        self, call: Any, handle: WriteHandle
    ) -> None:
        handle.line(b'{"op":"a"}', 0)
        assert [handle.number_at(line) for line in range(4)] == [None, None, None, None]
        call.send.return_value = 12
        assert stopped(handle) is True
        assert [handle.number_at(line) for line in range(4)] == [None, None, 0, None]


class TestFirstItemAt:
    def test_gives_the_first_item_of_each_line_of_the_chunk_the_engine_stopped_at(
        self, call: Any, handle: WriteHandle
    ) -> None:
        handle.line(b'{"op":"a"}', 0, 0)
        assert stopped(handle) is False
        handle.line(b'{"op":"b"}', 1, 5)
        handle.line(b'{"op":"c"}', 2)
        handle.line(b'{"op":"d"}', 3, 9)
        call.send.return_value = 12
        assert stopped(handle) is True
        assert [handle.first_item_at(line) for line in range(7)] == [
            None,
            None,
            None,
            5,
            None,
            9,
            None,
        ]

    def test_is_none_for_every_line_while_the_session_runs(self, handle: WriteHandle) -> None:
        handle.line(b'{"op":"rows"}', 0, 0)
        assert [handle.first_item_at(line) for line in range(4)] == [None, None, None, None]


class TestLineBytes:
    @pytest.mark.parametrize(
        ("maximum", "limit"),
        [(None, 65_536), (1000, 1000), (65_535, 65_535), (65_537, 65_536), (1_000_000, 65_536)],
    )
    def test_is_64_kib_or_the_smaller_maximum(self, maximum: int | None, limit: int) -> None:
        assert line_bytes_within(maximum) == limit

    def test_is_64_kib_unless_line_bytes_is_given(self, call: Any) -> None:
        assert WriteHandle(call, CREATE).line_bytes == 65_536
        assert WriteHandle(call, CREATE, line_bytes=1000).line_bytes == 1000


class TestNextNumber:
    def test_counts_the_calls_from_zero(self, handle: WriteHandle) -> None:
        assert [handle.next_number() for _ in range(3)] == [0, 1, 2]

    def test_gives_the_next_number_after_the_handle_is_closed_without_raising_closed_error(
        self, handle: WriteHandle
    ) -> None:
        assert handle.next_number() == 0
        handle.close()
        assert handle.next_number() == 1

    def test_gives_no_number_twice_to_threads_that_ask_at_once(self, handle: WriteHandle) -> None:
        numbers: list[int] = []

        def ask() -> None:
            numbers.extend(handle.next_number() for _ in range(1000))

        threads = [threading.Thread(target=ask) for _ in range(4)]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()
        assert sorted(numbers) == list(range(4000))


class TestStart:
    def test_keeps_the_handle_the_library_wrote_for_ok(
        self, call: Any, handle: WriteHandle
    ) -> None:
        handle.close()
        assert [args.args[0].value for args in call.close.call_args_list] == [ADDRESS]

    @pytest.mark.parametrize("status", [3, 4, 2])
    def test_empties_the_c_void_p_for_a_status_other_than_ok(self, call: Any, status: int) -> None:
        call.make.side_effect = make_writing(5, status)
        started = WriteHandle(call, CREATE)
        assert started.start("path", b"in", b"out", OPTIONS) == status
        started.close()
        call.close.assert_not_called()
        assert [args.args[:4] for args in call.make.call_args_list] == [
            ("path", b"in", b"out", OPTIONS)
        ]


class TestFinish:
    def test_sends_the_save_line_and_what_is_held_and_returns_the_result_and_the_workbook(
        self, call: Any, handle: WriteHandle
    ) -> None:
        call.workbook.return_value = (0, b"PK")
        handle.line(b'{"op":"x"}', 0)
        assert handle.finish(b'{"op":"save"}') == (0, b'{"ok":true}', b"PK")
        assert sent(call) == [(ADDRESS, CREATE + b'\n{"op":"x"}\n{"op":"save"}\n')]
        assert [args.args[0].value for args in call.finish.call_args_list] == [ADDRESS]

    def test_sends_no_save_line_to_a_session_the_engine_ended_and_still_finishes(
        self, call: Any, handle: WriteHandle
    ) -> None:
        call.send.return_value = 12
        assert stopped(handle) is True
        assert handle.finish(b'{"op":"save"}') == (0, b'{"ok":true}', None)
        assert sent(call) == [(ADDRESS, CREATE + b"\n")]
        call.finish.assert_called_once()

    def test_returns_the_status_alone_when_the_finish_is_not_ok(
        self, call: Any, handle: WriteHandle
    ) -> None:
        call.finish.return_value = 2
        assert handle.finish(b"{}") == (2, b"", None)
        call.result.assert_not_called()

    def test_returns_the_status_alone_when_the_result_is_not_ok(
        self, call: Any, handle: WriteHandle
    ) -> None:
        call.result.return_value = (13, b"")
        assert handle.finish(b"{}") == (13, b"", None)
        call.workbook.assert_not_called()

    def test_returns_the_status_alone_when_the_workbook_is_not_ok(
        self, call: Any, handle: WriteHandle
    ) -> None:
        call.workbook.return_value = (2, None)
        assert handle.finish(b"{}") == (2, b"", None)

    def test_raises_closed_error_once_closed(self, handle: WriteHandle) -> None:
        handle.close()
        with pytest.raises(ClosedError, match="the write session has ended"):
            handle.finish(b"{}")


class TestAfterFinishHasStarted:
    @staticmethod
    def assert_ended(handle: WriteHandle) -> None:
        with pytest.raises(ClosedError, match="the write session has ended"):
            handle.line(b"x" * 70_000)
        with pytest.raises(ClosedError, match="the write session has ended"):
            _ = handle.stopped
        with pytest.raises(ClosedError, match="the write session has ended"):
            handle.finish(b"{}")

    def test_line_stopped_and_finish_raise_closed_error_and_send_nothing_more(
        self, call: Any, handle: WriteHandle
    ) -> None:
        handle.finish(b'{"op":"save"}')
        self.assert_ended(handle)
        assert sent(call) == [(ADDRESS, CREATE + b'\n{"op":"save"}\n')]
        call.finish.assert_called_once()

    def test_line_stopped_and_finish_raise_closed_error_when_the_finish_of_the_library_raised(
        self, call: Any, handle: WriteHandle
    ) -> None:
        call.finish.side_effect = RuntimeError
        with pytest.raises(RuntimeError):
            handle.finish(b"{}")
        self.assert_ended(handle)
        handle.close()
        assert [args.args[0].value for args in call.close.call_args_list] == [ADDRESS]

    def test_line_stopped_and_finish_raise_closed_error_when_the_send_of_the_save_line_raised(
        self, call: Any, handle: WriteHandle
    ) -> None:
        call.send.side_effect = RuntimeError
        with pytest.raises(RuntimeError):
            handle.finish(b"{}")
        self.assert_ended(handle)
        call.send.assert_called_once()
        call.finish.assert_not_called()

    def test_number_at_and_first_item_at_return_the_numbers_of_a_line_the_engine_stopped_at(
        self, call: Any, handle: WriteHandle
    ) -> None:
        call.send.return_value = 12
        handle.line(b'{"op":"rows"}', 3, 40)
        handle.finish(b'{"op":"save"}')
        assert (handle.number_at(2), handle.first_item_at(2)) == (3, 40)

    @pytest.mark.parametrize(
        "late", [lambda handle: handle.line(b'{"op":"late"}'), lambda handle: handle.stopped]
    )
    def test_line_and_stopped_raise_closed_error_when_finish_ran_while_they_waited_for_the_lock(
        self, call: Any, handle: WriteHandle, late: Any
    ) -> None:
        lock = handle._lock

        class FinishFirst:
            """A lock that another call, a finish, takes and releases first.
            Python cannot tell whether a thread waits for a lock, so this lock
            makes the order in which a finish ends during the wait.
            """

            def __enter__(self) -> None:
                handle._lock = lock
                handle.finish(b'{"op":"save"}')
                lock.acquire()

            def __exit__(self, *_: object) -> None:
                lock.release()

        cast("Any", handle)._lock = FinishFirst()
        with pytest.raises(ClosedError, match="the write session has ended"):
            late(handle)
        assert sent(call) == [(ADDRESS, CREATE + b'\n{"op":"save"}\n')]


class TestClose:
    def test_closes_the_handle_once_however_often_it_is_called(
        self, call: Any, handle: WriteHandle
    ) -> None:
        handle.close()
        handle.close()
        assert [args.args[0].value for args in call.close.call_args_list] == [ADDRESS]

    def test_closes_nothing_before_a_handle_was_made(self, call: Any) -> None:
        WriteHandle(call, CREATE).close()
        call.close.assert_not_called()


class TestOrderOfTheCalls:
    def test_empties_the_c_void_p_before_it_calls_the_c_close(
        self, call: Any, handle: WriteHandle
    ) -> None:
        seen: list[int | None] = []

        def close(_handle: HANDLE) -> int:
            seen.append(handle._address.value)
            return 0

        call.close.side_effect = close
        handle.close()
        assert seen == [None]

    def test_calls_the_library_only_while_it_holds_its_lock(self, call: Any) -> None:
        started = WriteHandle(call, CREATE)
        calls: list[tuple[str, bool]] = []

        def recording(name: str, answer: Any) -> Any:
            def record(*args: Any) -> Any:
                calls.append((name, started._lock.locked()))
                if name == "make":
                    args[4].value = ADDRESS
                return answer

            return record

        call.make.side_effect = recording("make", 0)
        call.send.side_effect = recording("send", 0)
        call.finish.side_effect = recording("finish", 0)
        call.result.side_effect = recording("result", (0, b"{}"))
        call.workbook.side_effect = recording("workbook", (0, None))
        call.close.side_effect = recording("close", 0)
        assert started.start("bytes", b"", b"", OPTIONS) == 0
        started.line(b"x" * 65_519)
        started.finish(b'{"op":"save"}')
        started.close()
        assert calls == [
            ("make", True),
            ("send", True),
            ("send", True),
            ("finish", True),
            ("result", True),
            ("workbook", True),
            ("close", True),
        ]
        assert started._lock.locked() is False


class TestFlushByLine:
    def test_keeps_the_call_numbers_of_a_chunk_the_engine_ended_at_a_send_that_line_made(
        self, call: Any, handle: WriteHandle
    ) -> None:
        call.send.return_value = 12
        handle.line(b"x" * 40_000, 0)
        assert sent(call) == []
        handle.line(b"y" * 40_000, 1)
        flushed = [(ADDRESS, CREATE + b"\n" + b"x" * 40_000 + b"\n" + b"y" * 40_000 + b"\n")]
        assert sent(call) == flushed
        assert [handle.number_at(line) for line in range(6)] == [None, None, 0, 1, None, None]
        assert stopped(handle) is True
        assert sent(call) == flushed
