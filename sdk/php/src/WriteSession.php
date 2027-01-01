<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The session a {@see Writer} gives the `build` of a call: the ops of the
 * write are written on it. It has no way to save or close the session: the
 * writer saves when `build` returns. The package makes it, not its caller.
 *
 * Each method but {@see self::rawOp()} and {@see self::stopped()} writes the op
 * of the same name ({@see self::styleCell()} writes a `cell` op), which the
 * engine's reference pages `write-ops-workbook`, `write-ops-content`,
 * `write-ops-tables` and `write-ops-links` describe
 * (`xlsx-graft reference write-ops-content`). Give the arguments that
 * may be left out by name. One that is null is not sent, and any other value
 * is, an empty array or an empty string too. The string keys of an array may be
 * snake_case or camelCase.
 *
 * A sheet is named as the workbook names it, letter case aside. Some ops take
 * only a sheet the session added, or only one the workbook had: the engine
 * refuses the op for the other kind.
 *
 * A method does not check what the engine takes (but {@see self::rawOp()}
 * refuses a `save`): an op that is not valid, or that the engine refuses,
 * stops the session, and the {@see Result} of the writer's call says why. Once the session has stopped, an op is not sent. Its
 * arguments are still checked for what cannot be written as JSON, except the
 * rows of a row method, which are not read then.
 *
 * Every method throws an \InvalidArgumentException for a value that cannot be
 * written as JSON: NAN, INF, a string or a key that is not UTF-8 and, in an
 * array other than a row, an object or a resource, arrays nested more than 512
 * deep, and two keys of one array that are the same in camelCase. The call is
 * counted in the `stop` of the result ({@see WriteOutputStop}).
 *
 * Every method throws a {@see ClosedException} once `build` has ended. An
 * exception that leaves the package while it holds or sends an op, such as one
 * a signal handler throws, interrupts the session: nothing is saved, and an op
 * written after that throws a {@see ClosedException} whose previous exception
 * is the one that interrupted the session.
 *
 * A signal handler must not write ops: one written while the package holds or
 * sends an op throws a {@see ClosedException} with no previous exception.
 *
 * Only the process that made the session uses it. In a process forked while the
 * session is open, by `build` or by a signal handler, each method throws a
 * {@see ClosedException}, and so does the writer's call: end that process with
 * exit(), in `build` or in the handler.
 */
final class WriteSession
{
    /** @internal the package makes it */
    public function __construct(private readonly OpSender $ops) {}

    /**
     * Adds the sheet `$name` at `$position`, counted from 1, or after the last
     * sheet when it is left out.
     */
    public function addSheet(string $name, ?int $position = null): void
    {
        $this->ops->send(static fn(): string => OpLine::text('addSheet', ['name' => $name], ['position' => $position]));
    }

    /** Gives the sheet `$sheet` the name `$name`. */
    public function renameSheet(string $sheet, string $name): void
    {
        $this->ops->send(static fn(): string => OpLine::text('renameSheet', ['sheet' => $sheet, 'name' => $name]));
    }

    /** Deletes the sheet `$sheet`. */
    public function deleteSheet(string $sheet): void
    {
        $this->ops->send(static fn(): string => OpLine::text('deleteSheet', ['sheet' => $sheet]));
    }

    /** Moves the sheet `$sheet` to `$position`, counted from 1. */
    public function moveSheet(string $sheet, int $position): void
    {
        $this->ops->send(static fn(): string => OpLine::text('moveSheet', ['sheet' => $sheet, 'position' => $position]));
    }

    /** Makes the sheet `$sheet` `'visible'`, `'hidden'` or `'veryHidden'`. */
    public function setSheetState(string $sheet, string $state): void
    {
        $this->ops->send(static fn(): string => OpLine::text('setSheetState', ['sheet' => $sheet, 'state' => $state]));
    }

    /** Makes the sheet `$sheet` the active sheet. */
    public function activateSheet(string $sheet): void
    {
        $this->ops->send(static fn(): string => OpLine::text('activateSheet', ['sheet' => $sheet]));
    }

    /**
     * Sets the defined name `$name` to `$formula`, written without a leading
     * `=`, for the sheet `$scope` or, when it is left out, for the workbook.
     */
    public function setDefinedName(string $name, string $formula, ?string $scope = null): void
    {
        $this->ops->send(static fn(): string => OpLine::text('setDefinedName', ['name' => $name, 'formula' => $formula], ['scope' => $scope]));
    }

    /**
     * Removes the defined name `$name` of the sheet `$scope` or, when it is
     * left out, of the workbook.
     */
    public function removeDefinedName(string $name, ?string $scope = null): void
    {
        $this->ops->send(static fn(): string => OpLine::text('removeDefinedName', ['name' => $name], ['scope' => $scope]));
    }

    /**
     * Declares the style `$name`, for `cell`, `styleCell` and the row methods
     * to name. It changes nothing until it is used.
     *
     * ```php
     * $book->style('Head', font: ['bold' => true], numberFormat: 'yyyy-mm-dd');
     * ```
     *
     * @param array<mixed>|null $font such as `['name' => 'Yu Gothic', 'size' => 11, 'color' => '#FF0000']`
     * @param array<mixed>|null $fill such as `['pattern' => 'solid', 'foreground' => '#DDEBF7']`
     * @param array<mixed>|null $border such as `['bottom' => ['style' => 'thin']]`
     * @param string|null $numberFormat a number format code
     * @param array<mixed>|null $alignment such as `['horizontal' => 'center', 'wrap_text' => true]`
     * @param array<mixed>|null $protection such as `['locked' => false]`
     */
    public function style(
        string $name,
        ?array $font = null,
        ?array $fill = null,
        ?array $border = null,
        ?string $numberFormat = null,
        ?array $alignment = null,
        ?array $protection = null,
    ): void {
        $this->ops->send(static fn(): string => OpLine::text('style', ['name' => $name], [
            'font' => $font,
            'fill' => $fill,
            'border' => $border,
            'numberFormat' => $numberFormat,
            'alignment' => $alignment,
            'protection' => $protection,
        ]));
    }

    /**
     * Writes rows to a sheet the session added. A row is a list array of cells
     * from column A, or an array with `cells` and, if wanted, its `row` number
     * and its `height`:
     *
     * ```php
     * $book->rows('Sales', [['tea', 3], ['row' => 5, 'height' => 30, 'cells' => ['coffee', 5]]]);
     * ```
     *
     * A cell is null (no cell), a string, a bool, an int, a float, a
     * {@see CalendarDate}, a {@see TimeOfDay}, a \DateTimeInterface (its clock
     * time in its own zone, cut to the millisecond), a {@see CellError} or a
     * tagged cell, the array that a function of {@see Cell} returns. The
     * reference page `rows-json` says how the engine reads it.
     *
     * The rows are read one at a time and sent as one or more ops, each once it
     * is complete, so the memory used does not grow with the number of rows.
     * When a row or a cell is refused, or reading `$rows` throws, the ops
     * completed before have been sent: a `build` that catches the exception and
     * goes on saves their rows, and nothing is saved when the exception leaves
     * `build`. An op that a generator given as `$rows` writes on this session is
     * sent after the ops completed and before the one that is not.
     *
     * The ops held are sent before `$rows` are read, and `$rows` are not read
     * when the engine has stopped the session by then. Each call of a row method
     * therefore waits for the engine: give the rows of a sheet in few calls,
     * not one call for each row. No more of `$rows` is read once the package has
     * learned, as {@see self::stopped()} does, that the engine has stopped the
     * session at one of their ops.
     *
     * @param iterable<mixed> $rows the rows, read one at a time; their keys are not used
     * @param array<mixed>|null $columns the type and the style of the columns from A, one array for each:
     *                                   `[['type' => 'date', 'style' => 'Day'], []]`
     *
     * @throws \InvalidArgumentException for a row that is no array of one of the two forms, a value no cell takes,
     *                                   `$columns` that are not a list array of arrays, and as every method does
     * @throws ClosedException as every method does
     * @throws \Throwable what reading `$rows` throws, the same instance
     */
    public function rows(string $sheet, iterable $rows, ?array $columns = null): void
    {
        $this->ops->sendRows('rows', $sheet, $rows, $columns);
    }

    /**
     * Writes rows after the last row of a sheet the workbook had, as
     * {@see self::rows()} does.
     *
     * @param iterable<mixed> $rows
     * @param array<mixed>|null $columns
     *
     * @throws \InvalidArgumentException as {@see self::rows()} does
     * @throws ClosedException as every method does
     * @throws \Throwable what reading `$rows` throws, the same instance
     */
    public function appendRows(string $sheet, iterable $rows, ?array $columns = null): void
    {
        $this->ops->sendRows('appendRows', $sheet, $rows, $columns);
    }

    /**
     * Writes rows in place of the rows of a sheet the workbook had, as
     * {@see self::rows()} does. A later call on the same sheet writes after the
     * rows of the one before it.
     *
     * @param iterable<mixed> $rows
     * @param array<mixed>|null $columns
     *
     * @throws \InvalidArgumentException as {@see self::rows()} does
     * @throws ClosedException as every method does
     * @throws \Throwable what reading `$rows` throws, the same instance
     */
    public function replaceRows(string $sheet, iterable $rows, ?array $columns = null): void
    {
        $this->ops->sendRows('replaceRows', $sheet, $rows, $columns);
    }

    /**
     * Writes `$value` to one cell: null empties the cell, and to write a style
     * and keep the value, call {@see self::styleCell()}.
     *
     * Only a cell of a sheet the workbook had can be emptied; on a sheet the
     * session added, the engine refuses a null with no `$style`.
     *
     * @param string $at the cell, such as `'B3'`
     * @param mixed $value null, a string, a bool, an int, a float, a {@see CalendarDate}, a {@see TimeOfDay}, a
     *                     \DateTimeInterface (its clock time in its own zone, cut to the millisecond), a
     *                     {@see CellError}, or a tagged cell, the array that a function of {@see Cell} returns
     * @param string|null $style the name of a style that {@see self::style()} declared
     * @param bool|null $replaceFormat true gives the cell the format of the style alone, in place of its own; true
     *                                 or false is sent in place of the `replaceFormat` of a tagged cell
     *
     * @throws \InvalidArgumentException for a value no cell takes, a tagged cell with the key `op`, `sheet` or `at`,
     *                                   a style given both in a tagged cell and as `$style`, and as every method does
     * @throws ClosedException as every method does
     */
    public function cell(string $sheet, string $at, mixed $value, ?string $style = null, ?bool $replaceFormat = null): void
    {
        $this->ops->send(static fn(): string => CellOp::cell($sheet, $at, $value, $style, $replaceFormat));
    }

    /**
     * Writes the style named `$style` to the cell `$at` and keeps the cell's
     * value. A true `$replaceFormat` gives the cell the format of the style
     * alone, in place of its own.
     */
    public function styleCell(string $sheet, string $at, string $style, ?bool $replaceFormat = null): void
    {
        $this->ops->send(static fn(): string => CellOp::style($sheet, $at, $style, $replaceFormat));
    }

    /**
     * Merges the cells of `$range`, such as `'A1:B2'`. A true `$clearValues`
     * clears the values of the cells other than the top-left one, on a sheet
     * the workbook had.
     */
    public function merge(string $sheet, string $range, ?bool $clearValues = null): void
    {
        $this->ops->send(static fn(): string => OpLine::text('merge', ['sheet' => $sheet, 'range' => $range], ['clearValues' => $clearValues]));
    }

    /** Removes the merge of `$range` of a sheet the workbook had. */
    public function unmerge(string $sheet, string $range): void
    {
        $this->ops->send(static fn(): string => OpLine::text('unmerge', ['sheet' => $sheet, 'range' => $range]));
    }

    /**
     * Gives the columns `$columns`, such as `'B'` or `'B:D'`, the width
     * `$width` in characters. Null removes the width they have, on a sheet the
     * workbook had.
     */
    public function columnWidth(string $sheet, string $columns, int|float|null $width): void
    {
        $this->ops->send(static fn(): string => OpLine::text('columnWidth', ['sheet' => $sheet, 'columns' => $columns, 'width' => $width]));
    }

    /**
     * Gives the row `$row` of a sheet the workbook had the height `$height` in
     * points; null removes the height. A row of a sheet the session added takes its
     * height from the `height` of the row given to {@see self::rows()}.
     */
    public function rowHeight(string $sheet, int $row, int|float|null $height): void
    {
        $this->ops->send(static fn(): string => OpLine::text('rowHeight', ['sheet' => $sheet, 'row' => $row, 'height' => $height]));
    }

    /** Freezes the first `$rows` rows and `$columns` columns; 0, or left out, freezes none. */
    public function freezePanes(string $sheet, ?int $rows = null, ?int $columns = null): void
    {
        $this->ops->send(static fn(): string => OpLine::text('freezePanes', ['sheet' => $sheet], ['rows' => $rows, 'columns' => $columns]));
    }

    /**
     * Protects the sheet; a later call replaces the protection. Without a
     * `$password` the protection can be removed without one.
     *
     * @param string|null $salt the salt of the password's hash, 16 bytes in base64; random when left out
     * @param int|null $spinCount the spin count of the password's hash
     * @param array<mixed>|null $allow what the protected sheet allows, such as `['sort' => true, 'format_cells' => true]`
     */
    public function protectSheet(string $sheet, ?string $password = null, ?string $salt = null, ?int $spinCount = null, ?array $allow = null): void
    {
        $this->ops->send(static fn(): string => OpLine::text('protectSheet', ['sheet' => $sheet], [
            'password' => $password,
            'salt' => $salt,
            'spinCount' => $spinCount,
            'allow' => $allow,
        ]));
    }

    /** Removes the protection of a sheet the workbook had. */
    public function unprotectSheet(string $sheet): void
    {
        $this->ops->send(static fn(): string => OpLine::text('unprotectSheet', ['sheet' => $sheet]));
    }

    /**
     * Gives the sheet the filter buttons of `$range`, such as `'A1:D10'`, in
     * place of the filter it has. Null removes the filter.
     */
    public function autoFilter(string $sheet, ?string $range): void
    {
        $this->ops->send(static fn(): string => OpLine::text('autoFilter', ['sheet' => $sheet, 'range' => $range]));
    }

    /**
     * Adds the table `$name` with its header cell at `$at`, such as `'A1'`, and
     * the names `$columns` from the left, which the op writes to the header
     * row. On a sheet the session added, call it before the rows of the table.
     * Without `$lastRow` the table ends at the last row the sheet has when the
     * workbook is saved, whatever its columns, and at least at the row below
     * the header. A `$lastRow` that is given is at least the row below the
     * header row.
     *
     * @param array<mixed> $columns the names of the columns, a list array
     * @param string|null $tableStyle a table style built into Excel; `'none'` is no style, and left out is
     *                                `TableStyleMedium2`
     * @param bool|null $filterButtons false leaves the filter buttons off the header cells
     *
     * @throws \InvalidArgumentException for `$columns` that are not a list array, and as every method does
     * @throws ClosedException as every method does
     */
    public function addTable(string $sheet, string $name, string $at, array $columns, ?int $lastRow = null, ?string $tableStyle = null, ?bool $filterButtons = null): void
    {
        $this->ops->send(static fn(): string => OpLine::text('addTable', ['sheet' => $sheet, 'name' => $name, 'at' => $at, 'columns' => $columns], [
            'lastRow' => $lastRow,
            'tableStyle' => $tableStyle,
            'filterButtons' => $filterButtons,
        ], list: 'columns'));
    }

    /**
     * Adds a link to the cell or the range `$range`, such as `'A1'`, to one of
     * `$url`, `$target` or `$definedName`, or replaces the link of the same
     * range. A link that shares a cell with another and has not the same range
     * is refused when the workbook is saved (`hyperlink_overlap`). The op
     * writes no text and no format.
     *
     * @param string|null $url `http://`, `https://` or `mailto:` and something after it
     * @param array<mixed>|null $target cells of the workbook: `['sheet' => 'My Data', 'range' => 'B2']`, the range
     *                                  optional
     * @param string|null $tooltip what is shown when the pointer is over the link
     */
    public function hyperlink(string $sheet, string $range, ?string $url = null, ?array $target = null, ?string $definedName = null, ?string $tooltip = null): void
    {
        $this->ops->send(static fn(): string => OpLine::text('hyperlink', ['sheet' => $sheet, 'range' => $range], [
            'url' => $url,
            'target' => $target,
            'definedName' => $definedName,
            'tooltip' => $tooltip,
        ]));
    }

    /**
     * Gives the cell `$at`, such as `'B2'`, the note `$text`, by `$author` if
     * given. It replaces the note of the cell.
     */
    public function note(string $sheet, string $at, string $text, ?string $author = null): void
    {
        $this->ops->send(static fn(): string => OpLine::text('note', ['sheet' => $sheet, 'at' => $at, 'text' => $text], ['author' => $author]));
    }

    /**
     * Writes one op with the engine's own names, given as an array:
     * `['op' => 'addSheet', 'name' => 'Sheet1']`. No key is renamed and no
     * value is changed.
     *
     * An array whose keys are 0, 1, 2 and so on, in that order, is a JSON
     * array, any other an object, and an empty one inside `$op` is `[]`; a
     * stdClass is an object, so `new \stdClass()` writes `{}`. The other values
     * are null, a string, an int, a float and a bool.
     *
     * An op whose `op` is `save` is refused, and nothing of it is sent: the
     * writer saves when `build` returns. The engine saves when its input ends
     * after a `save`, so one written here would save also when `build` throws.
     *
     * @param array<mixed> $op
     *
     * @throws \InvalidArgumentException for the op `save`, a value that is not one of those above, NAN, INF, a
     *                                   string or a key that is not UTF-8, and arrays nested more than 512 deep
     * @throws ClosedException once `build` has ended, once the session was interrupted, in a signal handler that
     *                         runs while the package holds or sends an op, and in a process forked while the session is open
     */
    public function rawOp(array $op): void
    {
        $this->ops->send(static function () use ($op): string {
            // The keys and the values are written as they are, so the line says `save` only when `$op` does. The copy
            // ends the references `$op` holds, by which a signal handler could change a value after the check.
            $op = array_map(static fn(mixed $value): mixed => $value, $op);
            ($op['op'] ?? null) === 'save' && throw OpJson::refused('/op', 'is save, which rawOp does not take: the writer saves when build returns');

            return OpJson::line($op);
        });
    }

    /**
     * Whether the engine has stopped the session, as it does at the first op
     * that is not valid or is refused.
     *
     * `stopped()` first sends the ops written so far and answers once the
     * engine has read them, so it is true right after the op that stopped the
     * session. A `true` is always right. Where the pipe to the CLI holds more
     * than 64 KiB (Linux with a page size above 4 KiB), `stopped()` may still be
     * false right after that op, and is true at a later call; the result of the
     * session is the same either way, except that its `stop` is then null.
     *
     * It is true too once the CLI has ended for another reason, and, with
     * nothing sent, once the session was interrupted. In a signal handler that
     * runs while the package holds or sends an op, it sends nothing and returns
     * the answer known so far.
     *
     * @throws ClosedException once `build` has ended, and in a process forked while the session is open
     */
    public function stopped(): bool
    {
        return $this->ops->stopped();
    }
}
