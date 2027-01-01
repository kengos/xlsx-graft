<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Diagnostic;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\Refusal;
use XlsxGraft\Tests\Support\WriteCli;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;

/**
 * The methods of a session for tables, filters, links and notes: the lines
 * they send, the parts of the workbook the engine's real CLI saves and the
 * result of a call it refuses.
 */
final class WriteSessionTablesAndLinksTest extends TestCase
{
    use Refusal;

    /** @return iterable<string, array{callable(WriteSession): void, string}> */
    public static function ops(): iterable
    {
        yield 'autoFilter' => [static fn(WriteSession $book) => $book->autoFilter('S', 'A1:B4'), '{"op":"autoFilter","sheet":"S","range":"A1:B4"}'];
        yield 'autoFilter of null, which is sent' => [static fn(WriteSession $book) => $book->autoFilter('S', null), '{"op":"autoFilter","sheet":"S","range":null}'];
        yield 'addTable' => [static fn(WriteSession $book) => $book->addTable('S', 'Sales', 'A1', ['Item', 'Amount']), '{"op":"addTable","sheet":"S","name":"Sales","at":"A1","columns":["Item","Amount"]}'];
        yield 'addTable with every argument' => [
            static fn(WriteSession $book) => $book->addTable('S', 'T', 'A1', ['a'], lastRow: 4, tableStyle: 'none', filterButtons: false),
            '{"op":"addTable","sheet":"S","name":"T","at":"A1","columns":["a"],"lastRow":4,"tableStyle":"none","filterButtons":false}',
        ];
        yield 'addTable with arguments that are null' => [
            static fn(WriteSession $book) => $book->addTable('S', 'T', 'A1', ['a'], lastRow: null, tableStyle: null, filterButtons: null),
            '{"op":"addTable","sheet":"S","name":"T","at":"A1","columns":["a"]}',
        ];
        yield 'addTable with no column, which is sent' => [static fn(WriteSession $book) => $book->addTable('S', 'T', 'A1', []), '{"op":"addTable","sheet":"S","name":"T","at":"A1","columns":[]}'];
        yield 'addTable with a column that is no string, which is sent as it is' => [
            static fn(WriteSession $book) => $book->addTable('S', 'T', 'A1', [null, 1, true]),
            '{"op":"addTable","sheet":"S","name":"T","at":"A1","columns":[null,1,true]}',
        ];
        yield 'addTable with arguments that are zero, empty or false' => [
            static fn(WriteSession $book) => $book->addTable('S', 'T', 'A1', ['a'], lastRow: 0, tableStyle: '', filterButtons: false),
            '{"op":"addTable","sheet":"S","name":"T","at":"A1","columns":["a"],"lastRow":0,"tableStyle":"","filterButtons":false}',
        ];
        yield 'hyperlink with arguments that are empty' => [
            static fn(WriteSession $book) => $book->hyperlink('S', 'A1', url: '', target: [], definedName: '', tooltip: ''),
            '{"op":"hyperlink","sheet":"S","range":"A1","url":"","target":{},"definedName":"","tooltip":""}',
        ];
        yield 'hyperlink with every argument' => [
            static fn(WriteSession $book) => $book->hyperlink('S', 'A1', url: 'https://example.com/', target: ['sheet' => 'My Data'], definedName: 'Total', tooltip: 't'),
            '{"op":"hyperlink","sheet":"S","range":"A1","url":"https://example.com/","target":{"sheet":"My Data"},"definedName":"Total","tooltip":"t"}',
        ];
        yield 'note with an author that is empty' => [
            static fn(WriteSession $book) => $book->note('S', 'B2', "a\nb", author: ''),
            '{"op":"note","sheet":"S","at":"B2","text":"a\nb","author":""}',
        ];
        yield 'hyperlink to a URL' => [
            static fn(WriteSession $book) => $book->hyperlink('S', 'A1', url: 'https://example.com/', tooltip: 't'),
            '{"op":"hyperlink","sheet":"S","range":"A1","url":"https://example.com/","tooltip":"t"}',
        ];
        yield 'hyperlink to cells' => [
            static fn(WriteSession $book) => $book->hyperlink('S', 'A2:B2', target: ['sheet' => 'My Data', 'range' => 'B2']),
            '{"op":"hyperlink","sheet":"S","range":"A2:B2","target":{"sheet":"My Data","range":"B2"}}',
        ];
        yield 'hyperlink to a target with a key that is not known, which is sent' => [
            static fn(WriteSession $book) => $book->hyperlink('S', 'A2', target: ['sheet' => 'My Data', 'a_b' => 1]),
            '{"op":"hyperlink","sheet":"S","range":"A2","target":{"sheet":"My Data","aB":1}}',
        ];
        yield 'hyperlink to a defined name' => [
            static fn(WriteSession $book) => $book->hyperlink('S', 'A3', definedName: 'Total'),
            '{"op":"hyperlink","sheet":"S","range":"A3","definedName":"Total"}',
        ];
        yield 'hyperlink with no destination' => [static fn(WriteSession $book) => $book->hyperlink('S', 'A1'), '{"op":"hyperlink","sheet":"S","range":"A1"}'];
        yield 'hyperlink with arguments that are null' => [
            static fn(WriteSession $book) => $book->hyperlink('S', 'A1', url: null, target: null, definedName: null, tooltip: null),
            '{"op":"hyperlink","sheet":"S","range":"A1"}',
        ];
        yield 'note' => [
            static fn(WriteSession $book) => $book->note('S', 'B2', "a\nb", author: 'Kim'),
            '{"op":"note","sheet":"S","at":"B2","text":"a\nb","author":"Kim"}',
        ];
        yield 'note with an author that is null' => [
            static fn(WriteSession $book) => $book->note('S', 'B2', "a\nb", author: null),
            '{"op":"note","sheet":"S","at":"B2","text":"a\nb"}',
        ];
    }

    /** @param callable(WriteSession): void $write */
    #[DataProvider('ops')]
    public function testAMethodSendsItsOpWithTheArgumentsGiven(callable $write, string $line): void
    {
        self::assertSame(['{"op":"create"}', $line, '{"op":"save"}'], WriteCli::sent($write));
    }

    public function testARequiredArgumentThatIsNullIsPhpsTypeErrorAndSendsNothing(): void
    {
        $thrown = [];
        $lines = WriteCli::sent(static function (WriteSession $book) use (&$thrown): void {
            $calls = [
                static fn() => $book->autoFilter(null, 'A1:B4'), // @phpstan-ignore argument.type
                static fn() => $book->addTable(null, 'T', 'A1', ['a']), // @phpstan-ignore argument.type
                static fn() => $book->addTable('S', null, 'A1', ['a']), // @phpstan-ignore argument.type
                static fn() => $book->addTable('S', 'T', null, ['a']), // @phpstan-ignore argument.type
                static fn() => $book->addTable('S', 'T', 'A1', null), // @phpstan-ignore argument.type
                static fn() => $book->hyperlink(null, 'A1'), // @phpstan-ignore argument.type
                static fn() => $book->hyperlink('S', null), // @phpstan-ignore argument.type
                static fn() => $book->note(null, 'A1', 'a'), // @phpstan-ignore argument.type
                static fn() => $book->note('S', null, 'a'), // @phpstan-ignore argument.type
                static fn() => $book->note('S', 'A1', null), // @phpstan-ignore argument.type
            ];
            foreach ($calls as $call) {
                try {
                    $call();
                } catch (\TypeError $e) {
                    $thrown[] = strstr($e->getMessage(), ', called in', true);
                }
            }
        });

        $of = static fn(string $method, int $number, string $name, string $type): string => "XlsxGraft\\WriteSession::{$method}(): Argument #{$number} (\${$name}) must be of type {$type}, null given";
        self::assertSame([
            $of('autoFilter', 1, 'sheet', 'string'),
            $of('addTable', 1, 'sheet', 'string'),
            $of('addTable', 2, 'name', 'string'),
            $of('addTable', 3, 'at', 'string'),
            $of('addTable', 4, 'columns', 'array'),
            $of('hyperlink', 1, 'sheet', 'string'),
            $of('hyperlink', 2, 'range', 'string'),
            $of('note', 1, 'sheet', 'string'),
            $of('note', 2, 'at', 'string'),
            $of('note', 3, 'text', 'string'),
        ], $thrown);
        self::assertSame(['{"op":"create"}', '{"op":"save"}'], $lines);
    }

    public function testAnAddTableWhoseColumnsThrowIsCounted(): void
    {
        Engine::cli();
        $result = (new Writer())->createBytes(static function (WriteSession $book): void {
            self::assertRefused(
                'the value at "/columns" is an array whose keys are not 0, 1, 2 and so on in order, but it has to be a list array, such as [\'Item\', \'Amount\']',
                static fn() => $book->addTable('S', 'T', 'A1', [1 => 'a']),
            );
            $book->addSheet('');
        });

        self::assertSame([false, 1], [$result->success, $result->value?->stop?->call]);
    }

    /** @return iterable<string, array{callable(WriteSession): void, string}> */
    public static function refused(): iterable
    {
        yield 'columns that are no list array' => [
            static fn(WriteSession $book) => $book->addTable('S', 'T', 'A1', [1 => 'a']),
            'the value at "/columns" is an array whose keys are not 0, 1, 2 and so on in order, but it has to be a list array, such as [\'Item\', \'Amount\']',
        ];
        yield 'a column that is an object' => [
            static fn(WriteSession $book) => $book->addTable('S', 'T', 'A1', [(object) ['name' => 'Item']]),
            'the value at "/columns/0" is of the type stdClass, which this package does not write as JSON',
        ];
        yield 'a column that is not UTF-8' => [static fn(WriteSession $book) => $book->addTable('S', 'T', 'A1', ['a', "\xff"]), 'the value at "/columns/1" is a string that is not UTF-8'];
    }

    /** @param callable(WriteSession): void $write */
    #[DataProvider('refused')]
    public function testAnArgumentThatCannotBeWrittenThrowsAndSendsNothing(callable $write, string $message): void
    {
        $lines = WriteCli::sent(static function (WriteSession $book) use ($write, $message): void {
            self::assertRefused($message, static fn() => $write($book));
        });

        self::assertSame(['{"op":"create"}', '{"op":"save"}'], $lines);
    }

    public function testTheWorkbookSavedHasTheirPartsAndNullRemovesTheFilter(): void
    {
        Engine::cli();
        $made = (new Writer())->createBytes(static function (WriteSession $book): void {
            $book->addSheet('S');
            $book->addSheet('My Data');
            $book->setDefinedName('Total', "'My Data'!\$B\$2");
            $book->addTable('S', 'Sales', 'A1', ['Item', 'Amount']);
            $book->rows('S', [['tea', 3]]);
            $book->hyperlink('S', 'A2', url: 'https://example.com/guide');
            $book->hyperlink('S', 'D3:E3', target: ['sheet' => 'My Data', 'range' => 'B2']);
            $book->hyperlink('S', 'D4', definedName: 'Total');
            $book->note('S', 'B2', 'Check', author: 'Kim');
            $book->addSheet('F');
            $book->rows('F', [['a', 'b'], [1, 2]]);
            $book->autoFilter('F', 'A1:B2');
        });
        self::assertSame([true, []], [$made->success, $made->diagnostics]);
        $workbook = $made->value->workbook ?? '';
        $parts = self::parts($workbook);
        self::assertStringContainsString('name="Sales"', $parts['xl/tables/table1.xml'] ?? '');
        self::assertStringContainsString('Check', $parts['xl/comments1.xml'] ?? '');
        self::assertStringContainsString('Kim', $parts['xl/comments1.xml'] ?? '');
        self::assertStringContainsString('<hyperlink ref="A2"', $parts['xl/worksheets/sheet2.xml'] ?? '');
        self::assertStringContainsString('<hyperlink ref="D3:E3" location="\'My Data\'!B2"', $parts['xl/worksheets/sheet2.xml'] ?? '');
        self::assertStringContainsString('<hyperlink ref="D4" location="Total"', $parts['xl/worksheets/sheet2.xml'] ?? '');
        self::assertStringContainsString('Target="https://example.com/guide"', $parts['xl/worksheets/_rels/sheet2.xml.rels'] ?? '');
        self::assertStringContainsString('<autoFilter ref="A1:B2"', $parts['xl/worksheets/sheet4.xml'] ?? '');

        $edited = (new Writer())->openBytes($workbook, static fn(WriteSession $book) => $book->autoFilter('F', null));
        self::assertSame([true, []], [$edited->success, $edited->diagnostics]);
        $changed = self::parts($edited->value->workbook ?? '');
        self::assertStringContainsString('<sheetData', $changed['xl/worksheets/sheet4.xml'] ?? '');
        self::assertStringNotContainsString('<autoFilter', $changed['xl/worksheets/sheet4.xml'] ?? '');
    }

    /** @return iterable<string, array{callable(WriteSession): void, string, string, string}> */
    public static function stops(): iterable
    {
        yield 'a link with no destination' => [static fn(WriteSession $book) => $book->hyperlink('S', 'A1'), 'required', 'url', ''];
        yield 'a table with no column' => [static fn(WriteSession $book) => $book->addTable('S', 'T', 'A1', []), 'out_of_range', '', '/columns'];
        yield 'a table style that is not one' => [static fn(WriteSession $book) => $book->addTable('S', 'T', 'A1', ['a'], tableStyle: 'None'), 'unknown_value', '', '/tableStyle'];
    }

    /** @param callable(WriteSession): void $write */
    #[DataProvider('stops')]
    public function testACallTheEngineRefusesStopsTheSession(callable $write, string $reason, string $hint, string $pointer): void
    {
        Engine::cli();
        $result = (new Writer())->createBytes(static function (WriteSession $book) use ($write): void {
            $book->addSheet('S');
            $write($book);
        });

        $found = array_map(static fn(Diagnostic $d): array => [$d->code, $d->args['reason'] ?? null, $d->location['pointer'] ?? null], $result->diagnostics);
        self::assertSame([['op_invalid', $reason, $pointer]], $found);
        if ($hint !== '') {
            self::assertSame($hint, $result->diagnostics[0]->args['hint'] ?? null);
        }
        self::assertSame([false, 1], [$result->success, $result->value?->stop?->call]);
    }

    /** @return array<string, string> each part of the workbook `$data` by its name */
    private static function parts(string $data): array
    {
        $dir = Engine::tempDir();
        try {
            file_put_contents("{$dir}/book.xlsx", $data);
            $zip = new \ZipArchive();
            self::assertTrue($zip->open("{$dir}/book.xlsx"));
            $parts = [];
            for ($i = 0; $i < $zip->numFiles; $i++) {
                $parts[(string) $zip->getNameIndex($i)] = (string) $zip->getFromIndex($i);
            }
            $zip->close();

            return $parts;
        } finally {
            Engine::removeDir($dir);
        }
    }
}
