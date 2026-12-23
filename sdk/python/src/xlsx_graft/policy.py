"""Checks a policy with the engine, and writes a policy, or the rules of a
call, as the JSON the engine takes: keys in camelCase.
"""

from __future__ import annotations

import json
import re
from collections.abc import Mapping, Sequence
from typing import TYPE_CHECKING, Any

from xlsx_graft import verify_report
from xlsx_graft.errors import PolicyInvalidError

if TYPE_CHECKING:
    from xlsx_graft.verify_call import VerifyCall


def policy_json(policy: object) -> str:
    """The policy as JSON, the keys of its dicts (those inside its lists too)
    written in camelCase and the values left as they are (only dicts and
    lists are searched for keys: a tuple is not): ``max_entries``
    becomes ``maxEntries``, and a camelCase key stays.

    Raises ``TypeError`` for a policy that is not a mapping or holds a value
    JSON cannot write, ``ValueError`` for a NaN, an infinity, or a string (a
    key or a value) holding a lone surrogate, and ``RecursionError`` for
    dicts and lists nested past Python's recursion limit.
    """
    if not isinstance(policy, Mapping):
        message = f"policy: is a mapping or None, not {type(policy).__name__}"
        raise TypeError(message)
    return rules_json(camelized(policy))


def checked(call: VerifyCall, policy: Mapping[str, Any] | None) -> str:
    """The policy's JSON once the engine accepts it: ``"null"`` for ``None``
    (the engine's defaults), otherwise :func:`policy_json` of ``policy``.

    Raises :class:`~xlsx_graft.PolicyInvalidError` when the engine does not
    take the policy, and what :func:`policy_json` raises.
    """
    if policy is None:
        return "null"
    text = policy_json(policy)
    result = verify_report.call(*call.check_policy(text.encode()))
    if result.failed:
        error = () if result.error is None else (result.error,)
        raise PolicyInvalidError((*error, *result.diagnostics))
    return text


def rules(
    targets: Sequence[str] | None,
    best_effort: Sequence[str] | None,
    allow_functions: Sequence[str] | None,
    allow_parts: Sequence[str] | None,
    fail_on: str | None,
) -> dict[str, Any]:
    """The rules of a call by the engine's names, with those that are
    ``None`` left out.
    """
    given: dict[str, Any] = {
        "targets": targets,
        "bestEffort": best_effort,
        "functions": None if allow_functions is None else {"allow": allow_functions},
        "parts": None if allow_parts is None else {"allow": allow_parts},
        "failOn": fail_on,
    }
    return {key: value for key, value in given.items() if value is not None}


def rules_json(value: Any) -> str:
    """``value`` as compact JSON in ASCII (``\\uXXXX`` for each character outside ASCII).

    Raises ``ValueError`` for a NaN, an infinity, or a string (a key or a
    value) holding a lone surrogate, which UTF-8 cannot encode.
    """
    # The first call to json.dumps keeps non-ASCII characters so that encoding
    # the text as UTF-8 raises UnicodeEncodeError for a lone surrogate. The
    # second call writes the JSON sent to the engine: ASCII, with \uXXXX for
    # each character outside ASCII, and the 2 MiB limit counts those bytes.
    text = json.dumps(value, allow_nan=False, ensure_ascii=False, separators=(",", ":"))
    try:
        text.encode("utf-8")
    except UnicodeEncodeError as error:
        message = (
            f"a string of the policy or the rules holds a lone surrogate "
            f"(U+{ord(text[error.start]):04X}), which UTF-8 cannot encode"
        )
        raise ValueError(message) from None
    return json.dumps(value, allow_nan=False, separators=(",", ":"))


# Recurses as deep as the caller's dicts and lists nest, with no limit of its
# own: a nesting past Python's recursion limit raises RecursionError.
def camelized(value: Any) -> Any:
    if isinstance(value, Mapping):
        return {_camel(str(key)): camelized(item) for key, item in value.items()}
    if isinstance(value, list):
        return [camelized(item) for item in value]
    return value


def _camel(key: str) -> str:
    return re.sub(r"_([a-z\d])", lambda match: match.group(1).upper(), key)
