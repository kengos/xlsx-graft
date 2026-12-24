"""One measured run: open the shared workbook (see write.py) with a Python xlsx
library, write -1 in column A of the sheet's row <rows> // 2 + 1 of the sheet
`Data` (integer division: row 50001 of 100000 rows) and save the workbook to
another path, then print that path.

    python edit.py <editor> <rows> <in.xlsx> <out.xlsx>
    python edit.py <editor> --require-only

Editors: openpyxl. edit.py loads the workbook the usual way (not read-only: a
read-only workbook cannot be saved). openpyxl uses lxml when it is installed,
as its documentation recommends; the image installs it. <rows> is at least 2
(with 1 the sheet's row 1 // 2 + 1 is the header row). The data rows hold 1 to
<rows>, so -1 is a value no row had. The edit is the one
`xlsx-graft-fixtures-gen shared-ops` writes the operations of. --require-only
loads the library and does nothing else: the cost of starting the editor, for
a measurement to subtract from the measurement of an edit.

On success the last line of the output is <out.xlsx> and the exit status is
0; an unknown editor or a wrong number of arguments exits non-zero.
"""

import sys

USAGE = "usage: edit.py <editor> <rows> <in.xlsx> <out.xlsx>|--require-only"


def edit_openpyxl(rows, source, out):
    from openpyxl import load_workbook

    workbook = load_workbook(source)
    workbook["Data"].cell(row=rows // 2 + 1, column=1).value = -1
    workbook.save(out)


def load_openpyxl():
    import openpyxl  # noqa: F401


# Each editor: the function that loads its library, and the one that edits.
EDITORS = {"openpyxl": (load_openpyxl, edit_openpyxl)}


def main(argv):
    if len(argv) < 2:
        sys.exit(USAGE)
    editor, rows = argv[0], argv[1]
    if editor not in EDITORS:
        sys.exit("unknown editor %r" % editor)
    load, edit = EDITORS[editor]
    load()
    if rows == "--require-only":
        return
    if len(argv) != 4:
        sys.exit(USAGE)
    if not (rows.isascii() and rows.isdigit() and int(rows) > 0):
        sys.exit("rows must be a positive integer, not %r" % rows)
    edit(int(rows), argv[2], argv[3])
    print(argv[3])


main(sys.argv[1:])
