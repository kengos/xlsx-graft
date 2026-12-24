"""What every test shares: the engine library and the engine's version."""

from __future__ import annotations

import os
import tomllib
from pathlib import Path
from typing import Any

import pytest

from write_spy import Spy
from xlsx_graft import Writer
from xlsx_graft.library import ENV_VAR
from xlsx_graft.write_call import WriteCall

REPO_ROOT = Path(__file__).resolve().parents[3]


@pytest.fixture(scope="session")
def engine_library() -> str:
    """The library `make engine:capi-lib` built; the gate points
    XLSX_GRAFT_LIBRARY at it.
    """
    return os.environ[ENV_VAR]


@pytest.fixture(scope="session")
def engine_version() -> str:
    cargo_toml = tomllib.loads((REPO_ROOT / "engine" / "Cargo.toml").read_text(encoding="utf-8"))
    version: str = cargo_toml["workspace"]["package"]["version"]
    return version


@pytest.fixture
def spy(monkeypatch: pytest.MonkeyPatch) -> Spy:
    spy = Spy()
    send, make, finish = WriteCall.send, WriteCall.make, WriteCall.finish
    close = WriteCall.close

    def recording_send(self: WriteCall, handle: Any, chunk: bytes) -> int:
        spy.chunks.append(chunk)
        return send(self, handle, chunk)

    def recording_make(self: WriteCall, how: str, *rest: Any) -> int:
        spy.made.append(how)
        return make(self, how, *rest)

    def recording_finish(self: WriteCall, handle: Any) -> int:
        spy.finished += 1
        spy.events.append("finish")
        return finish(self, handle)

    def recording_close(self: WriteCall, handle: Any) -> int:
        spy.closed += 1
        spy.events.append("close")
        return close(self, handle)

    monkeypatch.setattr(WriteCall, "send", recording_send)
    monkeypatch.setattr(WriteCall, "make", recording_make)
    monkeypatch.setattr(WriteCall, "finish", recording_finish)
    monkeypatch.setattr(WriteCall, "close", recording_close)
    return spy


@pytest.fixture(scope="module")
def writer(engine_library: str) -> Writer:
    return Writer(library=engine_library)
