"""Run by `make sdk:verify:python` after it installs the built wheel into a
virtual environment of its own: imports the package from there, with no
checkout on the path (run it with `python -I` from outside the checkout),
checks it reaches the engine, and runs the examples of the README's § Writing a
workbook with it.

    python -I script/check_installed_wheel.py <venv-dir> <engine/Cargo.toml>
"""

from __future__ import annotations

import contextlib
import sys
import tempfile
import tomllib
from importlib import metadata
from itertools import takewhile
from pathlib import Path
from typing import Any

import xlsx_graft

README = Path(__file__).resolve().parent.parent / "README.md"


def writing_examples() -> list[str]:
    """The ```python blocks of README.md § Writing a workbook, each with a blank
    line for every line of the README before it, so that a traceback names the
    README's lines. Exits when the section has a line that starts or ends a code
    block written any other way (indented, ```py, ~~~), whose code would not be
    run.
    """
    lines = README.read_text(encoding="utf-8").splitlines()
    if "## Writing a workbook" not in lines:
        sys.exit(f"{README} has no § Writing a workbook")
    first = lines.index("## Writing a workbook") + 1
    section = list(takewhile(lambda line: not line.startswith("## "), lines[first:]))
    starts = [first + i + 1 for i, line in enumerate(section) if line == "```python"]
    fences = [line for line in section if line.lstrip().startswith(("```", "~~~"))]
    if len(fences) != len(starts) * 2:
        sys.exit("§ Writing a workbook has a block that is not ```python")
    return [
        "\n" * start + "\n".join(takewhile(lambda line: line != "```", lines[start:]))
        for start in starts
    ]


def check_writing_examples() -> None:
    """Runs the code read from the README, so the README and the code that is run
    are always the same.

    The second example opens the workbook the first one wrote, and the second and
    the third use its `writer`, so all run in one namespace.
    """
    examples = writing_examples()
    expected = [
        ("result", "out.xlsx"),
        ("edited", "edited.xlsx"),
        ("reported", "report.xlsx"),
    ]
    if len(examples) != len(expected):
        sys.exit(f"§ Writing a workbook has {len(examples)} examples, not {len(expected)}")

    namespace: dict[str, Any] = {}
    with tempfile.TemporaryDirectory() as directory, contextlib.chdir(directory):
        for code, (name, output) in zip(examples, expected, strict=True):
            # Without dont_inherit, this file's `from __future__` applies to the code.
            exec(compile(code, str(README), "exec", dont_inherit=True), namespace)
            result = namespace[name]
            if not result.success or result.error is not None or result.diagnostics:
                sys.exit(f"the README's example that writes {output} gave {result}")
            if not Path(output).is_file():
                sys.exit(f"the README's example wrote no {output}")


def main(venv: str, cargo_toml: str) -> None:
    workspace = tomllib.loads(Path(cargo_toml).read_text(encoding="utf-8"))["workspace"]
    engine = workspace["package"]["version"]

    where = Path(xlsx_graft.__file__).resolve()
    if not where.is_relative_to(Path(venv).resolve()):
        sys.exit(f"imported xlsx_graft from {where}, not from {venv}")

    distribution = metadata.distribution("xlsx-graft")
    requires = distribution.requires or []
    if requires:
        sys.exit(f"xlsx-graft depends at run time on {requires}, not on nothing")

    wheel = (distribution.read_text("WHEEL") or "").splitlines()
    tags = [line for line in wheel if line.startswith("Tag:")]
    if tags != ["Tag: py3-none-any"]:
        sys.exit(f"the wheel is tagged {tags}, not py3-none-any")

    files = [str(file) for file in distribution.files or []]
    if "xlsx_graft/py.typed" not in files:
        sys.exit("the wheel ships no xlsx_graft/py.typed")

    result = xlsx_graft.version()
    if not result.success:
        sys.exit(f"xlsx_graft.version() failed: {result.diagnostics}")
    if result.value != engine:
        sys.exit(f"xlsx_graft.version() is {result.value}, the engine is {engine}")

    # The shipped engine has the verify functions: an empty workbook is
    # refused by a diagnostic, not by a failure of the call.
    verified = xlsx_graft.Verifier().verify_bytes(b"")
    if verified.success or verified.error is not None or not verified.diagnostics:
        sys.exit(f"Verifier.verify_bytes gave {verified}")

    check_writing_examples()

    print(
        f"installed xlsx-graft {xlsx_graft.__version__} from {where.parent}"
        f" loads engine {result.value}"
    )


if __name__ == "__main__":
    main(*sys.argv[1:])
