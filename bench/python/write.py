"""One measured run: write the shared workbook with one Python xlsx library
and print the path of the workbook it wrote.

    python write.py <writer> <rows> <out.xlsx>
    python write.py <writer> --require-only

Writers: openpyxl. The workbook is the one `xlsx-graft-fixtures-gen
shared-ops` writes the operations of: one sheet `Data` whose first row is
"number", "first", "second" and whose data row k, for k from 1 to <rows> (the
sheet's row k + 1), holds the integer k and the two strings
"row %07d: the first of two strings in the row" and
"row %07d: the second of two strings in the row" (k written as seven digits).

openpyxl is used in write-only mode, which streams each row to the workbook
as it is appended, and write.py keeps no row. openpyxl uses lxml when it is
installed, as its documentation recommends for write-only mode (the image
installs it, and make bench:try checks that openpyxl has it). --require-only
loads the library and writes nothing: the cost of starting the writer, for a
measurement to subtract from the measurement of a write.

On success the last line of the output is <out.xlsx> and the exit status is
0; an unknown writer or a wrong number of arguments exits non-zero.
"""

import sys

HEADER = ["number", "first", "second"]
USAGE = "usage: write.py <writer> <rows> <out.xlsx>|--require-only"


def data_row(row):
    """The data row `row` as the values of its three cells."""
    return [
        row,
        "row %07d: the first of two strings in the row" % row,
        "row %07d: the second of two strings in the row" % row,
    ]


def write_openpyxl(rows, out):
    from openpyxl import Workbook

    workbook = Workbook(write_only=True)
    sheet = workbook.create_sheet("Data")
    sheet.append(HEADER)
    for row in range(1, rows + 1):
        sheet.append(data_row(row))
    workbook.save(out)


def load_openpyxl():
    import openpyxl  # noqa: F401


# Each writer: the function that loads its library, and the one that writes.
WRITERS = {"openpyxl": (load_openpyxl, write_openpyxl)}


def main(argv):
    if len(argv) < 2:
        sys.exit(USAGE)
    writer, rows = argv[0], argv[1]
    if writer not in WRITERS:
        sys.exit("unknown writer %r" % writer)
    load, write = WRITERS[writer]
    load()
    if rows == "--require-only":
        return
    if len(argv) != 3:
        sys.exit(USAGE)
    if not (rows.isascii() and rows.isdigit() and int(rows) > 0):
        sys.exit("rows must be a positive integer, not %r" % rows)
    write(int(rows), argv[2])
    print(argv[2])


main(sys.argv[1:])
