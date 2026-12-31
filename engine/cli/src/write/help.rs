//! The long help of `write`: how the ops reach it, what it prints in each
//! format and how it exits. The JSON it describes is a contract, so the help
//! is where a script's author reads it.

/// `write --help`'s description.
pub(crate) const LONG_ABOUT: &str = "\
Write a workbook: create one, or open INPUT and change it, by the ops read
from the standard input, one JSON object on each line. The workbook is written
to --output when the session ends ok. The C ABI and the Node.js addon run the
same session.";

/// `write --help`'s text after the options.
pub(crate) const AFTER_LONG_HELP: &str = r##"The ops are NDJSON on the standard input. The first op is create when there
is no INPUT and open when there is one; the last is save, and none follows it.
A first op that does not match INPUT is op_invalid (input_given when a create
session is given an INPUT, input_missing when an open session is given none),
and the exit status is 1. The session stops at the first op that is not valid
or is refused, and then reads no more of the standard input: a program that
sends the ops sees a broken pipe.

Text (the default) is for a person and may change. All of it goes to stdout.

JSON (--format json) is one line, a contract:
{"ok": BOOL, "failOn": LEVEL, "counts": {"error": N, "warn": N, "notice": N},
 "carriedCounts": {...}, "error": ERROR, "diagnostics": [...],
 "carriedDiagnostics": [...], "stylesPart": STYLES, "sheets": [...]}

  ok           the workbook was written, error is null, and no finding is at
               least as severe as failOn
  failOn       "error" or "warn": the stricter of the policy's failOn and the
               rules of the first op
  counts       how many of each severity diagnostics lists
  error        null, or {"code": "io", "message": TEXT, "detail": TEXT or
               null} when INPUT, the policy file, the output or the ops on the
               standard input cannot be opened, read or written. detail is the
               whole message when message cuts a path or what the operating
               system says or leaves out a control character of it, null
               otherwise
  diagnostics  every problem found, as every host prints them: the faults of
               the policy (policy_invalid), of an op (op_invalid, op_refused)
               and of the rules of the first op (rules_invalid, target_invalid),
               then what the workbook written has that the session introduced
  carriedDiagnostics, carriedCounts
               what the workbook written has that INPUT had too

Unlike sheets and read, write prints its result whatever happened: the object
is on stdout whether the exit status is 0, 1 or 2, and once the object is
printed, stderr stays empty.

Exit status: 0 when ok. 1 when not ok: a fault of an op or of the rules in the
first op (rules_invalid, which is a fault of the ops, not of the command), a
finding as severe as failOn, or INPUT, the policy file, the output or the ops
on the standard input that cannot be opened, read or written (error says
why). 2 when the policy is not valid (diagnostics say why; no op is read), or
for a command line not taken (clap's message on stderr, and no object). When
stdout closes early, nothing more is printed, and the status is 0.

The policy (--policy FILE) is a JSON object of at most 1 MiB, as for verify.
Two keys are read by write alone (verify does not read them, and they are not
unknown keys); 0 is out_of_range for each:
  maxOpsLineBytes  the most bytes of one op's line (default 1 MiB, at most
                   1 GiB); a line is read whole into memory
  partSpillBytes   how many compressed bytes of a part being written stay in
                   memory before they move to a temporary file (default
                   8 MiB, at most 1 GiB); not a limit, a part over it is
                   still written. It applies when the session creates a
                   workbook and when it opens one.
The XML a session reads (INPUT's parts) is limited by the same maxXml* keys as
verify.

A session of four ops:
{"op":"create"}
{"op":"addSheet","name":"Sheet1"}
{"op":"rows","sheet":"Sheet1","columns":[{"type":"string"},{"type":"number"}],"rows":[{"cells":["a",1]},{"cells":["b",2]}]}
{"op":"save","properties":{"created":"2026-01-01T00:00:00Z","modified":"2026-11-30T12:00:00Z"}}

The ops are described by `xlsx-graft reference write-ops`, which lists every
op and the page that describes it; their JSON Schema is
`xlsx-graft reference write-ops-schema`.

Examples:
  xlsx-graft write --output out.xlsx < ops.ndjson
  xlsx-graft write in.xlsx --output out.xlsx --format json < ops.ndjson"##;
