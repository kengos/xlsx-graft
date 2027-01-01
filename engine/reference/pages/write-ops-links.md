---
title: Write ops for links and notes
summary: The write ops for links and notes - hyperlink, which adds a link to a URL, to cells of the workbook or to a defined name to a cell or a range of the sheet its `sheet` names, or replaces the link that is there, and note, which adds a note to a cell or replaces the text of the one that is there.
tools: []
---

# Write ops for links and notes

Each op of this page names the sheet it writes to as `sheet`: one the session added with `addSheet`, or one the workbook had (an opened workbook's). A sheet that is not a worksheet (a chartsheet, a dialogsheet or a macro sheet) is `not_worksheet`.

This is a session that adds two sheets and, on the first, a link to a page, one to a cell of the second sheet, one to a defined name and a note.

```ndjson
{"op":"create"}
{"op":"addSheet","name":"Report"}
{"op":"addSheet","name":"My Data"}
{"op":"setDefinedName","name":"Total","formula":"'My Data'!$B$2"}
{"op":"style","name":"Link","font":{"color":"#0563C1","underline":"single"}}
{"op":"cell","sheet":"Report","at":"A1","string":"Guide","style":"Link"}
{"op":"hyperlink","sheet":"Report","range":"A1","url":"https://example.com/guide#top","tooltip":"Open the guide"}
{"op":"hyperlink","sheet":"Report","range":"A2:B2","target":{"sheet":"My Data","range":"B2"}}
{"op":"hyperlink","sheet":"Report","range":"A3","definedName":"Total"}
{"op":"note","sheet":"Report","at":"B2","text":"Check this\nbefore you send it","author":"Kim"}
{"op":"save","properties":{"created":"2026-01-01T00:00:00Z","modified":"2026-11-30T12:00:00Z"}}
```

## hyperlink

Adds a link to a cell or a range.

```text
{"op":"hyperlink","sheet":"Report","range":"A1","url":"https://example.com/guide#top","tooltip":"Open the guide"}
```

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `hyperlink` |
| `sheet` | string, required | The sheet |
| `range` | string, required | The cell or the range that has the link, such as `A1` or `A2:B2` |
| `url` | string | The address of a page or a mail address: `http://`, `https://` or `mailto:` and something after it. One of `url`, `target` and `definedName` is required, and no more than one is given |
| `target` | object | Cells of the workbook: `sheet` (required), the name of a worksheet, letter case aside, and `range`, a cell or a range of it, `A1` when left out |
| `definedName` | string | A defined name of the workbook or of the sheet of the link, letter case aside |
| `tooltip` | string | What is shown when the pointer is over the link: 1 to 255 UTF-16 code units with no control character. Excel shows a text of its own when left out |

- **The op writes no value and no format.** The text of the cell is that of the other ops. To have it look like a link, give the cell a style, in a workbook of either kind:

  ```text
  {"op":"style","name":"Link","font":{"color":"#0563C1","underline":"single"}}
  {"op":"cell","sheet":"Report","at":"A1","string":"Guide","style":"Link"}
  {"op":"hyperlink","sheet":"Report","range":"A1","url":"https://example.com/guide"}
  ```

  It does not ask Excel to calculate the workbook, and can come before or after the ops that write rows, `replaceRows` included. A link stays on its cells: no op moves it.
- **A link of the same range is replaced**, whether the workbook had it or an earlier op gave it: its `tooltip` too. A link that shares a cell with another and has not the same range is `hyperlink_overlap` when the workbook is saved. Links the workbook had that no op replaces are kept as they are, and are not compared with each other. No op removes a link.
- **A URL is written as it is given**, but for the part after `#`, which Excel keeps apart. Percent-encode white space and the characters `< > " \ ^ { }` and the backtick. A URL has at most one `#` and at most 2,079 UTF-16 code units (the most Excel takes, according to the documentation of XlsxWriter). Another scheme, a file and another workbook are refused (`url_invalid`).
- **A link to cells follows its sheet**: a later `renameSheet` or `moveSheet` changes what is written for it. When a later `deleteSheet` deletes the sheet, the save is refused as `hyperlink_sheet_deleted`. A link that the workbook had is not changed by `renameSheet`.
- **A defined name** is looked up when the op is applied, so it is set before the link, and is written as the op spells it. It is not looked up again when the workbook is saved. The name of a table is not a defined name: link to its cells with `target`.
- A sheet has at most 65,530 links, which is the most Excel takes, and a session adds at most that many in all. The links a session adds take at most 15,728,640 bytes in all, with the notes it adds: 160 for each, and its texts in UTF-8 as they are written (an `&` is `&amp;`, 5 bytes). For a `url` on a sheet the workbook had, the relationships of that sheet are counted in the same way. The links that were replaced and those of a deleted sheet are not counted.
- A worksheet that keeps its `hyperlinks` inside an `mc:AlternateContent`, or has one inside them, takes no link: the save fails with `xml_schema_invalid`.
- Faults: `required` (hint `url` when no destination is given), `wrong_type`, `unknown_key`, `not_range` (`/range` or `/target/range`), `destinations_too_many`, `url_invalid` (the hint is the rule that is broken), `out_of_range` (the length of `/url` and of `/tooltip`, and a control character in `/tooltip`).
- Refusals when the op is applied, in this order: `sheet_missing` and `not_worksheet` (`/sheet`, then `/target/sheet`), `sheet_name_invalid` (`/target/sheet`, with the hint `character`: the workbook gives the sheet a name that holds one of `[ ] : * ? / \`, which no link can name), `defined_name_missing` (`/definedName`), `relationships_unknown` (the relationships of the worksheet are not all known, and the op adds one or replaces a link that has one; the hint is its Relationships part), `hyperlinks_too_many`, `held_text_too_large`.
- Refusals when the workbook is saved, at the line of an op: `hyperlink_overlap`, after the overlaps of the merged ranges, the tables and the filter of the sheet, and `hyperlink_sheet_deleted`, after what is found of each sheet.

### From what Excel keeps to an op

A link inside the workbook has no URL in the file, but a `location`, the text other libraries take as the address of an internal link. This is the op for each form of it:

- `Report!B2`: `"target":{"sheet":"Report","range":"B2"}`
- `'My Data'!A1:B5`: `"target":{"sheet":"My Data","range":"A1:B5"}`, with no quotes around the name
- `'It''s'!A1`: `"target":{"sheet":"It's"}`, with one apostrophe
- `Total`: `"definedName":"Total"`
- `top`, of a link that has a URL too: `"url":"https://example.com/guide#top"`

## note

Adds a note to a cell: what the screen of Excel calls a note, a text in a frame that is shown when the pointer is over the cell. What Excel calls a comment, which has replies, cannot be written.

```text
{"op":"note","sheet":"Report","at":"B2","text":"Check this\nbefore you send it","author":"Kim"}
```

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `note` |
| `sheet` | string, required | The sheet |
| `at` | string, required | The cell that has the note, such as `B2` |
| `text` | string, required | The text: 1 to 32,767 UTF-16 code units, counted as the op gives them, with `\n` for a line break (`\r\n` and a `\r` alone are then written as `\n`). A character that XML cannot hold, such as U+0001, is refused |
| `author` | string | Who wrote it: at most 255 UTF-16 code units with no control character, and not starting with `tc=`, with which Excel marks a comment that has replies. Empty when left out |

- **The note is hidden until the pointer is over the cell**, as Excel writes one. The author is kept beside the text and is not written at the start of it: Excel's own notes start with the name and a line break, so put them in `text` to have them shown.
- **A note of the same cell is replaced**, whether the workbook had it or an earlier op gave it: its text and its author, with the fonts the text had. Its frame stays as it was, where it was. The other notes, the form controls and the pictures of the header of the sheet are kept as they are. No op removes a note. The session keeps the cell of every note such a sheet has until it saves, so its memory grows with them.
- **The frame** is 128 pixels wide and 74 high, to the right of the cell, or to the left of it where the sheet ends. It is placed by the widths the columns have when the workbook is saved: a hidden column and a column of width 0 count as none, so the frame is not lost over them. The other widths are taken for the font Calibri 11 at 100%: with another font in the Normal style, another scale of the screen or formulas shown, Excel draws the frame wider or narrower, never with no width. On a sheet whose visible columns are less than 129 pixels wide in all, the frame is one pixel narrower than they are. The heights of the rows are not read: every row is taken as 20 pixels high, so the frame is higher or lower over higher or lower rows, and over hidden rows it can be as low as the row of its cell.
- The op does not change the value or the format of the cell, does not ask Excel to calculate the workbook, and can come before or after the ops that write rows, `replaceRows` included. A note stays on its cell: no op moves it. A later `renameSheet` or `moveSheet` changes nothing of it, and `deleteSheet` takes it with its sheet.
- A session adds at most 65,536 notes in all. With the links it adds, they take at most 15,728,640 bytes in all: 160 for each note, and its text and its author in UTF-8 as they are written (an `&` is `&amp;`, 5 bytes). The notes that were replaced and those of a deleted sheet are not counted.
- **A Strict workbook takes no note** (`note_in_strict`): the frames are written in VML, which only the Transitional form of the format has.
- **A sheet whose notes cannot be read takes no note** (`notes_unsupported`). The frames Excel keeps for the form controls of a sheet are in the same part as those of its notes, and it is not always XML: a line break in the caption of a form control can make the part one that cannot be read.
- Faults: `required`, `wrong_type`, `unknown_key`, `not_cell_reference` (`/at`), `out_of_range` (the length of `/text` and of `/author`, a character of `/text` that XML cannot hold, a control character in `/author`, and an `/author` that starts with `tc=`).
- Refusals, in this order: `sheet_missing` and `not_worksheet` (`/sheet`), `note_in_strict`, `relationships_unknown` (the relationships of the worksheet are not all known; the hint is its Relationships part), `notes_unsupported` (`/sheet`, at the first `note` op of the sheet; the hint is the part that takes no note), `note_threaded` (`/at`: the cell has a comment with replies, which the note would hide), `notes_too_many`, `held_text_too_large`.
