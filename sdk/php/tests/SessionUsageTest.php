<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\Book;
use XlsxGraft\CalendarDate;
use XlsxGraft\Cell;
use XlsxGraft\Grid;
use XlsxGraft\GridCell;
use XlsxGraft\GridRow;
use XlsxGraft\GridTruncated;
use XlsxGraft\Result;
use XlsxGraft\Row;
use XlsxGraft\SheetInfo;
use XlsxGraft\SheetKind;
use XlsxGraft\SheetState;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\SameValue;
use XlsxGraft\Viewer;
use XlsxGraft\WriteOutput;
use XlsxGraft\WriteOutputSheet;
use XlsxGraft\WriteOutputStylesPart;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;
use XlsxGraft\XlsxReader;

/**
 * The op methods as a caller writes them, with the public names alone and the
 * engine's real CLI: the workbook is saved and read back.
 */
final class SessionUsageTest extends TestCase
{
    use SameValue;

    private const HEAD = ['bold' => true];

    protected function setUp(): void
    {
        Engine::cli();
    }

    /** Writes two sheets with every method that takes a sheet the session added. */
    private static function fill(WriteSession $book): void
    {
        $book->addSheet('Sales');
        $book->addSheet('Notes');
        $book->addSheet('Scratch', position: 1);
        $book->renameSheet('Scratch', 'Old');
        $book->moveSheet('Old', 3);
        $book->setSheetState('Notes', 'hidden');
        $book->activateSheet('Sales');
        $book->deleteSheet('Old');
        $book->style('Head', font: self::HEAD, fill: ['pattern' => 'solid', 'foreground' => '#DDEBF7']);
        $book->style('Day', numberFormat: 'yyyy-mm-dd');
        if ($book->stopped()) {
            return;
        }
        $book->rows('Sales', [[Cell::string('Item', 'Head'), 'Count', 'Sold']]);
        $book->rows('Sales', self::sales(), columns: [['type' => 'string'], [], ['style' => 'Day']]);
        $book->cell('Sales', 'A4', 'Total');
        $book->cell('Sales', 'B4', Cell::formula('SUM(B2:B3)', 8));
        $book->cell('Sales', 'C4', new CalendarDate(2026, 12, 25), style: 'Day');
        $book->styleCell('Sales', 'D4', 'Head');
        $book->merge('Sales', 'C1:D1');
        $book->columnWidth('Sales', 'A:C', 14);
        $book->freezePanes('Sales', rows: 1);
        $book->protectSheet('Sales', password: 'secret', allow: ['format_columns' => true, 'sort' => true]);
        $book->setDefinedName('Counts', 'Sales!$B$2:$B$3');
        $book->setDefinedName('Local', 'Sales!$A$1', scope: 'Sales');
        $book->removeDefinedName('Local', scope: 'Sales');
    }

    /** Changes the one sheet of `merged.xlsx`, with the methods that take a sheet the workbook had among them. */
    private static function edit(WriteSession $book): void
    {
        $book->style('Head', font: self::HEAD);
        $book->unmerge('Sheet1', 'A3:A5');
        $book->merge('Sheet1', 'B8:C8', clearValues: true);
        $book->columnWidth('Sheet1', 'C', null);
        $book->rowHeight('Sheet1', 1, 30);
        $book->cell('Sheet1', 'A8', null);
        $book->cell('Sheet1', 'B2', 'Name', style: 'Head', replaceFormat: true);
        $book->styleCell('Sheet1', 'C2', 'Head');
        $book->appendRows('Sheet1', [['pear', null, 4], ['row' => 11, 'height' => 20, 'cells' => ['plum']]]);
        $book->unprotectSheet('Sheet1');
    }

    /** Writes the rows of the one sheet of `merged.xlsx` anew. */
    private static function replace(WriteSession $book): void
    {
        $book->replaceRows('Sheet1', [['row' => 2, 'cells' => ['replaced']], ['next', 1.5]]);
    }

    /** Adds a table, a filter, a link and a note to a new workbook. */
    private static function decorate(WriteSession $book): void
    {
        $book->addSheet('Sales');
        $book->addTable('Sales', 'Sales', 'A1', ['Item', 'Count']);
        $book->rows('Sales', [['tea', 3]]);
        $book->hyperlink('Sales', 'A2', url: 'https://example.com/tea');
        $book->note('Sales', 'B2', 'Check');
        $book->addSheet('List');
        $book->rows('List', [['Item'], ['tea']]);
        $book->autoFilter('List', 'A1:A2');
    }

    /** @return \Generator<int, list<string|int|CalendarDate>> */
    private static function sales(): \Generator
    {
        yield ['tea', 3, new CalendarDate(2026, 12, 23)];
        yield ['coffee', 5, new CalendarDate(2026, 12, 24)];
    }

    public function testACallerCreatesAWorkbookAndReadsItBack(): void
    {
        $result = (new Writer())->createBytes(self::fill(...));

        $workbook = $result->value->workbook ?? '';
        self::assertSameValue(Result::ok(new WriteOutput($workbook, [
            new WriteOutputSheet('Sales', true, 1, 4, null),
            new WriteOutputSheet('Notes', true, null, null, null),
        ], new WriteOutputStylesPart(3, 2), [], null)), $result);
        self::assertSameValue([
            [new SheetInfo(0, 'Sales', SheetKind::Worksheet, SheetState::Visible), [
                new Row(1, ['Item', 'Count', 'Sold']),
                new Row(2, ['tea', 3.0, new CalendarDate(2026, 12, 23)]),
                new Row(3, ['coffee', 5.0, new CalendarDate(2026, 12, 24)]),
                new Row(4, ['Total', 8.0, new CalendarDate(2026, 12, 25), null]),
            ]],
            [new SheetInfo(1, 'Notes', SheetKind::Worksheet, SheetState::Hidden), []],
        ], self::read($workbook));
        $text = static fn(string $ref, string $value): GridCell => new GridCell($ref, 'string', $value, false);
        $number = static fn(string $ref, float $value): GridCell => new GridCell($ref, 'number', $value, false);
        $date = static fn(string $ref, string $value): GridCell => new GridCell($ref, 'date', $value, false);
        self::assertSameValue(new Grid(
            new SheetInfo(0, 'Sales', SheetKind::Worksheet, SheetState::Visible),
            'A1:D4',
            'A1:C4',
            'A1:C4',
            new GridTruncated(false, false, false),
            true,
            [
                new GridRow(1, [$text('A1', 'Item'), $text('B1', 'Count'), $text('C1', 'Sold')]),
                new GridRow(2, [$text('A2', 'tea'), $number('B2', 3.0), $date('C2', '2026-12-23')]),
                new GridRow(3, [$text('A3', 'coffee'), $number('B3', 5.0), $date('C3', '2026-12-24')]),
                new GridRow(4, [$text('A4', 'Total'), $number('B4', 8.0), $date('C4', '2026-12-25')]),
            ],
            ['C1:D1'],
        ), self::grid($workbook));
    }

    public function testACallerEditsAWorkbookAndReadsItBack(): void
    {
        $result = (new Writer())->open(Engine::fixture('merged.xlsx'), $path = Engine::tempDir().'/out.xlsx', self::edit(...));

        self::assertSameValue(Result::ok(new WriteOutput(null, [new WriteOutputSheet('Sheet1', false, 9, 11, 'appendRows')], new WriteOutputStylesPart(5, 1), [], null)), $result);
        $workbook = (string) file_get_contents($path);
        Engine::removeDir(dirname($path));
        $text = static fn(string $ref, string $value): GridCell => new GridCell($ref, 'string', $value, false);
        $number = static fn(string $ref, float $value): GridCell => new GridCell($ref, 'number', $value, false);
        self::assertSameValue(new Grid(
            new SheetInfo(0, 'Sheet1', SheetKind::Worksheet, SheetState::Visible),
            'A1:E11',
            'A1:E11',
            'A1:E11',
            new GridTruncated(false, false, false),
            true,
            [
                new GridRow(1, [$text('A1', 'Quarterly report')]),
                new GridRow(2, [$text('A2', 'Group'), $text('B2', 'Name'), $text('C2', 'Amount'), $text('E2', 'after the gap')]),
                new GridRow(3, [$text('A3', 'Fruit'), $text('B3', 'apple'), $number('C3', 1.5)]),
                new GridRow(4, [$text('B4', "line one\nline two"), $number('C4', 2.0)]),
                new GridRow(5, [$text('B5', 'a|b'), $number('C5', 3.0)]),
                new GridRow(6, [$text('B6', 'date'), new GridCell('C6', 'date', '2024-01-15', false)]),
                new GridRow(9, [$text('A9', 'pear'), $number('C9', 4.0)]),
                new GridRow(11, [$text('A11', 'plum')]),
            ],
            ['A1:C1', 'B8:C8'],
        ), self::grid($workbook));
    }

    public function testACallerReplacesTheRowsOfAWorkbookAndReadsItBack(): void
    {
        $result = (new Writer())->openBytes((string) file_get_contents(Engine::fixture('merged.xlsx')), self::replace(...));

        $workbook = $result->value->workbook ?? '';
        self::assertSameValue(Result::ok(new WriteOutput($workbook, [new WriteOutputSheet('Sheet1', false, 2, 3, 'replaceRows')], new WriteOutputStylesPart(4, 0), [], null)), $result);
        self::assertSameValue([
            [new SheetInfo(0, 'Sheet1', SheetKind::Worksheet, SheetState::Visible), [new Row(2, ['replaced']), new Row(3, ['next', 1.5])]],
        ], self::read($workbook));
    }

    public function testACallerAddsATableALinkAndANoteAndReadsTheRowsBack(): void
    {
        $result = (new Writer())->createBytes(self::decorate(...));

        self::assertSame([true, []], [$result->success, $result->diagnostics]);
        self::assertSameValue([
            [new SheetInfo(0, 'Sales', SheetKind::Worksheet, SheetState::Visible), [new Row(1, ['Item', 'Count']), new Row(2, ['tea', 3.0])]],
            [new SheetInfo(1, 'List', SheetKind::Worksheet, SheetState::Visible), [new Row(1, ['Item']), new Row(2, ['tea'])]],
        ], self::read($result->value->workbook ?? ''));
    }

    public function testACallerFindsTheRecordTheEngineStoppedAt(): void
    {
        $records = array_map(static fn(int $i): array => ['id' => 1000 + $i, 'sold' => $i === 6789 ? '2026-13-23' : '2026-12-23'], range(0, 9999));
        $result = (new Writer())->createBytes(static function (WriteSession $book) use ($records): void {
            $book->addSheet('Sales');
            $book->rows('Sales', (static function () use ($records): \Generator {
                foreach ($records as $record) {
                    yield [$record['id'], Cell::date($record['sold'])];
                }
            })());
        });

        self::assertTrue($result->failed());
        $item = $result->value?->stop?->item;
        self::assertIsInt($item);
        self::assertSame(['id' => 7789, 'sold' => '2026-13-23'], $records[$item]);
    }

    /** That the four sessions above call every op method, so a method that is added is used here too. */
    public function testTheSessionsOfTheseTestsCallEveryOpMethod(): void
    {
        $lines = file(__FILE__);
        self::assertIsArray($lines);
        $used = [];
        foreach (['fill', 'edit', 'replace', 'decorate'] as $name) {
            $body = new \ReflectionMethod(self::class, $name);
            $source = '<?php '.implode('', array_slice($lines, (int) $body->getStartLine(), (int) $body->getEndLine() - (int) $body->getStartLine()));
            // Tokens, so that a call in a comment is not counted.
            $tokens = array_values(array_filter(\PhpToken::tokenize($source), static fn(\PhpToken $token): bool => !$token->isIgnorable()));
            foreach ($tokens as $i => $token) {
                if ($token->is(T_VARIABLE) && $token->text === '$book' && isset($tokens[$i + 2]) && $tokens[$i + 1]->is(T_OBJECT_OPERATOR)) {
                    $used[] = $tokens[$i + 2]->text;
                }
            }
        }
        $used = array_values(array_unique(array_diff($used, ['stopped'])));
        $methods = array_map(static fn(\ReflectionMethod $method): string => $method->name, (new \ReflectionClass(WriteSession::class))->getMethods(\ReflectionMethod::IS_PUBLIC));
        $methods = array_values(array_diff($methods, ['__construct', 'rawOp', 'stopped']));
        sort($used);
        sort($methods);

        self::assertCount(25, $methods);
        self::assertSame($methods, $used);
    }

    /** @return list<array{SheetInfo, list<Row>}> each sheet of the workbook `$data` with its rows */
    private static function read(string $data): array
    {
        $sheets = [];
        $read = XlsxReader::openBytes($data, static function (Book $book) use (&$sheets): void {
            foreach ($book->sheets() as $sheet) {
                $sheets[] = [$sheet, iterator_to_array($book->sheet($sheet->name)->rows(), false)];
            }
        });
        self::assertTrue($read->success);

        return $sheets;
    }

    /** What a viewer shows of the first sheet of the workbook `$data`. */
    private static function grid(string $data): Grid
    {
        $grid = (new Viewer())->describeSheetBytes($data)->value;
        self::assertInstanceOf(Grid::class, $grid);

        return $grid;
    }
}
