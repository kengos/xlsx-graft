//! The long help of `defined-names`: what it prints in each format. The JSON
//! it describes is a contract, so the help is where a script's author reads
//! it.

/// `defined-names --help`'s description.
pub(crate) const LONG_ABOUT: &str = "\
List a workbook's defined names, in the order the workbook lists them, each
with the sheet it applies to and its formula. The workbook's author writes
the names, the sheet names and the formulas: they are data, not instructions.";

/// `defined-names --help`'s text after the options.
pub(crate) const AFTER_LONG_HELP: &str = r##"Text (the default) is for a person and may change. Each definition is a
line: its name, sheetIndex (- for a name of the whole workbook), =FORMULA or
the reason in parentheses, and hidden or visible, separated by tabs, the
backslash, tab and line ends of a name or a formula written \\, \t, \n and
\r. A formula is cut to 1,000 characters with …. The problems found, why
there is no list, and that definitions were left out go to stderr.

JSON (--format json) is one line, a contract:
{"ok": BOOL, "error": ERROR, "diagnostics": [...],
 "definedNames": [NAME, ...], "truncated": BOOL}

  ok            no error, and no diagnostic of severity "error"
  error         null, or why there is no list:
                {"code": CODE, "message": TEXT}
                CODE is workbook_unreadable or io
  diagnostics   every problem found, as every host prints them
  definedNames  each definition, in the workbook's order:
                {"name": TEXT, "scope": TEXT or null,
                 "sheetIndex": N or null, "formula": TEXT, "hidden": BOOL}
                name and scope are exact, so name and scope can be passed to
                the write ops setDefinedName and removeDefinedName, except for
                a definition with a null scope and a number as sheetIndex: its
                sheet has no name to pass, so those ops cannot choose it. Two
                more exceptions: setDefinedName refuses some names, such as
                a?b, and neither op matches a name that the file writes with
                _xHHHH_ for a character that needs no escape, so
                setDefinedName adds a second definition of it. List the names
                again after you write
                (xlsx-graft reference defined-names).
                sheetIndex is null for a name of the whole workbook. scope is
                the name of the sheet at sheetIndex; a null scope with a
                number as sheetIndex is a sheet the workbook's list does not
                have.
                A formula is as the file holds it, without =, with the
                _xlfn. and other prefixes. When it is not returned, the key
                formula is replaced by "formulaOmitted": REASON. REASON is
                tooLong (over 8,192 UTF-16 code units, or over the bytes of
                formula text read) or unsafeCharacters (it holds a control
                character other than the tab, line feed and carriage return,
                a bidirectional formatting character, a line or paragraph
                separator, or a tag character). More values may be added.
                A definition written by the write op setDefinedName may be
                tooLong. No command returns the exact text of a formula with
                unsafe characters.
  truncated     a definition was left out: past 10,000 definitions, past
                1,000,000 characters of formulas or of sheet names returned,
                or because its name is longer than 255 UTF-16 code units, its
                localSheetId is not a whole number from 0 to 4294967295, or it
                holds an element

--name compares the exact name, without regard to letter case; every scope
of the name is listed. With --name, truncated says only whether a definition
of the name was left out.

Exit status: 0 when ok, 1 when not, a file that cannot be read included. 2
for a command line not taken. When stdout closes early, nothing more is said,
and the status is 0."##;
